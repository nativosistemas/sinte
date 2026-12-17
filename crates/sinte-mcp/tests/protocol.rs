//! Sesiones completas contra la biblioteca: cada herramienta escribe archivos que los programas
//! abren con sus propios lectores, y los renders suenan (spec 020).

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};
use sinte_mcp::{Server, Workspace};
use sinte_preset::PresetLibrary;
use sinte_preset::drums::{drum_library, kit_from_json};
use sinte_preset::sampler::loader::SampleRef;
use sinte_preset::sampler::{sampler_from_json, sampler_library};
use sinte_preset::studio::{Project, Sound, project_library};
use std::fs;
use std::path::Path;

struct Session {
    dir: tempfile::TempDir,
    server: Server,
    next_id: u64,
}

impl Session {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let server = Server::new(Workspace::open(dir.path()).unwrap());
        Self {
            dir,
            server,
            next_id: 0,
        }
    }

    fn root(&self) -> std::path::PathBuf {
        fs::canonicalize(self.dir.path()).unwrap()
    }

    /// Llama a una herramienta: `Ok(json)` si salió bien, `Err(texto)` si volvió con `isError`.
    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        self.next_id += 1;
        let reply = self
            .server
            .handle(
                json!({"jsonrpc":"2.0","id":self.next_id,"method":"tools/call",
                "params":{"name":name,"arguments":args}}),
            )
            .unwrap();
        assert!(reply.get("error").is_none(), "{reply}");
        let result = &reply["result"];
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        if result["isError"] == true {
            Err(text)
        } else {
            Ok(serde_json::from_str(&text).unwrap())
        }
    }
}

/// Pico absoluto y número de frames de un WAV.
fn wav_peak(path: &Path) -> (f32, usize, u32) {
    let mut reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    assert_eq!(spec.channels, 2);
    let samples: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    (peak, samples.len() / 2, spec.sample_rate)
}

#[test]
fn tools_list_has_thirteen_tools_with_schemas() {
    let s = Session::new();
    let reply = s
        .server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap();
    let tools = reply["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 13);
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(tool["description"].as_str().unwrap().len() > 20);
    }
}

#[test]
fn osc_preset_opens_in_sinte_and_renders() {
    let mut s = Session::new();
    let saved = s
        .call(
            "osc_save_preset",
            &json!({"name":"Bajo MCP","base":"Acid Line","params":{"cutoff":800,"resonance":99}}),
        )
        .unwrap();
    let warnings = saved["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{saved}");
    let preset = PresetLibrary::new(s.root())
        .load("Bajo MCP")
        .unwrap()
        .preset;
    assert_eq!(preset.name, "Bajo MCP");

    // No sobrescribe sin `overwrite`.
    let again = s.call("osc_save_preset", &json!({"name":"Bajo MCP"}));
    assert!(again.unwrap_err().contains("existe"));
    s.call(
        "osc_save_preset",
        &json!({"name":"Bajo MCP","overwrite":true}),
    )
    .unwrap();

    let render = s
        .call(
            "osc_render",
            &json!({"preset":"Acid Line","tempo":120,"tail_seconds":0.5,
                "notes":[{"note":36,"start":0,"length":0.5},{"note":48,"start":1,"length":0.5,"velocity":127}]}),
        )
        .unwrap();
    let path = render["path"].as_str().unwrap();
    assert!(
        Path::new(path).ends_with(Path::new("wav").join("Acid Line.wav")),
        "{path}"
    );
    let (peak, frames, rate) = wav_peak(Path::new(path));
    assert!(peak > 0.01, "silencio: {peak}");
    assert_eq!(rate, 48_000);
    // 1,5 negras a 120 BPM = 0,75 s, más 0,5 s de cola.
    assert_eq!(frames, 60_000);
}

#[test]
fn osc_render_is_deterministic() {
    let mut s = Session::new();
    let args = |out: &str| json!({"preset":"Random Bleeps","output":out,"notes":[{"note":60,"start":0,"length":2}]});
    let a = s.call("osc_render", &args("a")).unwrap();
    let b = s.call("osc_render", &args("b")).unwrap();
    let read = |v: &Value| fs::read(v["path"].as_str().unwrap()).unwrap();
    assert_eq!(read(&a), read(&b));
}

#[test]
fn drums_kit_opens_in_drums_and_renders() {
    let mut s = Session::new();
    s.call(
        "drums_save_kit",
        &json!({"name":"Mi kit","base":"808 Basic","params":{"swing":0.6},
            "patterns":[{"number":3,"rows":{"kick":"X...x...X...x...","closed_hat":"x.x.x.x.x.x.x.x."}}]}),
    )
    .unwrap();
    let kit = drum_library(&s.root()).load("Mi kit").unwrap().preset;
    assert_eq!(
        kit.patterns[2][0],
        sinte_preset::drums::format::parse_row("X...x...X...x...").unwrap()
    );
    assert_eq!(
        kit.patterns[2][1], 0,
        "las filas que faltan quedan apagadas"
    );
    let text = fs::read_to_string(s.root().join("drums/Mi kit.json")).unwrap();
    assert!(kit_from_json(&text).is_ok());

    let bad = s.call(
        "drums_save_kit",
        &json!({"name":"Malo","patterns":[{"number":1,"rows":{"kick":"x"}}]}),
    );
    assert!(bad.is_err());

    let render = s
        .call(
            "drums_render",
            &json!({"kit":"Mi kit","pattern":3,"bars":2,"tempo":120,"tail_seconds":0}),
        )
        .unwrap();
    let (peak, frames, _) = wav_peak(Path::new(render["path"].as_str().unwrap()));
    assert!(peak > 0.01, "silencio: {peak}");
    // 2 compases de 4/4 a 120 BPM = 4 s.
    assert_eq!(frames, 192_000);
}

#[test]
fn sampler_preset_with_user_wav_opens_and_renders() {
    let mut s = Session::new();
    // Un WAV corto del usuario en samples/.
    fs::create_dir_all(s.root().join("samples")).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(s.root().join("samples/seno.wav"), spec).unwrap();
    for i in 0..44_100_u32 {
        let t = f64::from(i) / 44_100.0;
        #[allow(clippy::cast_possible_truncation)]
        let v = ((t * 440.0 * std::f64::consts::TAU).sin() * 12_000.0) as i16;
        writer.write_sample(v).unwrap();
    }
    writer.finalize().unwrap();

    let files = s.call("list_files", &json!({})).unwrap();
    assert_eq!(files["samples"], json!(["samples/seno.wav"]));

    s.call(
        "sampler_save_preset",
        &json!({"name":"Mi seno","sample":{"file":"samples/seno.wav"}}),
    )
    .unwrap();
    let preset = sampler_library(&s.root()).load("Mi seno").unwrap().preset;
    assert!(matches!(&preset.sample, SampleRef::Path(p) if p.ends_with("seno.wav")));
    let text = fs::read_to_string(s.root().join("sampler/Mi seno.json")).unwrap();
    assert!(sampler_from_json(&text).is_ok());

    // Rutas fuera de la carpeta, o que no son WAV: error.
    for file in ["../x.wav", "/etc/passwd", "samples/nada.wav"] {
        let r = s.call(
            "sampler_save_preset",
            &json!({"name":"X","sample":{"file":file}}),
        );
        assert!(r.is_err(), "{file}");
    }
    // Sin sample no se renderiza.
    s.call("sampler_save_preset", &json!({"name":"Vacio"}))
        .unwrap();
    assert!(
        s.call(
            "sampler_render",
            &json!({"preset":"Vacio","notes":[{"note":60,"start":0,"length":1}]})
        )
        .is_err()
    );

    let render = s
        .call(
            "sampler_render",
            &json!({"preset":"Mi seno","notes":[{"note":69,"start":0,"length":1}]}),
        )
        .unwrap();
    let (peak, _, _) = wav_peak(Path::new(render["path"].as_str().unwrap()));
    assert!(peak > 0.01, "silencio: {peak}");
}

#[test]
fn studio_project_opens_in_studio_and_exports() {
    let mut s = Session::new();
    s.call(
        "sampler_save_preset",
        &json!({"name":"Pluck MCP","base":"Pluck"}),
    )
    .unwrap();
    s.call(
        "studio_save_project",
        &json!({"name":"Tema","tempo":124,
            "tracks":[{"kind":"drums","sound":"House"},
                      {"kind":"osc","sound":"Acid Line","volume":0.7,"pan":-0.2},
                      {"kind":"sampler","sound":"Pluck MCP"}],
            "clips":[{"track":1,"start_bar":1,"bars":2},
                     {"track":2,"start_bar":1,"bars":2,"notes":[{"note":36,"start":0,"length":0.5},{"note":43,"start":4,"length":0.5}]},
                     {"track":3,"start_bar":2,"bars":1,"notes":[{"note":72,"start":0,"length":1}]}]}),
    )
    .unwrap();
    let project = project_library(&s.root()).load("Tema").unwrap();
    assert_eq!(project.tracks.len(), 3);
    assert!(matches!(
        project.tracks[0].sound,
        Sound::Drums { seq: true, .. }
    ));
    assert_eq!(project.arrangement.clips().len(), 3);
    let text = fs::read_to_string(s.root().join("projects/Tema.json")).unwrap();
    assert!(Project::from_json(&text).is_ok());

    // Notas que no caben en el clip, pista inexistente, `seq` fuera de drums: error.
    for bad in [
        json!({"name":"M","tracks":[{"kind":"osc"}],"clips":[{"track":1,"start_bar":1,"bars":1,"notes":[{"note":60,"start":3.5,"length":2}]}]}),
        json!({"name":"M","tracks":[{"kind":"osc"}],"clips":[{"track":2,"start_bar":1,"bars":1}]}),
        json!({"name":"M","tracks":[{"kind":"osc","seq":true}]}),
        json!({"name":"M","tracks":[{"kind":"guitarra"}]}),
    ] {
        assert!(s.call("studio_save_project", &bad).is_err(), "{bad}");
    }

    let export = s
        .call("studio_export", &json!({"project":"Tema","tail_seconds":1}))
        .unwrap();
    let (peak, frames, _) = wav_peak(Path::new(export["path"].as_str().unwrap()));
    assert!(peak > 0.01, "silencio: {peak}");
    // 2 compases a 124 BPM + 1 s de cola.
    let expected = (8.0 * 60.0 / 124.0 * 48_000.0_f64).ceil() + 48_000.0;
    #[allow(clippy::cast_precision_loss)]
    let got = frames as f64;
    assert!((got - expected).abs() <= 1.0, "{got} vs {expected}");

    // Un proyecto sin clips no se exporta.
    s.call(
        "studio_save_project",
        &json!({"name":"Vacio","tracks":[{"kind":"osc"}]}),
    )
    .unwrap();
    assert!(
        s.call("studio_export", &json!({"project":"Vacio"}))
            .is_err()
    );
}

#[test]
fn limits_and_bad_arguments_are_tool_errors() {
    let mut s = Session::new();
    let long = json!({"preset":"Init","notes":[{"note":60,"start":0,"length":200}]});
    assert!(s.call("osc_render", &long).unwrap_err().contains("60 s"));
    assert!(
        s.call(
            "osc_render",
            &json!({"preset":"Init","notes":[{"note":60,"start":0,"length":1}],"sample_rate":22050})
        )
        .is_err()
    );
    assert!(
        s.call("osc_save_preset", &json!({"name":"../fuera"}))
            .is_err()
    );
    assert!(
        s.call(
            "osc_save_preset",
            &json!({"name":"X","params":{"no_existe":1}})
        )
        .is_err()
    );
    assert!(
        s.call("osc_save_preset", &json!({"name":"X","extra":1}))
            .is_err()
    );
    assert!(
        s.call("list_parameters", &json!({"program":"piano"}))
            .is_err()
    );
    let params = s
        .call("list_parameters", &json!({"program":"drums"}))
        .unwrap();
    assert_eq!(params["tracks"].as_array().unwrap().len(), 8);
    assert!(
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["key"] != "seq")
    );
    // Nada quedó a medio escribir.
    let wav = s.root().join("wav");
    assert!(!wav.exists() || fs::read_dir(wav).unwrap().next().is_none());
}

#[test]
fn voz_preset_opens_in_sinte_voz_and_renders() {
    let mut s = Session::new();
    s.call(
        "voz_save_preset",
        &json!({"name":"Mi Tenor","base":"Tenor","params":{"vibrato":0.5,"dialect":"neutro"}}),
    )
    .unwrap();
    let library = sinte_preset::singer::singer_library(&s.root());
    let preset = library.load("Mi Tenor").unwrap().preset;
    assert_eq!(preset.name, "Mi Tenor");
    assert!(
        s.call("voz_save_preset", &json!({"name":"Mi Tenor"}))
            .unwrap_err()
            .contains("existe")
    );
    let render = s
        .call(
            "voz_render",
            &json!({"sound":"Mi Tenor","lyric":"can ta","tail_seconds":0.5,
                "notes":[{"note":57,"start":0,"length":1},{"note":60,"start":1,"length":1}]}),
        )
        .unwrap();
    let (peak, _, rate) = wav_peak(Path::new(render["path"].as_str().unwrap()));
    assert!(peak > 0.01, "silencio: {peak}");
    assert_eq!(rate, 48_000);
}

#[test]
fn voz_score_reports_syllables_and_renders_by_name() {
    let mut s = Session::new();
    let saved = s
        .call(
            "voz_save_score",
            &json!({"name":"Arrorró","lyric":"a rro rró mi ni ño","dialect":"rioplatense",
                "notes":[{"note":64,"start":0,"length":1},{"note":62,"start":1,"length":1},
                         {"note":60,"start":2,"length":2}]}),
        )
        .unwrap();
    let syllables = saved["syllables"].as_array().unwrap();
    assert_eq!(syllables.len(), 3);
    assert_eq!(syllables[1]["text"], "rro");
    assert!(syllables[1]["phonemes"].as_str().unwrap().contains('r'));
    let warnings = saved["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w.as_str().unwrap().contains("sin nota")),
        "{saved}"
    );
    let a = s
        .call("voz_render", &json!({"score":"Arrorró","output":"a"}))
        .unwrap();
    let b = s
        .call("voz_render", &json!({"score":"Arrorró","output":"b"}))
        .unwrap();
    let read = |v: &Value| fs::read(v["path"].as_str().unwrap()).unwrap();
    assert_eq!(read(&a), read(&b));
}

#[test]
fn voz_rejects_bad_lyrics_and_mixed_sources() {
    let mut s = Session::new();
    let notes = json!([{"note":60,"start":0,"length":1}]);
    let bad = s
        .call("voz_render", &json!({"lyric":"sol_es","notes":notes}))
        .unwrap_err();
    assert!(bad.contains("posición 4"), "{bad}");
    let mixed = s
        .call(
            "voz_render",
            &json!({"score":"x","lyric":"la","notes":notes}),
        )
        .unwrap_err();
    assert!(mixed.contains("no ambos"), "{mixed}");
    // Nada quedó escrito en la carpeta.
    assert!(!s.root().join("voz").join("scores").exists());
}

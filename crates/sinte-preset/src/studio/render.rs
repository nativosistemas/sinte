//! Render offline de un proyecto (spec 010, FR-1062/FR-1063): el mismo motor que en vivo, sin
//! metrónomo y con semilla fija, desde el compás 1 hasta el final del último clip más la cola.
//!
//! Lo usan `sinte-app` (botón EXPORT y `sinte-studio render`, que escriben un archivo) y la
//! versión web (spec 018, que descarga el WAV): por eso no abre archivos, solo escribe en
//! cualquier `Write + Seek`.

use super::{Project, Sound};
use crate::sampler::loader::{LoadOrigin, SampleLoader};
use crate::singer::bank::load_bank_shared;
use sinte_core::constants::{STUDIO_RENDER_SEED, TICKS_PER_BEAT};
use sinte_core::drums::sequencer::frames_until_ceil;
use sinte_core::studio::time::frames_per_beat;
use sinte_core::studio::{StudioEngine, StudioShared, TrackIndex, compile, song_channel};
use sinte_core::{EngineMetrics, Instrument, ParamSource, SampleRate, StereoFrame};
use std::io::{Seek, Write};
use std::sync::Arc;

/// Frames que dura la canción del proyecto a su tempo.
pub fn song_frames(project: &Project, sample_rate: SampleRate) -> u64 {
    let ticks = project.arrangement.end_tick();
    // ≤ 2²¹ ticks: exacto en `f64`.
    #[allow(clippy::cast_precision_loss)]
    let beats = ticks as f64 / TICKS_PER_BEAT as f64;
    frames_until_ceil(beats, frames_per_beat(project.tempo, sample_rate))
}

/// Por qué no se exporta un proyecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ExportLimit {
    /// No hay clips.
    #[error("No hay clips que exportar")]
    Empty,
    /// La canción más la cola pasa del máximo.
    #[error("La canción dura más de {max_seconds} s, el máximo para exportar aquí")]
    TooLong {
        /// Máximo en segundos.
        max_seconds: u32,
    },
}

/// Frames de la exportación (canción + `tail_frames`).
///
/// # Errors
/// [`ExportLimit::Empty`] sin clips; [`ExportLimit::TooLong`] si pasa de `max_seconds`.
pub fn export_frames(
    project: &Project,
    sample_rate: SampleRate,
    tail_frames: u64,
    max_seconds: u32,
) -> Result<u64, ExportLimit> {
    if project.arrangement.is_empty() {
        return Err(ExportLimit::Empty);
    }
    let total = song_frames(project, sample_rate).saturating_add(tail_frames);
    let max = u64::from(sample_rate.hz()).saturating_mul(u64::from(max_seconds));
    if total > max {
        return Err(ExportLimit::TooLong { max_seconds });
    }
    Ok(total)
}

/// Motor del estudio conectado a los cargadores de sus pistas SAMPLER: cada ranura arranca con
/// el sample que ya tiene su cargador (sin swap: no hay que releer nada al cambiar de
/// frecuencia) y su cola queda en manos de ese cargador.
pub fn engine_with_samplers(
    mut engine: StudioEngine,
    samplers: &[Arc<SampleLoader>],
) -> StudioEngine {
    for (track, loader) in TrackIndex::all().zip(samplers) {
        let (buffer, id) = loader.current_sample();
        engine.set_sample_immediate(track, buffer, id);
        if let Some(link) = engine.take_sample_link(track) {
            loader.attach_synced(link, id);
        }
    }
    engine
}

/// Carga con `load_now` el sample de cada pista SAMPLER y se lo da a su ranura. Un sample que
/// falla deja la pista en silencio con el aviso `sample_missing`/`sample_rejected` (el render
/// sigue: FR-1463).
fn load_samples(
    project: &Project,
    engine: &mut StudioEngine,
    loaders: Option<&[Arc<SampleLoader>]>,
) {
    for (track, sample) in project.sample_refs() {
        // En el navegador, los samples del usuario solo los tienen los cargadores del estudio.
        let own = SampleLoader::detached();
        let loader = loaders
            .and_then(|all| all.get(track.get()))
            .map_or(&own, |shared| shared.as_ref());
        let (buffer, id) = if loader.source() == *sample && loader.current().is_some() {
            loader.current_sample()
        } else if own.load_now(sample, LoadOrigin::Project).is_ok() {
            own.current_sample()
        } else {
            tracing::warn!(event = "studio_sample_silenced", track = track.number());
            (None, 0)
        };
        engine.set_sample_immediate(track, buffer, id);
    }
}

/// Carga el banco de cada pista VOZ que lo nombra (spec 023). Un banco que no se encuentra o
/// se rechaza deja la pista con formantes y lo avisa (`studio_bank_missing`); el render sigue.
/// En el navegador no hay carpetas: allí los bancos llegan por `.zip` (spec 023, US4).
fn load_banks(project: &Project, engine: &mut StudioEngine) {
    for (i, track) in project.tracks.iter().enumerate() {
        let (Some(index), Sound::Singer(preset)) = (TrackIndex::new(i), &track.sound) else {
            continue;
        };
        let Some(bank) = &preset.bank else {
            continue;
        };
        match load_bank_shared(&bank.resolve(None), bank.scheme, "project") {
            Ok(loaded) => engine.set_bank_immediate(index, Some(loaded.bank)),
            Err(e) => tracing::warn!(
                event = "studio_bank_missing",
                track = index.number(),
                error = %e,
            ),
        }
    }
}

/// Renderiza `total_frames` del proyecto en bloques de `block.len()` frames y entrega cada
/// bloque a `sink`. `loaders` son los cargadores del estudio, si los hay: su sample actual se
/// reutiliza en vez de releerlo (en el navegador es la única copia). Devuelve los frames.
///
/// # Errors
/// El primer error de `sink`.
pub fn render_project<E>(
    project: &Project,
    sample_rate: SampleRate,
    total_frames: u64,
    loaders: Option<&[Arc<SampleLoader>]>,
    block: &mut [StereoFrame],
    mut sink: impl FnMut(&[StereoFrame]) -> Result<(), E>,
) -> Result<u64, E> {
    if block.is_empty() {
        return Ok(0);
    }
    let shared = Arc::new(StudioShared::new(Arc::new(EngineMetrics::new())));
    let arrangement = project.apply(&shared);
    let (mut songs, receiver) = song_channel();
    // Cola recién creada: siempre hay hueco.
    let _ = songs.send(compile(&arrangement));
    let mut engine = StudioEngine::new(
        sample_rate,
        STUDIO_RENDER_SEED,
        Arc::clone(&shared),
        receiver,
        None,
    );
    engine.set_metronome_enabled(false);
    engine.set_params_immediate(&shared.snapshot());
    load_samples(project, &mut engine, loaders);
    load_banks(project, &mut engine);
    shared.request_play(true);
    let mut written = 0;
    while written < total_frames {
        let len = usize::try_from(total_frames - written)
            .unwrap_or(usize::MAX)
            .min(block.len());
        let piece = block.get_mut(..len).unwrap_or_default();
        engine.set_params(&shared.snapshot());
        engine.render(piece);
        sink(piece)?;
        written += u64::try_from(len).unwrap_or(0);
    }
    Ok(written)
}

/// Renderiza el proyecto como WAV estéreo `f32` en `writer`. Devuelve los frames.
///
/// # Errors
/// El error de `hound` si falla la escritura.
pub fn write_wav<W: Write + Seek>(
    project: &Project,
    sample_rate: SampleRate,
    total_frames: u64,
    loaders: Option<&[Arc<SampleLoader>]>,
    block: &mut [StereoFrame],
    writer: W,
) -> Result<u64, hound::Error> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: sample_rate.hz(),
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::new(writer, spec)?;
    let frames = render_project(
        project,
        sample_rate,
        total_frames,
        loaders,
        block,
        |piece| {
            for frame in piece {
                wav.write_sample(frame.l)?;
                wav.write_sample(frame.r)?;
            }
            Ok::<(), hound::Error>(())
        },
    )?;
    wav.finalize()?;
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::loader::SampleRef;
    use crate::studio::{Sound, TrackState};
    use sinte_core::Note;
    use sinte_core::constants::TICKS_PER_BAR;
    use sinte_core::studio::{Clip, ClipNote, TrackKind};

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    fn note(offset: u64, value: u8) -> ClipNote {
        ClipNote {
            offset,
            length: 480,
            note: Note::new(value).unwrap(),
            velocity: 100,
        }
    }

    fn project(kind: TrackKind) -> Project {
        let mut p = Project::empty("Demo");
        p.tracks.push(TrackState::new(kind));
        let track = TrackIndex::new(0).unwrap();
        p.arrangement
            .add(Clip::new(track, 0, TICKS_PER_BAR, vec![note(0, 60), note(960, 64)]).unwrap())
            .unwrap();
        p
    }

    fn collect(p: &Project, total: u64, loaders: Option<&[Arc<SampleLoader>]>) -> Vec<StereoFrame> {
        let mut block = [StereoFrame::SILENCE; 256];
        let mut all = Vec::new();
        render_project(p, sr(), total, loaders, &mut block, |piece| {
            all.extend_from_slice(piece);
            Ok::<(), ()>(())
        })
        .unwrap();
        all
    }

    #[test]
    fn export_length_has_limits() {
        let p = project(TrackKind::Sinte);
        let song = song_frames(&p, sr());
        assert_eq!(export_frames(&p, sr(), 100, 60), Ok(song + 100));
        assert_eq!(
            export_frames(&Project::empty("x"), sr(), 0, 60),
            Err(ExportLimit::Empty)
        );
        assert_eq!(
            export_frames(&p, sr(), 0, 1),
            Err(ExportLimit::TooLong { max_seconds: 1 })
        );
    }

    #[test]
    fn render_is_exact_in_length_deterministic_and_audible() {
        let p = project(TrackKind::Sinte);
        let a = collect(&p, 30_000, None);
        assert_eq!(a.len(), 30_000);
        assert_eq!(a, collect(&p, 30_000, None));
        assert!(a.iter().any(|f| f.l.abs() > 0.01));
        let mut empty: [StereoFrame; 0] = [];
        assert_eq!(
            render_project(&p, sr(), 10, None, &mut empty, |_| Ok::<(), ()>(())),
            Ok(0)
        );
    }

    #[test]
    fn wav_bytes_hold_every_frame() {
        let p = project(TrackKind::Sinte);
        let mut block = [StereoFrame::SILENCE; 256];
        let mut cursor = std::io::Cursor::new(Vec::new());
        let frames = write_wav(&p, sr(), 1_000, None, &mut block, &mut cursor).unwrap();
        assert_eq!(frames, 1_000);
        let reader = hound::WavReader::new(std::io::Cursor::new(cursor.into_inner())).unwrap();
        assert_eq!(reader.spec().channels, 2);
        assert_eq!(reader.len(), 2_000);
    }

    #[test]
    fn studio_loaders_lend_their_samples_to_the_export() {
        // Un sample que solo existe en el cargador del estudio (como los del navegador).
        let mut p = project(TrackKind::Sampler);
        let name = "solo-en-memoria.wav".to_owned();
        if let Some(Sound::Sampler(preset)) = p.tracks.first_mut().map(|t| &mut t.sound) {
            preset.sample = SampleRef::Browser(name.clone());
        }
        let loaders = vec![Arc::new(SampleLoader::detached())];
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::new(&mut cursor, spec).unwrap();
            for _ in 0..48_000 {
                w.write_sample(8_000_i16).unwrap();
            }
            w.finalize().unwrap();
        }
        loaders[0]
            .load_bytes(&name, cursor.get_ref(), LoadOrigin::Gui)
            .unwrap();
        let without = collect(&p, 24_000, None);
        let with = collect(&p, 24_000, Some(&loaders));
        assert!(
            without.iter().all(|f| f.l == 0.0),
            "sin el cargador falta el sample"
        );
        assert!(with.iter().any(|f| f.l.abs() > 0.01));
    }
}

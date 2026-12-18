//! # sinte-web
//!
//! Los programas de Sinte en el navegador: Sinte Osc (spec 015), Sinte Drums (spec 016),
//! Sinte Sampler (spec 017), Sinte Studio (spec 018) y Sinte Voz (spec 024). Es una tercera raíz de composición, como `sinte-app` y `sinte-plugin`: conecta los motores de
//! `sinte-core` con Web Audio (vía `sinte-audio`), Web MIDI y el `localStorage` del navegador,
//! y abre el mismo panel de `sinte-gui` en un `<canvas>`. Cada programa es un binario
//! (`sinte-osc-web`, `sinte-drums-web`, `sinte-sampler-web`, `sinte-studio-web`,
//! `sinte-voz-web`) con su propia
//! página.
//!
//! Este módulo raíz es puro y se prueba en nativo; lo que habla con el navegador vive en
//! [`web`] y solo se compila para `wasm32`.
#![forbid(unsafe_code)]

use sinte_core::constants::MAX_SAMPLE_FILE_BYTES;

#[cfg(target_arch = "wasm32")]
pub mod web;

/// Prefijo de las claves de `localStorage` con los presets de usuario de Sinte Osc. El
/// nombre del preset va detrás, ya validado como en disco (FR-1507).
pub const PRESET_KEY_PREFIX: &str = "sinte-osc/presets/";

/// Prefijo de las claves de `localStorage` con los kits de usuario de Sinte Drums (FR-1604).
/// Es distinto del de Sinte Osc: cada programa solo lista lo suyo.
pub const DRUMS_KIT_KEY_PREFIX: &str = "sinte-drums/kits/";

/// Prefijo de las claves de `localStorage` con los presets de usuario de Sinte Sampler
/// (spec 017). Los WAV no se guardan: el preset solo nombra su sample.
pub const SAMPLER_PRESET_KEY_PREFIX: &str = "sinte-sampler/presets/";

/// Prefijo de las claves de `localStorage` con los presets de usuario de Sinte Voz (spec 022),
/// que usan Sinte Voz y las pistas VOZ del estudio en el navegador (specs 022 y 024).
pub const SINGER_PRESET_KEY_PREFIX: &str = "sinte-voz/presets/";

/// Prefijo de las claves de `localStorage` con los proyectos de Sinte Studio (spec 018). Sus
/// pistas usan los presets y kits de los otros programas, como en escritorio.
pub const STUDIO_PROJECT_KEY_PREFIX: &str = "sinte-studio/projects/";

/// Nombre del archivo que descarga el botón EXPORT de Sinte Studio: el del proyecto con `.wav`,
/// sin separadores de ruta ni caracteres de control (el navegador los rechazaría o cambiaría).
pub fn export_file_name(project_name: &str) -> String {
    let cleaned: String = project_name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let stem = if cleaned.is_empty() {
        "sinte-studio"
    } else {
        &cleaned
    };
    format!("{stem}.wav")
}

/// `true` si un archivo de `size_bytes` (el `File.size` del navegador) se puede leer entero
/// para cargarlo como sample: el límite es el mismo que en disco (`MAX_SAMPLE_FILE_BYTES`), y
/// se comprueba antes de leerlo para no llenar la memoria del navegador.
pub fn browser_file_fits(size_bytes: f64) -> bool {
    let max = u32::try_from(MAX_SAMPLE_FILE_BYTES).map_or(f64::from(u32::MAX), f64::from);
    size_bytes.is_finite() && (0.0..=max).contains(&size_bytes)
}

/// Mensaje de los binarios web cuando se ejecutan en nativo: solo funcionan en el navegador.
pub fn native_hint(binary: &str) -> String {
    format!(
        "{binary} solo funciona en el navegador. Constrúyelo con `make web` \
         (scripts/build-web.sh) y abre target/web/index.html con un servidor local."
    )
}

/// Texto de la cabecera para las entradas MIDI conectadas: ninguna ⇒ `None` («Sin MIDI»),
/// una ⇒ su nombre, varias ⇒ la primera y cuántas más hay (FR-1505).
pub fn midi_port_label(names: &[String]) -> Option<String> {
    let (first, rest) = names.split_first()?;
    Some(if rest.is_empty() {
        first.clone()
    } else {
        format!("{first} (+{})", rest.len())
    })
}

/// Texto de la cabecera para el audio: dispositivo y frecuencia, como en la app nativa.
pub fn audio_label(device: &str, sample_rate_hz: u32) -> String {
    format!("{device} · {sample_rate_hz} Hz")
}

/// Semilla del motor a partir de los nanosegundos desde la época Unix (no criptográfica:
/// solo ruido y PHASE RAND, como `live_seed` en nativo). Sin reloj, o fuera de rango, da 1.
pub fn seed_from_nanos(nanos: Option<u128>) -> u64 {
    nanos
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or(1)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_label_names_the_first_port_and_counts_the_rest() {
        assert_eq!(midi_port_label(&[]), None);
        assert_eq!(
            midi_port_label(&["Teclado".to_owned()]),
            Some("Teclado".to_owned())
        );
        let three = ["A".to_owned(), "B".to_owned(), "C".to_owned()];
        assert_eq!(midi_port_label(&three), Some("A (+2)".to_owned()));
    }

    #[test]
    fn audio_label_matches_the_native_header() {
        assert_eq!(audio_label("Web Audio", 48_000), "Web Audio · 48000 Hz");
    }

    #[test]
    fn seed_is_never_zero_and_saturates_to_one() {
        assert_eq!(seed_from_nanos(None), 1);
        assert_eq!(seed_from_nanos(Some(0)), 1);
        assert_eq!(seed_from_nanos(Some(u128::MAX)), 1);
        assert_eq!(seed_from_nanos(Some(1_765_000_000_123)), 1_765_000_000_123);
    }

    #[test]
    fn preset_keys_are_namespaced() {
        assert!(PRESET_KEY_PREFIX.ends_with('/'));
        assert!(PRESET_KEY_PREFIX.starts_with("sinte-osc"));
    }

    #[test]
    fn each_program_keeps_its_own_keys() {
        assert!(DRUMS_KIT_KEY_PREFIX.ends_with('/'));
        assert!(DRUMS_KIT_KEY_PREFIX.starts_with("sinte-drums"));
        // Ningún prefijo contiene al otro: listar los presets de uno nunca ve los del otro.
        assert!(!DRUMS_KIT_KEY_PREFIX.starts_with(PRESET_KEY_PREFIX));
        assert!(!PRESET_KEY_PREFIX.starts_with(DRUMS_KIT_KEY_PREFIX));
        let all = [
            PRESET_KEY_PREFIX,
            DRUMS_KIT_KEY_PREFIX,
            SAMPLER_PRESET_KEY_PREFIX,
            SINGER_PRESET_KEY_PREFIX,
            STUDIO_PROJECT_KEY_PREFIX,
        ];
        for a in all {
            for b in all {
                assert!(a == b || !a.starts_with(b), "{a} contiene {b}");
            }
        }
        assert!(SAMPLER_PRESET_KEY_PREFIX.ends_with('/'));
        assert!(SINGER_PRESET_KEY_PREFIX.ends_with('/'));
        assert!(STUDIO_PROJECT_KEY_PREFIX.ends_with('/'));
    }

    #[test]
    fn exported_files_are_named_after_the_project() {
        assert_eq!(export_file_name("Demo"), "Demo.wav");
        assert_eq!(export_file_name("  Mi tema 2 "), "Mi tema 2.wav");
        assert_eq!(export_file_name("a/b\\c:d"), "a_b_c_d.wav");
        assert_eq!(export_file_name("tab\there"), "tab_here.wav");
        assert_eq!(export_file_name(""), "sinte-studio.wav");
        assert_eq!(export_file_name("   "), "sinte-studio.wav");
    }

    #[test]
    fn browser_files_over_the_disk_limit_are_not_read() {
        let max = 64.0 * 1024.0 * 1024.0;
        assert!(browser_file_fits(0.0));
        assert!(browser_file_fits(max));
        assert!(!browser_file_fits(max + 1.0));
        assert!(!browser_file_fits(-1.0));
        assert!(!browser_file_fits(f64::NAN));
        assert!(!browser_file_fits(f64::INFINITY));
    }

    #[test]
    fn native_hint_names_the_binary_and_the_build_command() {
        let hint = native_hint("sinte-drums-web");
        assert!(hint.starts_with("sinte-drums-web "));
        assert!(hint.contains("make web"));
    }
}

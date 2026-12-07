//! Medidor de nivel de salida: escala en dB y balística (subida instantánea, caída lenta).

use crate::layout::{DesignRect, Layout};
use crate::theme::{ERROR, OK, TRACK, WARN};
use egui::{Color32, Painter};

/// Nivel inferior de la escala, en dB.
pub const METER_FLOOR_DB: f32 = -48.0;
/// Velocidad de caída de la aguja, en dB por segundo.
const FALLOFF_DB_PER_SECOND: f32 = 24.0;
/// Nivel a partir del cual la barra avisa (cerca del limitador), en dB.
const WARN_DB: f32 = -6.0;
/// Nivel a partir del cual la barra marca el tope, en dB.
const HOT_DB: f32 = -0.5;
/// Paso de tiempo máximo que se aplica de una vez (ventana oculta, primer frame…).
const MAX_STEP_SECONDS: f32 = 0.25;

/// Nivel lineal → dB (−∞ para 0 o valores no válidos).
pub fn to_db(level: f32) -> f32 {
    if level.is_finite() && level > 0.0 {
        20.0 * level.log10()
    } else {
        f32::NEG_INFINITY
    }
}

/// Fracción `0..=1` de la escala para un nivel en dB.
pub fn db_to_fraction(db: f32) -> f32 {
    if db.is_nan() {
        return 0.0;
    }
    ((db - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
}

/// Color de la barra según el nivel.
pub fn level_color(db: f32) -> Color32 {
    if db >= HOT_DB {
        ERROR
    } else if db >= WARN_DB {
        WARN
    } else {
        OK
    }
}

/// Nivel mostrado por canal, con subida instantánea y caída exponencial.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeterBallistics {
    level: [f32; 2],
}

impl MeterBallistics {
    /// Avanza `dt` segundos con el pico `(L, R)` medido desde la última llamada.
    pub fn update(&mut self, peak: (f32, f32), dt: f32) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP_SECONDS)
        } else {
            0.0
        };
        let decay = 10.0_f32.powf(-FALLOFF_DB_PER_SECOND * dt / 20.0);
        for (level, peak) in self.level.iter_mut().zip([peak.0, peak.1]) {
            let peak = if peak.is_finite() { peak.abs() } else { 0.0 };
            *level = peak.max(*level * decay);
        }
    }

    /// Niveles lineales mostrados `(L, R)`.
    pub const fn levels(&self) -> [f32; 2] {
        self.level
    }

    /// `true` mientras alguna barra está por encima del suelo de la escala.
    pub fn is_visible(&self) -> bool {
        self.level.iter().any(|l| to_db(*l) > METER_FLOOR_DB)
    }
}

/// Dibuja una barra vertical del medidor en `rect` para un nivel lineal.
pub fn paint_bar(painter: &Painter, layout: &Layout, rect: DesignRect, level: f32) {
    let radius = layout.len(1.5);
    painter.rect_filled(rect.to_screen(layout), radius, TRACK);
    let db = to_db(level);
    let filled = rect.h * db_to_fraction(db);
    if filled > 0.0 {
        let bar = DesignRect::new(rect.x, rect.bottom() - filled, rect.w, filled);
        painter.rect_filled(bar.to_screen(layout), radius, level_color(db));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_scale() {
        assert!(to_db(1.0).abs() < 1e-6);
        assert!((to_db(0.5) + 6.0206).abs() < 1e-3);
        assert_eq!(to_db(0.0), f32::NEG_INFINITY);
        assert_eq!(to_db(f32::NAN), f32::NEG_INFINITY);
        assert!((db_to_fraction(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_fraction(-24.0) - 0.5).abs() < 1e-6);
        assert!(db_to_fraction(f32::NEG_INFINITY).abs() < 1e-6);
        assert!((db_to_fraction(6.0) - 1.0).abs() < 1e-6, "saturada");
        assert!(db_to_fraction(f32::NAN).abs() < 1e-6);
    }

    #[test]
    fn colours_follow_the_level() {
        assert_eq!(level_color(-20.0), OK);
        assert_eq!(level_color(-3.0), WARN);
        assert_eq!(level_color(0.0), ERROR);
    }

    #[test]
    fn rises_instantly_and_falls_at_the_falloff_rate() {
        let mut m = MeterBallistics::default();
        assert!(!m.is_visible());
        m.update((1.0, 0.5), 0.016);
        assert_eq!(m.levels(), [1.0, 0.5]);
        // Sin señal: cae 24 dB por segundo (en pasos de 0,1 s).
        for _ in 0..10 {
            m.update((0.0, 0.0), 0.1);
        }
        assert!((to_db(m.levels()[0]) + 24.0).abs() < 0.05);
        assert!(m.is_visible());
        for _ in 0..40 {
            m.update((0.0, 0.0), 0.25);
        }
        assert!(!m.is_visible(), "acaba por debajo del suelo");
    }

    #[test]
    fn invalid_input_never_poisons_the_meter() {
        let mut m = MeterBallistics::default();
        m.update((f32::NAN, f32::INFINITY), f32::NAN);
        assert_eq!(m.levels(), [0.0, 0.0]);
        m.update((0.5, 0.5), 1e9);
        assert!(m.levels().iter().all(|l| l.is_finite()));
    }
}

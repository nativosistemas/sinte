//! Iconos de las formas de onda del oscilador (un ciclo, dibujado como línea).

use egui::{Color32, Painter, Rect, Stroke, pos2};
use sinte_core::Waveform;
use std::f32::consts::TAU;

/// Puntos de la senoidal del icono.
const SINE_POINTS: u8 = 24;
/// Niveles ilustrativos del icono de ruido (no es el ruido real).
const NOISE_LEVELS: [f32; 9] = [0.2, -0.7, 0.9, -0.3, 0.6, -1.0, 0.4, -0.5, 0.8];
/// Puntos del icono de la cuerda pulsada.
const PLUCK_POINTS: u8 = 48;
/// Ciclos que muestra el icono de la cuerda pulsada.
const PLUCK_CYCLES: f32 = 3.0;
/// Caída del icono de la cuerda pulsada (exponente de `e^(-k·u)`).
const PLUCK_DECAY: f32 = 2.5;

/// Puntos normalizados (`u ∈ [0,1]`, `v ∈ [-1,1]`, v hacia arriba) del icono de una forma.
pub fn icon_points(waveform: Waveform) -> Vec<(f32, f32)> {
    match waveform {
        Waveform::Sine => (0..=SINE_POINTS)
            .map(|i| {
                let u = f32::from(i) / f32::from(SINE_POINTS);
                (u, (u * TAU).sin())
            })
            .collect(),
        Waveform::Square => pulse(0.5),
        Waveform::Pulse => pulse(0.25),
        Waveform::Triangle => vec![(0.0, 0.0), (0.25, 1.0), (0.75, -1.0), (1.0, 0.0)],
        Waveform::Saw => vec![(0.0, -1.0), (0.5, 1.0), (0.5, -1.0), (1.0, 1.0)],
        // Un ciclo de (sierra + pulso 25 %) / 2, escalado para llenar el icono: sube, cae al
        // final del pulso y vuelve a subir (en el borde del ciclo los saltos se anulan).
        Waveform::SawPulse => vec![(0.0, 0.0), (0.25, 1.0 / 3.0), (0.25, -1.0), (1.0, 0.0)],
        Waveform::Noise => {
            let last = f32::from(u8::try_from(NOISE_LEVELS.len() - 1).unwrap_or(1));
            (0u8..)
                .zip(NOISE_LEVELS)
                .map(|(i, v)| (f32::from(i) / last, v))
                .collect()
        }
        // Una vibración que se apaga, como la cuerda al pulsarla (spec 021).
        Waveform::Pluck => (0..=PLUCK_POINTS)
            .map(|i| {
                let u = f32::from(i) / f32::from(PLUCK_POINTS);
                (u, (-PLUCK_DECAY * u).exp() * (u * PLUCK_CYCLES * TAU).sin())
            })
            .collect(),
    }
}

fn pulse(duty: f32) -> Vec<(f32, f32)> {
    vec![
        (0.0, -1.0),
        (0.0, 1.0),
        (duty, 1.0),
        (duty, -1.0),
        (1.0, -1.0),
    ]
}

/// Dibuja el icono de `waveform` centrado en `rect` (pantalla), con el tamaño dado.
pub fn paint(painter: &Painter, rect: Rect, size: (f32, f32), waveform: Waveform, stroke: Stroke) {
    let (w, h) = size;
    let center = rect.center();
    let points = icon_points(waveform)
        .into_iter()
        .map(|(u, v)| pos2(center.x - w / 2.0 + u * w, center.y - v * h / 2.0))
        .collect();
    painter.line(points, stroke);
}

/// Trazo de un icono con el color dado.
pub fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke::new(width, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_stay_in_unit_box_and_span_the_cycle() {
        for w in Waveform::ALL {
            let points = icon_points(w);
            assert!(points.len() >= 4, "{w:?}");
            for (u, v) in &points {
                assert!((0.0..=1.0).contains(u) && (-1.0..=1.0).contains(v), "{w:?}");
            }
            assert!(points[0].0.abs() < 1e-6, "{w:?} empieza en 0");
            assert!(
                (points.last().unwrap().0 - 1.0).abs() < 1e-6,
                "{w:?} acaba en 1"
            );
        }
    }

    #[test]
    fn pulse_icon_shows_its_duty_cycle() {
        let high = |w| {
            icon_points(w)
                .windows(2)
                .filter(|p| p[0].1 > 0.0 && p[1].1 > 0.0)
                .map(|p| p[1].0 - p[0].0)
                .sum::<f32>()
        };
        assert!((high(Waveform::Square) - 0.5).abs() < 1e-6);
        assert!((high(Waveform::Pulse) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn pluck_icon_fades_out() {
        let points = icon_points(Waveform::Pluck);
        let (first, last) = points.split_at(points.len() / 2);
        let peak = |p: &[(f32, f32)]| p.iter().map(|(_, v)| v.abs()).fold(0.0, f32::max);
        assert!(peak(last) < 0.5 * peak(first));
    }
}

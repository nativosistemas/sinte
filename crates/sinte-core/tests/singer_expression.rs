//! Expresión de Sinte Voz (spec 022, Historia 3): vibrato, portamento, FORMANT, BREATH y
//! velocidad.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::singer::{
    brightness, cents, formants, periodicity, pitch_hz, pitch_in, render_notes,
    render_with_velocity, rms,
};
use sinte_core::singer::SingerParamId as P;

const SR: u32 = 48_000;

#[test]
fn vibrato_starts_after_the_delay_and_reaches_its_depth() {
    let set = [
        (P::Vibrato, 50.0),
        (P::VibRate, 5.0),
        (P::VibDelay, 300.0),
        (P::ReverbMix, 0.0),
    ];
    let x = render_notes(SR, &set, "a", &[(69, 0.2, 2.0)], 2.4, 256);
    let dev = |t: f64| cents(pitch_in(&x, SR, t, t + 0.03, 300.0, 600.0), 440.0);
    // Antes del retardo (vocal en 0,2 s + 0,3 s): sin vibrato.
    for t in [0.25, 0.3, 0.4, 0.45] {
        assert!(dev(t).abs() < 5.0, "t {t}: {}", dev(t));
    }
    // Después de la entrada gradual: ±50 cents (la ventana de 30 ms suaviza un poco el pico).
    let max = (0..40)
        .map(|k| dev(1.0 + f64::from(k) * 0.02).abs())
        .fold(0.0, f64::max);
    assert!((38.0..60.0).contains(&max), "máximo {max}");
}

#[test]
fn portamento_glides_in_the_set_time() {
    let set = [
        (P::Vibrato, 0.0),
        (P::Portamento, 100.0),
        (P::ReverbMix, 0.0),
    ];
    let x = render_notes(SR, &set, "a a", &[(69, 0.2, 0.6), (81, 0.8, 0.6)], 1.6, 256);
    let semis = |t: f64| 69.0 + cents(pitch_in(&x, SR, t, t + 0.012, 380.0, 1000.0), 440.0) / 100.0;
    assert!((semis(0.7) - 69.0).abs() < 0.1);
    let mid = semis(0.844);
    assert!(mid > 72.0 && mid < 78.0, "a mitad del portamento: {mid}");
    assert!((semis(0.92) - 81.0).abs() < 0.1, "{}", semis(0.92));
}

#[test]
fn formant_scales_formants_but_not_pitch() {
    let base = [(P::Vibrato, 0.0), (P::ReverbMix, 0.0)];
    let shifted = [(P::Vibrato, 0.0), (P::ReverbMix, 0.0), (P::Formant, 0.2)];
    // Fundamental grave: armónicos densos para que el LPC mida bien F1.
    let a = render_notes(SR, &base, "e", &[(36, 0.2, 1.5)], 2.0, 256);
    let b = render_notes(SR, &shifted, "e", &[(36, 0.2, 1.5)], 2.0, 256);
    let (a1, a2) = formants(&a, SR, 0.6, 1.4);
    let (b1, b2) = formants(&b, SR, 0.6, 1.4);
    assert!((b1 / a1 - 1.2).abs() < 0.06, "F1 {a1} → {b1}");
    assert!((b2 / a2 - 1.2).abs() < 0.06, "F2 {a2} → {b2}");
    let (pa, pb) = (pitch_hz(&a, SR, 0.6, 1.4), pitch_hz(&b, SR, 0.6, 1.4));
    assert!(cents(pb, pa).abs() < 2.0);
}

#[test]
fn breath_adds_noise_and_keeps_the_vowel() {
    let clean = [(P::Vibrato, 0.0), (P::ReverbMix, 0.0), (P::Breath, 0.0)];
    let airy = [(P::Vibrato, 0.0), (P::ReverbMix, 0.0), (P::Breath, 0.6)];
    let a = render_notes(SR, &clean, "a", &[(48, 0.2, 1.5)], 2.0, 256);
    let b = render_notes(SR, &airy, "a", &[(48, 0.2, 1.5)], 2.0, 256);
    assert!(periodicity(&b, SR, 0.6, 1.0) < periodicity(&a, SR, 0.6, 1.0) - 0.05);
    let (f1, f2) = formants(&b, SR, 0.6, 1.4);
    assert!(
        (f1 / 830.0 - 1.0).abs() < 0.15 && (f2 / 1350.0 - 1.0).abs() < 0.15,
        "{f1} {f2}"
    );
}

#[test]
fn velocity_makes_it_louder_and_brighter() {
    let set = [(P::Vibrato, 0.0), (P::ReverbMix, 0.0), (P::VelSens, 1.0)];
    let soft = render_with_velocity(SR, &set, "a", &[(57, 0.2, 1.0)], 1.5, 256, 40);
    let loud = render_with_velocity(SR, &set, "a", &[(57, 0.2, 1.0)], 1.5, 256, 110);
    assert!(rms(&loud, SR, 0.5, 1.0) > 2.0 * rms(&soft, SR, 0.5, 1.0));
    assert!(brightness(&loud, SR, 0.5, 1.0) > brightness(&soft, SR, 0.5, 1.0));
}

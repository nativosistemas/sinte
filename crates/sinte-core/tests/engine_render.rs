//! Integración: el motor completo renderizado offline (US1, US2, SC-001, SC-006).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::large_stack_arrays
)]

use sinte_core::{
    Engine, Note, NoteEvent, ParamId, ParamSource, ParamStore, SampleRate, StereoFrame,
};

const SR_HZ: u32 = 48_000;

fn engine_with(store: &ParamStore) -> Engine {
    let mut e = Engine::new(SampleRate::for_render(SR_HZ).unwrap(), 1);
    e.set_params_immediate(&store.snapshot());
    e
}

fn note(v: u8) -> Note {
    Note::new(v).unwrap()
}

fn render(e: &mut Engine, frames: usize) -> Vec<StereoFrame> {
    let mut buf = vec![StereoFrame::SILENCE; frames];
    e.render(&mut buf);
    buf
}

/// Frecuencia por cruces ascendentes por cero con interpolación lineal.
fn measure_hz(samples: &[f32]) -> f64 {
    let mut crossings = Vec::new();
    for (i, w) in samples.windows(2).enumerate() {
        if w[0] < 0.0 && w[1] >= 0.0 {
            let frac = f64::from(-w[0] / (w[1] - w[0]));
            crossings.push(i as f64 + frac);
        }
    }
    assert!(crossings.len() > 2, "señal sin suficientes cruces");
    let span = crossings.last().unwrap() - crossings.first().unwrap();
    (crossings.len() - 1) as f64 * f64::from(SR_HZ) / span
}

fn sustained_left(store: &ParamStore, midi: u8) -> Vec<f32> {
    let mut e = engine_with(store);
    e.handle_event(NoteEvent::note_on(note(midi), 100));
    // Descarta el ataque (5 ms) y mide 0,5 s.
    render(&mut e, 480);
    render(&mut e, 24_000).iter().map(|f| f.l).collect()
}

fn assert_close(measured: f64, expected: f64) {
    let err = (measured - expected).abs() / expected;
    assert!(
        err < 0.005,
        "medido {measured:.3} Hz, esperado {expected:.3} Hz"
    );
}

#[test]
fn a4_sine_is_440_hz() {
    assert_close(measure_hz(&sustained_left(&ParamStore::new(), 69)), 440.0);
}

#[test]
fn tuning_is_accurate_across_piano_range() {
    for midi in (21..=108).step_by(7) {
        let expected = 440.0 * ((f64::from(midi) - 69.0) / 12.0).exp2();
        assert_close(
            measure_hz(&sustained_left(&ParamStore::new(), midi)),
            expected,
        );
    }
}

#[test]
fn coarse_plus_12_is_one_octave_up() {
    let store = ParamStore::new();
    store.set(ParamId::Coarse, 12.0).unwrap();
    assert_close(measure_hz(&sustained_left(&store, 69)), 880.0);
}

#[test]
fn fine_plus_100_cents_is_one_semitone_up() {
    let store = ParamStore::new();
    store.set(ParamId::Fine, 100.0).unwrap();
    assert_close(measure_hz(&sustained_left(&store, 69)), 466.163_76);
}

#[test]
fn detune_spreads_channels() {
    let store = ParamStore::new();
    store.set(ParamId::Detune, 50.0).unwrap();
    let mut e = engine_with(&store);
    e.handle_event(NoteEvent::note_on(note(69), 100));
    render(&mut e, 480);
    let buf = render(&mut e, 24_000);
    let l: Vec<f32> = buf.iter().map(|f| f.l).collect();
    let r: Vec<f32> = buf.iter().map(|f| f.r).collect();
    assert_close(measure_hz(&l), 440.0 * (-25.0_f64 / 1200.0).exp2());
    assert_close(measure_hz(&r), 440.0 * (25.0_f64 / 1200.0).exp2());
}

#[test]
fn volume_zero_is_digital_silence() {
    let store = ParamStore::new();
    store.set(ParamId::Volume, 0.0).unwrap();
    let samples = sustained_left(&store, 60);
    assert!(samples.iter().all(|s| s.abs() < 1e-6));
}

#[test]
fn volume_change_is_smoothed() {
    let store = ParamStore::new();
    let mut e = engine_with(&store);
    e.handle_event(NoteEvent::note_on(note(69), 100));
    render(&mut e, 4800);
    store.set(ParamId::Volume, 0.0).unwrap();
    e.set_params(&store.snapshot());
    let buf = render(&mut e, 48);
    // Tras 1 ms el volumen aún no ha caído a cero (τ = 10 ms).
    assert!(buf.iter().any(|f| f.l.abs() > 0.1));
}

#[test]
fn hard_left_pan_silences_right() {
    let store = ParamStore::new();
    store.set(ParamId::Pan, -1.0).unwrap();
    let mut e = engine_with(&store);
    e.handle_event(NoteEvent::note_on(note(69), 100));
    let buf = render(&mut e, 4800);
    assert!(buf.iter().all(|f| f.r.abs() < 1e-6));
    // Volumen 0,8 · pan izquierda 1 · voz POLY 0,5.
    assert!(buf.iter().any(|f| f.l.abs() > 0.35));
}

#[test]
fn invert_flips_polarity() {
    let plain = sustained_left(&ParamStore::new(), 69);
    let store = ParamStore::new();
    store.set(ParamId::Invert, 1.0).unwrap();
    let inverted = sustained_left(&store, 69);
    for (a, b) in plain.iter().zip(&inverted) {
        assert!((a + b).abs() < 1e-5);
    }
}

#[test]
fn legato_returns_to_previous_note() {
    let mut e = engine_with(&mono_store());
    e.handle_event(NoteEvent::note_on(note(60), 100));
    e.handle_event(NoteEvent::note_on(note(64), 100));
    e.handle_event(NoteEvent::NoteOff { note: note(64) });
    render(&mut e, 480);
    let l: Vec<f32> = render(&mut e, 24_000).iter().map(|f| f.l).collect();
    assert_close(measure_hz(&l), 261.625_57);
}

#[test]
fn release_ends_in_silence() {
    let mut e = engine_with(&ParamStore::new());
    e.handle_event(NoteEvent::note_on(note(69), 100));
    render(&mut e, 4800);
    e.handle_event(NoteEvent::NoteOff { note: note(69) });
    let tail = render(&mut e, 1500);
    assert!(!e.is_active());
    assert_eq!(*tail.last().unwrap(), StereoFrame::SILENCE);
    // Sin clic: el salto máximo entre muestras durante el release es pequeño.
    let max_step = tail
        .windows(2)
        .map(|w| (w[1].l - w[0].l).abs())
        .fold(0.0, f32::max);
    assert!(max_step < 0.1, "salto {max_step}");
}

#[test]
fn same_seed_is_bit_identical() {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 5.0).unwrap();
    store.set(ParamId::PhaseRand, 1.0).unwrap();
    let run = || {
        let mut e = engine_with(&store);
        e.handle_event(NoteEvent::note_on(note(60), 100));
        render(&mut e, 2048)
    };
    assert_eq!(run(), run());
}

#[test]
fn stereo_phase_change_reaches_cached_offsets() {
    let store = ParamStore::new();
    let mut e = engine_with(&store);
    e.handle_event(NoteEvent::note_on(note(69), 100));
    render(&mut e, 4800);
    store.set(ParamId::StereoPhase, 0.5).unwrap();
    e.set_params(&store.snapshot());
    // Tras 100 ms (10 τ) el desfase está asentado: R = −L para una senoidal.
    render(&mut e, 4800);
    for f in render(&mut e, 480) {
        assert!((f.l + f.r).abs() < 1e-3, "L={} R={}", f.l, f.r);
    }
}

/// Energía relativa por encima de `cutoff_hz` estimada con la diferencia de primer orden
/// (un paso alto crudo): sirve para comparar el brillo de dos señales.
fn brightness(samples: &[f32]) -> f32 {
    let diff: f32 = samples.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    let total: f32 = samples.iter().map(|s| s * s).sum();
    diff / total.max(f32::MIN_POSITIVE)
}

fn saw_store() -> ParamStore {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 4.0).unwrap();
    store
}

#[test]
fn low_pass_cutoff_darkens_a_saw() {
    let open = sustained_left(&saw_store(), 45);
    let store = saw_store();
    store.set(ParamId::Cutoff, 400.0).unwrap();
    let closed = sustained_left(&store, 45);
    assert!(
        brightness(&closed) < brightness(&open) * 0.1,
        "{} vs {}",
        brightness(&closed),
        brightness(&open)
    );
    // Sigue sonando a la misma frecuencia.
    assert_close(measure_hz(&closed), 110.0);
}

#[test]
fn filter_envelope_makes_a_pluck() {
    let store = saw_store();
    store.set(ParamId::Cutoff, 150.0).unwrap();
    store.set(ParamId::FilterEnvAmount, 1.0).unwrap();
    store.set(ParamId::FilterDecay, 100.0).unwrap();
    store.set(ParamId::FilterSustain, 0.0).unwrap();
    let mut e = engine_with(&store);
    e.handle_event(NoteEvent::note_on(note(45), 100));
    let start: Vec<f32> = render(&mut e, 2_400).iter().map(|f| f.l).collect();
    render(&mut e, 9_600);
    let held: Vec<f32> = render(&mut e, 4_800).iter().map(|f| f.l).collect();
    assert!(brightness(&start) > brightness(&held) * 5.0);
}

#[test]
fn high_pass_thins_the_sound() {
    let store = saw_store();
    store.set(ParamId::FilterType, 2.0).unwrap();
    store.set(ParamId::Cutoff, 2_000.0).unwrap();
    let thin = sustained_left(&store, 45);
    let full = sustained_left(&saw_store(), 45);
    assert!(brightness(&thin) > brightness(&full) * 5.0);
}

#[test]
fn max_resonance_never_clips_hard() {
    let store = saw_store();
    store.set(ParamId::Cutoff, 1_000.0).unwrap();
    store.set(ParamId::Resonance, 1.0).unwrap();
    store.set(ParamId::Volume, 1.0).unwrap();
    let samples = sustained_left(&store, 45);
    assert!(
        samples.iter().all(|s| s.abs() < 1.0),
        "saturación suave, sin recorte"
    );
}

fn mono_store() -> ParamStore {
    let store = ParamStore::new();
    store.set(ParamId::VoiceMode, 0.0).unwrap();
    store
}

/// Amplitud de la componente a `freq_hz` (Goertzel normalizado: un seno de amplitud A → A).
fn tone_level(samples: &[f32], freq_hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * freq_hz / f64::from(SR_HZ);
    let coeff = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    for &x in samples {
        let s0 = f64::from(x) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    2.0 * power.max(0.0).sqrt() / samples.len() as f64
}

fn midi_hz(midi: u8) -> f64 {
    440.0 * ((f64::from(midi) - 69.0) / 12.0).exp2()
}

#[test]
fn poly_plays_a_chord() {
    let mut e = engine_with(&ParamStore::new());
    for n in [60, 64, 67] {
        e.handle_event(NoteEvent::note_on(note(n), 100));
    }
    assert_eq!(e.active_voices(), 3);
    render(&mut e, 480);
    let l: Vec<f32> = render(&mut e, 24_000).iter().map(|f| f.l).collect();
    for n in [60, 64, 67] {
        let level = tone_level(&l, midi_hz(n));
        assert!(level > 0.25, "nota {n}: {level}");
    }
    assert!(tone_level(&l, midi_hz(62)) < 0.02, "nada entre medias");
}

#[test]
fn poly_note_off_releases_only_that_note() {
    let mut e = engine_with(&ParamStore::new());
    e.handle_event(NoteEvent::note_on(note(60), 100));
    e.handle_event(NoteEvent::note_on(note(64), 100));
    e.handle_event(NoteEvent::NoteOff { note: note(64) });
    render(&mut e, 4_800);
    assert_eq!(e.active_voices(), 1);
    let l: Vec<f32> = render(&mut e, 24_000).iter().map(|f| f.l).collect();
    assert!(tone_level(&l, midi_hz(60)) > 0.25);
    assert!(tone_level(&l, midi_hz(64)) < 0.01);
}

#[test]
fn same_note_reuses_its_voice() {
    let mut e = engine_with(&ParamStore::new());
    e.handle_event(NoteEvent::note_on(note(60), 100));
    e.handle_event(NoteEvent::NoteOff { note: note(60) });
    render(&mut e, 240);
    e.handle_event(NoteEvent::note_on(note(60), 100));
    e.handle_event(NoteEvent::note_on(note(60), 100));
    assert_eq!(e.active_voices(), 1);
}

#[test]
fn voice_stealing_keeps_the_newest_notes() {
    let store = ParamStore::new();
    store.set(ParamId::Volume, 1.0).unwrap();
    let mut e = engine_with(&store);
    // 9 notas pulsadas: la primera (48) se roba para la novena (72).
    let notes = [48, 50, 52, 53, 55, 57, 59, 60, 72];
    for n in notes {
        e.handle_event(NoteEvent::note_on(note(n), 100));
        render(&mut e, 48);
    }
    assert_eq!(e.active_voices(), 8);
    render(&mut e, 2_400);
    let l: Vec<f32> = render(&mut e, 24_000).iter().map(|f| f.l).collect();
    assert!(tone_level(&l, midi_hz(72)) > 0.1, "la nota nueva suena");
    assert!(tone_level(&l, midi_hz(48)) < 0.01, "la más antigua se robó");
    assert!(
        l.iter().all(|s| s.abs() <= 1.0),
        "limitador suave: nunca pasa de 1"
    );
}

#[test]
fn released_voices_are_stolen_before_held_ones() {
    let store = ParamStore::new();
    store.set(ParamId::Release, 2_000.0).unwrap();
    let mut e = engine_with(&store);
    for n in 60..68 {
        e.handle_event(NoteEvent::note_on(note(n), 100));
    }
    // 60 (la más antigua) sigue pulsada; 65 está en release.
    e.handle_event(NoteEvent::NoteOff { note: note(65) });
    e.handle_event(NoteEvent::note_on(note(80), 100));
    render(&mut e, 4_800);
    let l: Vec<f32> = render(&mut e, 24_000).iter().map(|f| f.l).collect();
    assert!(tone_level(&l, midi_hz(60)) > 0.1, "la pulsada sobrevive");
    assert!(tone_level(&l, midi_hz(65)) < 0.01, "la liberada se robó");
}

#[test]
fn mono_mode_keeps_the_original_level_and_one_voice() {
    let mut e = engine_with(&mono_store());
    e.handle_event(NoteEvent::note_on(note(60), 100));
    e.handle_event(NoteEvent::note_on(note(64), 100));
    assert_eq!(e.active_voices(), 1);
    render(&mut e, 480);
    let l: Vec<f32> = render(&mut e, 24_000).iter().map(|f| f.l).collect();
    // Seno: volumen 0,8 · pan −3 dB, como antes de la polifonía.
    let expected = 0.8 * std::f64::consts::FRAC_1_SQRT_2;
    assert!((tone_level(&l, midi_hz(64)) - expected).abs() < 0.01);
    assert!(tone_level(&l, midi_hz(60)) < 0.01);
}

#[test]
fn switching_mode_releases_everything() {
    let store = ParamStore::new();
    let mut e = engine_with(&store);
    for n in [60, 64, 67] {
        e.handle_event(NoteEvent::note_on(note(n), 100));
    }
    render(&mut e, 480);
    store.set(ParamId::VoiceMode, 0.0).unwrap();
    e.set_params(&store.snapshot());
    let tail = render(&mut e, 4_800);
    assert!(!e.is_active());
    let max_step = tail
        .windows(2)
        .map(|w| (w[1].l - w[0].l).abs())
        .fold(0.0, f32::max);
    assert!(max_step < 0.1, "sin clic: {max_step}");
}

/// Frecuencias instantáneas (Hz) entre cruces ascendentes por cero consecutivos.
fn instantaneous_hz(samples: &[f32]) -> Vec<f64> {
    let mut crossings = Vec::new();
    for (i, w) in samples.windows(2).enumerate() {
        if w[0] < 0.0 && w[1] >= 0.0 {
            crossings.push(i as f64 + f64::from(-w[0] / (w[1] - w[0])));
        }
    }
    crossings
        .windows(2)
        .map(|c| f64::from(SR_HZ) / (c[1] - c[0]))
        .collect()
}

/// Pico por ventanas de `window` muestras.
fn window_peaks(samples: &[f32], window: usize) -> Vec<f32> {
    samples
        .chunks(window)
        .map(|c| c.iter().map(|s| s.abs()).fold(0.0, f32::max))
        .collect()
}

#[test]
fn vibrato_swings_pitch_by_its_depth() {
    let store = ParamStore::new();
    store.set(ParamId::LfoPitch, 50.0).unwrap();
    store.set(ParamId::LfoRate, 5.0).unwrap();
    let hz = instantaneous_hz(&sustained_left(&store, 69));
    let max = hz.iter().copied().fold(0.0, f64::max);
    let min = hz.iter().copied().fold(f64::MAX, f64::min);
    let up = 440.0 * (50.0_f64 / 1200.0).exp2();
    let down = 440.0 * (-50.0_f64 / 1200.0).exp2();
    assert!((max - up).abs() < 1.5, "máx {max:.2} vs {up:.2}");
    assert!((min - down).abs() < 1.5, "mín {min:.2} vs {down:.2}");
}

#[test]
fn tremolo_only_lowers_the_level() {
    let plain = window_peaks(&sustained_left(&ParamStore::new(), 69), 480);
    let store = ParamStore::new();
    store.set(ParamId::LfoAmp, 1.0).unwrap();
    store.set(ParamId::LfoRate, 2.0).unwrap();
    let peaks = window_peaks(&sustained_left(&store, 69), 480);
    let full = plain.iter().copied().fold(0.0, f32::max);
    let max = peaks.iter().copied().fold(0.0, f32::max);
    let min = peaks.iter().copied().fold(f32::MAX, f32::min);
    assert!(max <= full + 1e-4, "nunca más alto que sin LFO");
    assert!(max > full * 0.95, "{max} vs {full}");
    assert!(min < full * 0.1, "al 100 % llega casi a silencio: {min}");
}

#[test]
fn lfo_sweeps_the_filter() {
    let store = saw_store();
    store.set(ParamId::Cutoff, 300.0).unwrap();
    store.set(ParamId::LfoFilter, 1.0).unwrap();
    store.set(ParamId::LfoRate, 2.0).unwrap();
    let samples = sustained_left(&store, 45);
    let bright: Vec<f32> = samples.chunks(1_200).map(brightness).collect();
    let max = bright.iter().copied().fold(0.0, f32::max);
    let min = bright.iter().copied().fold(f32::MAX, f32::min);
    assert!(max > min * 10.0, "barrido: {min} → {max}");
}

#[test]
fn lfo_restarts_when_playing_from_silence() {
    let store = ParamStore::new();
    store.set(ParamId::LfoPitch, 100.0).unwrap();
    store.set(ParamId::LfoRate, 3.0).unwrap();
    let mut e = engine_with(&store);
    let take = |e: &mut Engine| {
        e.handle_event(NoteEvent::note_on(note(69), 100));
        let out = render(e, 4_800);
        e.handle_event(NoteEvent::NoteOff { note: note(69) });
        render(e, 7_777);
        assert!(!e.is_active());
        out
    };
    let first = take(&mut e);
    let second = take(&mut e);
    for (a, b) in first.iter().zip(&second) {
        assert!((a.l - b.l).abs() < 1e-4);
    }
}

/// Toca A4 durante `held` frames, la suelta y devuelve todo lo renderizado (`total` frames).
fn play_and_release(e: &mut Engine, held: usize, total: usize) -> Vec<f32> {
    e.handle_event(NoteEvent::note_on(note(69), 100));
    let mut out: Vec<f32> = render(e, held).iter().map(|f| f.l).collect();
    e.handle_event(NoteEvent::NoteOff { note: note(69) });
    out.extend(render(e, total - held).iter().map(|f| f.l));
    out
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

#[test]
fn delay_echoes_ring_after_the_note_ends() {
    let store = ParamStore::new();
    store.set(ParamId::DelayTime, 200.0).unwrap();
    store.set(ParamId::DelayFeedback, 0.0).unwrap();
    store.set(ParamId::DelayMix, 1.0).unwrap();
    let mut e = engine_with(&store);
    // Nota de 50 ms (2 400 frames) + release de 30 ms: el eco llega 200 ms después.
    let out = play_and_release(&mut e, 2_400, 24_000);
    assert!(
        rms(&out[5_000..9_000]) < 1e-4,
        "silencio entre la nota y el eco"
    );
    let echo = rms(&out[9_700..12_000]);
    let dry = rms(&out[100..2_300]);
    assert!(
        (echo / dry - 1.0).abs() < 0.05,
        "eco con MIX 100 %: {echo} vs {dry}"
    );
    assert!(
        rms(&out[15_000..]) < 1e-4,
        "sin realimentación, un solo eco"
    );
}

#[test]
fn reverb_tail_outlives_the_note_and_then_stops() {
    let store = ParamStore::new();
    store.set(ParamId::ReverbMix, 0.6).unwrap();
    store.set(ParamId::ReverbSize, 0.8).unwrap();
    let mut e = engine_with(&store);
    let out = play_and_release(&mut e, 4_800, 24_000);
    assert!(!e.is_active(), "las voces terminaron");
    assert!(e.is_ringing(), "la reverb sigue");
    assert!(rms(&out[12_000..24_000]) > 1e-3, "cola audible tras soltar");
    // Con MIX a 0 la cola se extingue y el motor vuelve al silencio exacto.
    store.set(ParamId::ReverbMix, 0.0).unwrap();
    e.set_params(&store.snapshot());
    let mut frames = 0;
    while e.is_ringing() && frames < 48_000 * 30 {
        e.next_frame();
        frames += 1;
    }
    assert!(!e.is_ringing());
    assert_eq!(e.next_frame(), StereoFrame::SILENCE);
}

#[test]
fn effects_with_zero_mix_do_not_touch_the_sound() {
    let plain = sustained_left(&saw_store(), 57);
    let store = saw_store();
    store.set(ParamId::DelayTime, 33.0).unwrap();
    store.set(ParamId::DelayFeedback, 0.9).unwrap();
    store.set(ParamId::ReverbSize, 1.0).unwrap();
    store.set(ParamId::ReverbDamp, 0.0).unwrap();
    let with_fx_off = sustained_left(&store, 57);
    assert_eq!(plain, with_fx_off, "bit a bit");
}

#[test]
fn heavy_effects_stay_bounded() {
    let store = saw_store();
    store.set(ParamId::Volume, 1.0).unwrap();
    store.set(ParamId::DelayFeedback, 0.9).unwrap();
    store.set(ParamId::DelayTime, 30.0).unwrap();
    store.set(ParamId::DelayMix, 1.0).unwrap();
    store.set(ParamId::ReverbSize, 1.0).unwrap();
    store.set(ParamId::ReverbMix, 1.0).unwrap();
    let mut e = engine_with(&store);
    for n in [48, 52, 55, 60, 64] {
        e.handle_event(NoteEvent::note_on(note(n), 100));
    }
    for f in render(&mut e, 96_000) {
        assert!(f.l.is_finite() && f.r.is_finite() && f.l.abs() <= 1.0 && f.r.abs() <= 1.0);
    }
}

// --- Spec 012: sub-oscilador, PWM y chorus ---

#[test]
fn sub_adds_the_octave_below() {
    let store = ParamStore::new();
    let without = tone_level(&sustained_left(&store, 57), 110.0);
    store.set(ParamId::SubLevel, 1.0).unwrap();
    let with = tone_level(&sustained_left(&store, 57), 110.0);
    assert!(with > 10.0 * without.max(1e-6), "sin {without}, con {with}");
}

/// Fracción de muestras positivas (ciclo de trabajo de un pulso).
fn duty(samples: &[f32]) -> f32 {
    samples.iter().filter(|x| **x > 0.0).count() as f32 / samples.len() as f32
}

fn pulse_store(pw: f32) -> ParamStore {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 3.0).unwrap();
    store.set(ParamId::PulseWidth, pw).unwrap();
    store
}

#[test]
fn pulse_width_sets_the_duty_cycle() {
    for pw in [0.1, 0.25, 0.5] {
        let d = duty(&sustained_left(&pulse_store(pw), 45));
        assert!((d - pw).abs() < 0.02, "PW {pw}: medido {d}");
    }
}

#[test]
fn lfo_pwm_moves_the_duty_cycle() {
    let store = pulse_store(0.5);
    store.set(ParamId::LfoRate, 2.0).unwrap();
    store.set(ParamId::LfoPwm, 1.0).unwrap();
    let s = sustained_left(&store, 45);
    // Ciclo de trabajo medido en ventanas de 20 ms: debe recorrer un rango amplio.
    let duties: Vec<f32> = s.chunks(960).map(duty).collect();
    let (lo, hi) = duties
        .iter()
        .fold((1.0_f32, 0.0_f32), |(lo, hi), d| (lo.min(*d), hi.max(*d)));
    assert!(hi - lo > 0.5, "rango {lo}..{hi}");
}

#[test]
fn chorus_widens_a_centered_note() {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 4.0).unwrap();
    store.set(ParamId::ChorusMode, 1.0).unwrap();
    let mut e = engine_with(&store);
    e.handle_event(NoteEvent::note_on(note(57), 100));
    let buf = render(&mut e, 24_000);
    let diff = buf.iter().map(|f| (f.l - f.r).abs()).fold(0.0, f32::max);
    assert!(diff > 0.05, "{diff}");
    assert!(buf.iter().all(|f| f.l.abs() <= 1.0 && f.r.abs() <= 1.0));
}

#[test]
fn saw_pulse_mixes_both_and_follows_pwm() {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 6.0).unwrap();
    let mix = sustained_left(&store, 45);
    store.set(ParamId::Waveform, 4.0).unwrap();
    let saw = sustained_left(&store, 45);
    assert_close(measure_hz(&saw), 110.0);
    let differs = mix.iter().zip(&saw).any(|(a, b)| (a - b).abs() > 0.1);
    assert!(differs, "la mezcla no es solo la sierra");
    assert!(mix.iter().all(|x| x.abs() <= 1.0));
    // El PW cambia la mezcla (su parte de pulso).
    store.set(ParamId::Waveform, 6.0).unwrap();
    store.set(ParamId::PulseWidth, 0.5).unwrap();
    let wide = sustained_left(&store, 45);
    assert!(mix.iter().zip(&wide).any(|(a, b)| (a - b).abs() > 0.1));
}

// --- Spec 021: cuerda pulsada (Karplus-Strong) ---

fn pluck_store() -> ParamStore {
    let store = ParamStore::new();
    store.set(ParamId::Waveform, 7.0).unwrap();
    store
}

#[test]
fn pluck_rings_at_the_played_note() {
    for midi in [45_u8, 57, 69] {
        let s = sustained_left(&pluck_store(), midi);
        let hz = midi_hz(midi);
        let at = tone_level(&s, hz);
        let below = tone_level(&s, hz * 0.944);
        let above = tone_level(&s, hz * 1.059);
        assert!(
            at > 5.0 * below.max(above),
            "nota {midi}: {at} contra {below} / {above}"
        );
    }
}

#[test]
fn pluck_fades_while_the_key_is_held() {
    let mut e = engine_with(&pluck_store());
    e.handle_event(NoteEvent::note_on(note(57), 100));
    let early: Vec<f32> = render(&mut e, 4_800).iter().map(|f| f.l).collect();
    render(&mut e, 96_000);
    let late: Vec<f32> = render(&mut e, 4_800).iter().map(|f| f.l).collect();
    assert!(
        rms(&late) < 0.5 * rms(&early),
        "{} → {}",
        rms(&early),
        rms(&late)
    );
}

#[test]
fn pluck_tone_does_not_touch_other_waveforms() {
    let store = saw_store();
    let a = sustained_left(&store, 45);
    store.set(ParamId::PluckTone, 1.0).unwrap();
    let b = sustained_left(&store, 45);
    assert_eq!(a, b);
}

#[test]
fn pluck_tone_brightens_the_string() {
    let store = pluck_store();
    store.set(ParamId::PluckTone, 0.0).unwrap();
    let dark = brightness(&sustained_left(&store, 45));
    store.set(ParamId::PluckTone, 1.0).unwrap();
    let bright = brightness(&sustained_left(&store, 45));
    assert!(bright > 1.5 * dark, "oscuro {dark}, brillante {bright}");
}

#[test]
fn pluck_chord_stays_bounded() {
    let store = pluck_store();
    store.set(ParamId::PluckTone, 1.0).unwrap();
    let mut e = engine_with(&store);
    for midi in [40_u8, 45, 50, 55, 59, 64] {
        e.handle_event(NoteEvent::note_on(note(midi), 127));
    }
    let buf = render(&mut e, 48_000);
    assert!(
        buf.iter()
            .all(|f| f.l.is_finite() && f.l.abs() <= 1.0 && f.r.abs() <= 1.0)
    );
    assert!(buf.iter().any(|f| f.l.abs() > 0.05));
}

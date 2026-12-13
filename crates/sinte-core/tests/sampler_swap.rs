//! Integración: entrega y retiro del sample sin tocar el hilo de audio (spec 014, FR-1414,
//! FR-1415, SC-1403, research R4 y R7).
//!
//! El punto (f) de T015 (contar reservas durante `render`) exige un asignador global con
//! `unsafe`, que el Principio III prohíbe: se cubre por revisión (el camino de `render` no
//! contiene `Vec`, `Box` ni `Arc::new`).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use sinte_core::sampler::{Channels, SampleBuffer, SampleLink, SampleSwap, Sampler, SamplerShared};
use sinte_core::{EngineMetrics, Note, NoteEvent, SampleRate, StereoFrame};
use std::sync::Arc;

const BLOCK: usize = 256;

fn constant(value: f32, frames: usize) -> Arc<SampleBuffer> {
    Arc::new(SampleBuffer::new(Channels::Mono, 48_000, vec![value; frames].into()).unwrap())
}

fn setup() -> (Sampler, SampleLink, Arc<SamplerShared>) {
    let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
    let (s, link) = Sampler::new(SampleRate::for_render(48_000).unwrap(), shared.clone());
    (s, link, shared)
}

fn block(s: &mut Sampler) -> Vec<StereoFrame> {
    let mut out = vec![StereoFrame::SILENCE; BLOCK];
    s.render(&mut out);
    out
}

fn on(s: &mut Sampler, note: u8) {
    s.handle_event(NoteEvent::note_on(Note::new(note).unwrap(), 127));
}

fn swap(link: &mut SampleLink, buffer: Option<Arc<SampleBuffer>>, id: u64) {
    link.swaps.push(SampleSwap { buffer, id }).unwrap();
}

#[test]
fn without_sample_a_note_is_exact_silence() {
    let (mut s, _link, _) = setup();
    on(&mut s, 60);
    assert!(block(&mut s).iter().all(|f| *f == StereoFrame::SILENCE));
    assert_eq!(s.active_voices(), 0);
}

#[test]
fn a_swap_applies_on_the_next_block_and_publishes_its_id() {
    let (mut s, mut link, shared) = setup();
    swap(&mut link, Some(constant(0.5, 48_000)), 3);
    assert_eq!(shared.active_sample_id(), 0);
    block(&mut s);
    assert_eq!(shared.active_sample_id(), 3);
    on(&mut s, 60);
    assert!(block(&mut s).iter().any(|f| f.l.abs() > 0.01));
}

#[test]
fn swapping_with_notes_fades_and_retires_the_old_sample() {
    let (mut s, mut link, shared) = setup();
    let old = constant(0.5, 48_000);
    swap(&mut link, Some(old.clone()), 1);
    block(&mut s);
    on(&mut s, 60);
    let before = block(&mut s);
    let new = constant(-0.5, 48_000);
    swap(&mut link, Some(new.clone()), 2);
    let during = block(&mut s);
    assert_eq!(shared.active_sample_id(), 2);
    // Fundido de 3 ms (144 frames): sin saltos bruscos entre muestras.
    let mut prev = before[BLOCK - 1].l;
    for f in &during {
        assert!((f.l - prev).abs() < 0.02, "salto {prev} → {}", f.l);
        prev = f.l;
    }
    // Las voces antiguas callan; el viejo sample vuelve por la cola de retiro.
    block(&mut s);
    assert_eq!(s.active_voices(), 0);
    let retired = link.retired.pop().unwrap();
    assert!(Arc::ptr_eq(&retired, &old));
    drop(retired);
    assert_eq!(Arc::strong_count(&old), 1);
    // La nota siguiente usa el sample nuevo (negativo).
    on(&mut s, 60);
    let after = block(&mut s);
    assert!(after.iter().any(|f| f.l < -0.01));
    assert!(after.iter().all(|f| f.l <= 0.0));
}

#[test]
fn pending_swaps_wait_for_room_in_the_retire_queue_and_the_last_wins() {
    let (mut s, mut link, shared) = setup();
    let samples: Vec<_> = (0..10).map(|i| constant(0.1 * i as f32, 1_000)).collect();
    let mut next = 0;
    let mut retired = Vec::new();
    // El productor empuja cuando hay hueco y no vacía la cola de retiro hasta el final.
    for _ in 0..50 {
        while next < samples.len() && link.swaps.slots() > 0 {
            swap(&mut link, Some(samples[next].clone()), next as u64 + 1);
            next += 1;
        }
        block(&mut s);
        if link.retired.slots() == link.retired.buffer().capacity() || next == samples.len() {
            while let Ok(old) = link.retired.pop() {
                retired.push(old);
            }
        }
    }
    assert_eq!(next, samples.len());
    assert_eq!(shared.active_sample_id(), 10);
    // Todos menos el último vuelven por la cola de retiro, en orden.
    assert_eq!(retired.len(), 9);
    for (i, old) in retired.iter().enumerate() {
        assert!(Arc::ptr_eq(old, &samples[i]));
    }
}

#[test]
fn a_hundred_swaps_with_notes_sounding_stay_finite_and_audible() {
    let (mut s, mut link, _) = setup();
    swap(&mut link, Some(constant(0.4, 48_000)), 1);
    block(&mut s);
    for i in 0..100_u64 {
        on(&mut s, 48 + u8::try_from(i % 24).unwrap());
        let value = if i % 2 == 0 { 0.3 } else { -0.3 };
        swap(&mut link, Some(constant(value, 48_000)), i + 2);
        let out = block(&mut s);
        for f in &out {
            assert!(f.l.is_finite() && f.r.is_finite());
        }
        while link.retired.pop().is_ok() {}
        // La nota tocada después del swap suena con el sample nuevo.
        on(&mut s, 72);
        assert!(block(&mut s).iter().any(|f| f.l.abs() > 0.01), "bloque {i}");
    }
}

#[test]
fn unloading_returns_to_silence() {
    let (mut s, mut link, shared) = setup();
    swap(&mut link, Some(constant(0.5, 48_000)), 1);
    block(&mut s);
    swap(&mut link, None, 0);
    block(&mut s);
    block(&mut s);
    assert_eq!(shared.active_sample_id(), 0);
    assert!(link.retired.pop().is_ok());
    on(&mut s, 60);
    assert!(block(&mut s).iter().all(|f| *f == StereoFrame::SILENCE));
}

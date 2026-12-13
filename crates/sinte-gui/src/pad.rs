//! Teclado en pantalla: piano de tres octavas que se toca con el ratón o el dedo, como
//! alternativa al teclado del ordenador.
//!
//! Pulsar una tecla envía Note On; arrastrar sobre otras teclas hace un glissando legato
//! (Note On de la nueva antes del Note Off de la anterior); soltar envía Note Off.
//! La octava base es la misma que la del teclado del ordenador (`Z` / `X` o los botones).

use crate::keyboard::{key_hint, note_for};
use crate::layout::{DesignRect, KEYBOARD, Layout};
use crate::panels::Hit;
use crate::theme::{
    ACCENT_OSC, FONT_LABEL, FONT_SMALL, KEY_BLACK, KEY_LABEL, KEY_WHITE, KEY_WHITE_EDGE, TEXT,
    TEXT_DIM, TEXT_ON_ACCENT,
};
use crate::widgets::frame;
use crate::widgets::paint::text;
use egui::{Align2, Painter, Stroke};
use sinte_core::{Note, NoteEvent};

/// Ancho de la columna de controles (octava y HOLD) a la izquierda de las teclas (diseño).
const CONTROLS_W: f32 = 128.0;
/// Geometría del teclado de Sinte (el módulo `KEYBOARD` de su lienzo).
pub const SINTE_PAD: PadGeometry = PadGeometry::new(KEYBOARD);
/// Borde superior de las teclas (diseño).
pub const PAD_TOP: f32 = SINTE_PAD.pad_top();
/// Alto de las teclas (diseño).
pub const PAD_HEIGHT: f32 = SINTE_PAD.pad_height();
/// Borde izquierdo de las teclas (diseño).
pub const KEYS_LEFT: f32 = SINTE_PAD.keys_left();
/// Ancho total de las teclas (diseño).
pub const KEYS_WIDTH: f32 = SINTE_PAD.keys_width();
/// Teclas blancas: tres octavas completas más el C final.
pub const WHITE_KEYS: u8 = 22;
/// Proporción del ancho de una tecla negra respecto a una blanca.
const BLACK_WIDTH_RATIO: f32 = 0.6;
/// Proporción del alto de una tecla negra respecto al pad.
const BLACK_HEIGHT_RATIO: f32 = 0.62;
/// Semitono (relativo a C) de cada tecla blanca de una octava.
const WHITE_SEMITONES: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Nombres de las notas para las etiquetas de los C.
const C_LABEL_PREFIX: &str = "C";
/// Velocidad fija de las notas del pad.
pub const PAD_VELOCITY: u8 = 100;

/// Rectángulo completo de las teclas (diseño).
pub const KEYS: DesignRect = SINTE_PAD.keys();

/// Tecla del pad: semitono relativo al C base (0..=24) y su rectángulo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadKey {
    /// Semitono relativo al C de la octava base.
    pub semitone: u8,
    /// ¿Tecla negra?
    pub black: bool,
    /// Rectángulo de diseño.
    pub rect: DesignRect,
}

/// Semitono de la tecla blanca `index` (`0..WHITE_KEYS`).
fn white_semitone(index: u8) -> u8 {
    let octave = index / 7;
    let degree = usize::from(index % 7);
    octave * 12 + WHITE_SEMITONES.get(degree).copied().unwrap_or(0)
}

/// ¿Hay tecla negra a la derecha de la tecla blanca `index`? (C, D, F, G, A).
fn has_black_after(index: u8) -> bool {
    index + 1 < WHITE_KEYS && matches!(index % 7, 0 | 1 | 3 | 4 | 5)
}

/// Teclas blancas del teclado de Sinte, de izquierda a derecha.
pub fn white_keys() -> impl Iterator<Item = PadKey> {
    SINTE_PAD.white_keys()
}

/// Teclas negras del teclado de Sinte, de izquierda a derecha.
pub fn black_keys() -> impl Iterator<Item = PadKey> {
    SINTE_PAD.black_keys()
}

/// Semitono bajo el punto de diseño `(x, y)` del teclado de Sinte.
pub fn semitone_at(x: f32, y: f32) -> Option<u8> {
    SINTE_PAD.semitone_at(x, y)
}

/// Botón «bajar octava» (diseño).
pub const OCTAVE_DOWN: DesignRect = SINTE_PAD.octave_down();
/// Botón «subir octava» (diseño).
pub const OCTAVE_UP: DesignRect = SINTE_PAD.octave_up();
/// Botón HOLD (diseño), bajo los controles de octava.
pub const HOLD_BUTTON: DesignRect = SINTE_PAD.hold_button();

/// Zonas interactivas del teclado de Sinte y sus controles.
pub fn hit_rects() -> Vec<Hit> {
    SINTE_PAD.hit_rects()
}

/// Geometría de un teclado en pantalla dentro de su módulo: la usan Sinte y el sampler
/// (spec 014), cada uno con el rectángulo de su lienzo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadGeometry {
    /// Módulo que contiene los controles y las teclas.
    pub area: DesignRect,
}

impl PadGeometry {
    /// Teclado que ocupa `area`.
    pub const fn new(area: DesignRect) -> Self {
        Self { area }
    }

    /// Borde superior de las teclas.
    pub const fn pad_top(&self) -> f32 {
        self.area.y + 8.0
    }

    /// Alto de las teclas.
    pub const fn pad_height(&self) -> f32 {
        self.area.h - 16.0
    }

    /// Borde izquierdo de las teclas.
    pub const fn keys_left(&self) -> f32 {
        self.area.x + CONTROLS_W
    }

    /// Ancho total de las teclas.
    pub const fn keys_width(&self) -> f32 {
        self.area.w - CONTROLS_W - 8.0
    }

    /// Rectángulo de las teclas.
    pub const fn keys(&self) -> DesignRect {
        DesignRect::new(
            self.keys_left(),
            self.pad_top(),
            self.keys_width(),
            self.pad_height(),
        )
    }

    /// Botón «bajar octava».
    pub const fn octave_down(&self) -> DesignRect {
        DesignRect::new(self.area.x + 12.0, self.pad_top() + 18.0, 30.0, 28.0)
    }

    /// Botón «subir octava».
    pub const fn octave_up(&self) -> DesignRect {
        DesignRect::new(self.area.x + 86.0, self.pad_top() + 18.0, 30.0, 28.0)
    }

    /// Botón HOLD.
    pub const fn hold_button(&self) -> DesignRect {
        DesignRect::new(self.area.x + 12.0, self.pad_top() + 58.0, 104.0, 34.0)
    }

    fn white_width(&self) -> f32 {
        self.keys_width() / f32::from(WHITE_KEYS)
    }

    /// Teclas blancas, de izquierda a derecha.
    pub fn white_keys(self) -> impl Iterator<Item = PadKey> {
        let w = self.white_width();
        (0..WHITE_KEYS).map(move |i| PadKey {
            semitone: white_semitone(i),
            black: false,
            rect: DesignRect {
                x: self.keys_left() + f32::from(i) * w,
                y: self.pad_top(),
                w,
                h: self.pad_height(),
            },
        })
    }

    /// Teclas negras, de izquierda a derecha.
    pub fn black_keys(self) -> impl Iterator<Item = PadKey> {
        let w = self.white_width();
        let bw = w * BLACK_WIDTH_RATIO;
        (0..WHITE_KEYS)
            .filter(|&i| has_black_after(i))
            .map(move |i| PadKey {
                semitone: white_semitone(i) + 1,
                black: true,
                rect: DesignRect {
                    x: self.keys_left() + f32::from(i + 1) * w - bw / 2.0,
                    y: self.pad_top(),
                    w: bw,
                    h: self.pad_height() * BLACK_HEIGHT_RATIO,
                },
            })
    }

    /// Semitono bajo el punto de diseño `(x, y)`; las negras tienen prioridad.
    pub fn semitone_at(self, x: f32, y: f32) -> Option<u8> {
        self.black_keys()
            .chain(self.white_keys())
            .find(|k| k.rect.contains(x, y))
            .map(|k| k.semitone)
    }

    /// Zonas interactivas del teclado y sus controles.
    pub fn hit_rects(&self) -> Vec<Hit> {
        vec![
            ("octave_down", self.octave_down()),
            ("octave_up", self.octave_up()),
            ("hold", self.hold_button()),
            ("keys", self.keys()),
        ]
    }

    /// Dibuja el marco, las teclas y la lectura de octava (ver [`paint`]).
    pub fn paint(
        &self,
        painter: &Painter,
        layout: &Layout,
        octave: u8,
        is_lit: &dyn Fn(u8) -> bool,
    ) {
        frame::module(painter, layout, self.area, None, ACCENT_OSC);
        self.paint_white_keys(painter, layout, octave, is_lit);
        self.paint_black_keys(painter, layout, is_lit);
        self.paint_octave(painter, layout, octave);
    }
}

/// Nota que suena desde el pad (un solo puntero).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadState {
    held: Option<Note>,
}

impl PadState {
    /// Nota pulsada actualmente.
    pub const fn held(&self) -> Option<Note> {
        self.held
    }

    /// Lleva el pad a `target` y devuelve los eventos necesarios, en orden.
    ///
    /// Al cambiar de nota con el botón pulsado, el Note On de la nueva va antes que el
    /// Note Off de la anterior: el motor (prioridad a la última nota) hace legato sin
    /// redisparar la envolvente.
    pub fn update(&mut self, target: Option<Note>) -> [Option<NoteEvent>; 2] {
        if target == self.held {
            return [None, None];
        }
        let on = target.map(|note| NoteEvent::note_on(note, PAD_VELOCITY));
        let off = self.held.map(|note| NoteEvent::NoteOff { note });
        self.held = target;
        [on, off]
    }

    /// Olvida la nota pulsada sin generar eventos (p. ej. tras un All Notes Off).
    pub fn reset(&mut self) {
        self.held = None;
    }
}

/// Nota correspondiente a un semitono del pad para la octava base dada.
pub fn pad_note(octave: u8, semitone: u8) -> Option<Note> {
    note_for(octave, semitone)
}

/// Dibuja el teclado de Sinte. `is_lit(semitone)` indica qué teclas suenan. Los botones
/// (octava, HOLD) los dibuja quien procesa su interacción.
pub fn paint(painter: &Painter, layout: &Layout, octave: u8, is_lit: &dyn Fn(u8) -> bool) {
    SINTE_PAD.paint(painter, layout, octave, is_lit);
}

impl PadGeometry {
    fn paint_white_keys(
        &self,
        painter: &Painter,
        layout: &Layout,
        octave: u8,
        is_lit: &dyn Fn(u8) -> bool,
    ) {
        let rounding = layout.len(3.0);
        let edge = Stroke::new(layout.len(1.0), KEY_WHITE_EDGE);
        for key in self.white_keys() {
            let rect = key.rect.to_screen(layout).shrink(layout.len(0.75));
            let lit = is_lit(key.semitone);
            painter.rect_filled(rect, rounding, if lit { ACCENT_OSC } else { KEY_WHITE });
            painter.rect_stroke(rect, rounding, edge, egui::StrokeKind::Inside);
            let (cx, _) = key.rect.center();
            let color = if lit { TEXT_ON_ACCENT } else { KEY_LABEL };
            let bottom = Align2::CENTER_BOTTOM;
            if key.semitone % 12 == 0 {
                let label = format!(
                    "{C_LABEL_PREFIX}{}",
                    u16::from(octave) + u16::from(key.semitone / 12)
                );
                text(
                    painter,
                    layout,
                    (cx, key.rect.bottom() - 5.0),
                    bottom,
                    label,
                    FONT_SMALL,
                    color,
                );
            }
            if let Some(hint) = key_hint(key.semitone) {
                text(
                    painter,
                    layout,
                    (cx, key.rect.bottom() - 18.0),
                    bottom,
                    hint,
                    FONT_SMALL,
                    color,
                );
            }
        }
    }

    fn paint_black_keys(&self, painter: &Painter, layout: &Layout, is_lit: &dyn Fn(u8) -> bool) {
        for key in self.black_keys() {
            let lit = is_lit(key.semitone);
            let fill = if lit { ACCENT_OSC } else { KEY_BLACK };
            painter.rect_filled(key.rect.to_screen(layout), layout.len(3.0), fill);
            if let Some(hint) = key_hint(key.semitone) {
                let (cx, _) = key.rect.center();
                let color = if lit { TEXT_ON_ACCENT } else { TEXT_DIM };
                let pos = (cx, key.rect.bottom() - 5.0);
                text(
                    painter,
                    layout,
                    pos,
                    Align2::CENTER_BOTTOM,
                    hint,
                    FONT_SMALL,
                    color,
                );
            }
        }
    }

    fn paint_octave(&self, painter: &Painter, layout: &Layout, octave: u8) {
        let (down, up) = (self.octave_down(), self.octave_up());
        let label = (down.x, self.pad_top() + 7.0);
        text(
            painter,
            layout,
            label,
            Align2::LEFT_CENTER,
            "OCTAVE",
            FONT_LABEL,
            TEXT_DIM,
        );
        let cx = f32::midpoint(down.right(), up.x);
        let (_, cy) = down.center();
        text(
            painter,
            layout,
            (cx, cy),
            Align2::CENTER_CENTER,
            octave,
            17.0,
            TEXT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    #[test]
    fn layout_has_three_octaves_plus_c() {
        let whites: Vec<u8> = white_keys().map(|k| k.semitone).collect();
        assert_eq!(whites.len(), usize::from(WHITE_KEYS));
        assert_eq!(whites[..8], [0, 2, 4, 5, 7, 9, 11, 12]);
        assert_eq!(whites.last(), Some(&36));
        let blacks: Vec<u8> = black_keys().map(|k| k.semitone).collect();
        assert_eq!(blacks.len(), 15);
        assert_eq!(blacks[..5], [1, 3, 6, 8, 10]);
        // Entre blancas y negras cubren todos los semitonos, sin repetir.
        let mut all: Vec<u8> = whites.into_iter().chain(blacks).collect();
        all.sort_unstable();
        assert_eq!(all, (0..=36).collect::<Vec<u8>>());
    }

    #[test]
    fn every_key_is_hit_at_its_visible_centre() {
        for key in black_keys() {
            let (x, y) = key.rect.center();
            assert_eq!(semitone_at(x, y), Some(key.semitone));
        }
        for key in white_keys() {
            // Parte inferior: nunca tapada por las negras.
            let x = key.rect.x + key.rect.w / 2.0;
            let y = key.rect.y + key.rect.h * 0.9;
            assert_eq!(semitone_at(x, y), Some(key.semitone));
        }
    }

    #[test]
    fn black_key_wins_over_white_underneath() {
        let cs = black_keys().next().unwrap();
        let x = cs.rect.x + 1.0;
        let y = cs.rect.y + 1.0;
        assert_eq!(semitone_at(x, y), Some(1));
    }

    #[test]
    fn outside_the_keys_is_none() {
        assert_eq!(semitone_at(KEYS_LEFT - 1.0, PAD_TOP + 10.0), None);
        assert_eq!(semitone_at(KEYS_LEFT + 10.0, PAD_TOP - 1.0), None);
        assert_eq!(semitone_at(KEYS_LEFT + 10.0, PAD_TOP + PAD_HEIGHT), None);
        assert_eq!(semitone_at(KEYS_LEFT + KEYS_WIDTH, PAD_TOP + 10.0), None);
    }

    #[test]
    fn press_slide_release() {
        let mut pad = PadState::default();
        assert_eq!(
            pad.update(Some(n(60))),
            [Some(NoteEvent::note_on(n(60), PAD_VELOCITY)), None]
        );
        assert_eq!(pad.update(Some(n(60))), [None, None]);
        assert_eq!(
            pad.update(Some(n(62))),
            [
                Some(NoteEvent::note_on(n(62), PAD_VELOCITY)),
                Some(NoteEvent::NoteOff { note: n(60) })
            ]
        );
        assert_eq!(
            pad.update(None),
            [None, Some(NoteEvent::NoteOff { note: n(62) })]
        );
        assert_eq!(pad.held(), None);
    }

    #[test]
    fn reset_forgets_without_events() {
        let mut pad = PadState::default();
        pad.update(Some(n(60)));
        pad.reset();
        assert_eq!(pad.update(None), [None, None]);
    }

    #[test]
    fn pad_controls_sit_left_of_the_keys() {
        const { assert!(OCTAVE_DOWN.right() + 24.0 <= OCTAVE_UP.x) };
        const { assert!(OCTAVE_UP.bottom() < HOLD_BUTTON.y) };
        const { assert!(HOLD_BUTTON.right() < KEYS_LEFT) };
        const { assert!(OCTAVE_UP.right() < KEYS_LEFT) };
        assert!(KEYBOARD.contains_rect(&KEYS));
    }

    #[test]
    fn pad_note_uses_keyboard_mapping() {
        assert_eq!(pad_note(4, 0), Some(n(60)));
        assert_eq!(pad_note(4, 36), Some(n(96)));
        assert_eq!(pad_note(9, 24), None);
    }
}

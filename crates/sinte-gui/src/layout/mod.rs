//! Geometría del panel: lienzo de diseño fijo, rejilla de módulos y transformación a la
//! ventana real (escala uniforme, sin deformar).
//!
//! Toda coordenada de la GUI sale de las constantes de este módulo (spec 007, FR-602): los
//! paneles no usan posiciones sueltas, sino zonas derivadas de su rectángulo.

pub mod drums;
pub mod sampler;
pub mod singer;
pub mod studio;

use egui::{Pos2, Rect, Vec2, vec2};

/// Ancho del lienzo de diseño (unidades lógicas); se escala a la ventana.
pub const CANVAS_W: f32 = 960.0;
/// Alto del lienzo de diseño.
pub const CANVAS_H: f32 = 668.0;
/// Margen exterior del lienzo.
pub const MARGIN: f32 = 12.0;
/// Separación entre módulos.
pub const GAP: f32 = 8.0;
/// Alto de la cabecera (marca, presets, estado).
pub const HEADER_H: f32 = 48.0;
/// Alto de la barra de título de un módulo.
pub const TITLE_H: f32 = 24.0;
/// Alto de la zona superior de un módulo (selector / gráfico).
pub const TOP_ZONE_H: f32 = 52.0;
/// Alto de una fila de perillas (perilla + etiqueta + valor).
pub const KNOB_ROW_H: f32 = 80.0;
/// Lado mínimo de la zona interactiva de un control (FR-605).
pub const MIN_HIT_SIZE: f32 = 24.0;

const ROW_H: f32 = 176.0;
const FX_H: f32 = 112.0;
const KEYS_H: f32 = 112.0;
const COL1_W: f32 = 412.0;
const COL2_W: f32 = 256.0;
const COL3_W: f32 = 252.0;
const COL1_X: f32 = MARGIN;
const COL2_X: f32 = COL1_X + COL1_W + GAP;
const COL3_X: f32 = COL2_X + COL2_W + GAP;
const ROW1_Y: f32 = HEADER_H + GAP;
const ROW2_Y: f32 = ROW1_Y + ROW_H + GAP;
const ROW3_Y: f32 = ROW2_Y + ROW_H + GAP;
const KEYS_Y: f32 = ROW3_Y + FX_H + GAP;
/// Ancho del módulo CHORUS (spec 012): solo lleva el selector de modo.
const CHORUS_W: f32 = 236.0;
const FX_W: f32 = (CANVAS_W - 2.0 * MARGIN - 2.0 * GAP - CHORUS_W) / 2.0;
const DELAY_X: f32 = MARGIN + CHORUS_W + GAP;

/// Cabecera.
pub const HEADER: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, HEADER_H);
/// Módulo OSCILLATOR (columna de fuentes).
pub const OSC: DesignRect = DesignRect::new(COL1_X, ROW1_Y, COL1_W, ROW_H);
/// Módulo FILTER (columna del filtro).
pub const FILTER: DesignRect = DesignRect::new(COL2_X, ROW1_Y, COL2_W, ROW_H);
/// Módulo OUTPUT (columna del amplificador).
pub const OUTPUT: DesignRect = DesignRect::new(COL3_X, ROW1_Y, COL3_W, ROW_H);
/// Módulo LFO.
pub const LFO: DesignRect = DesignRect::new(COL1_X, ROW2_Y, COL1_W, ROW_H);
/// Módulo FILTER ENV.
pub const FILTER_ENV: DesignRect = DesignRect::new(COL2_X, ROW2_Y, COL2_W, ROW_H);
/// Módulo AMP ENV.
pub const AMP_ENV: DesignRect = DesignRect::new(COL3_X, ROW2_Y, COL3_W, ROW_H);
/// Módulo CHORUS (spec 012), primero de la cadena de efectos.
pub const CHORUS: DesignRect = DesignRect::new(MARGIN, ROW3_Y, CHORUS_W, FX_H);
/// Módulo DELAY.
pub const DELAY: DesignRect = DesignRect::new(DELAY_X, ROW3_Y, FX_W, FX_H);
/// Módulo REVERB.
pub const REVERB: DesignRect = DesignRect::new(DELAY_X + FX_W + GAP, ROW3_Y, FX_W, FX_H);
/// Teclado en pantalla y sus controles.
pub const KEYBOARD: DesignRect = DesignRect::new(MARGIN, KEYS_Y, CANVAS_W - 2.0 * MARGIN, KEYS_H);

/// Todos los módulos con su nombre (para tests de la rejilla).
pub const MODULES: [(&str, DesignRect); 11] = [
    ("header", HEADER),
    ("osc", OSC),
    ("filter", FILTER),
    ("output", OUTPUT),
    ("lfo", LFO),
    ("filter_env", FILTER_ENV),
    ("amp_env", AMP_ENV),
    ("chorus", CHORUS),
    ("delay", DELAY),
    ("reverb", REVERB),
    ("keyboard", KEYBOARD),
];

/// Rectángulo en coordenadas de diseño.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct DesignRect {
    /// Izquierda.
    pub x: f32,
    /// Arriba.
    pub y: f32,
    /// Ancho.
    pub w: f32,
    /// Alto.
    pub h: f32,
}

impl DesignRect {
    /// Rectángulo desde su esquina superior izquierda y su tamaño.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Cuadrado (o rectángulo) centrado en `(cx, cy)`.
    pub const fn centered(cx: f32, cy: f32, w: f32, h: f32) -> Self {
        Self::new(cx - w / 2.0, cy - h / 2.0, w, h)
    }

    /// Borde derecho.
    pub const fn right(&self) -> f32 {
        self.x + self.w
    }

    /// Borde inferior.
    pub const fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Centro.
    pub const fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Rectángulo encogido `d` por cada lado.
    pub const fn inset(&self, d: f32) -> Self {
        Self::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }

    /// Columna `index` de `count` columnas iguales.
    pub fn column(&self, index: u8, count: u8) -> Self {
        let w = self.w / f32::from(count.max(1));
        Self::new(self.x + w * f32::from(index), self.y, w, self.h)
    }

    /// ¿Contiene el punto de diseño `(x, y)`?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// ¿Contiene por completo a `other`?
    pub fn contains_rect(&self, other: &Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    /// ¿Se solapa con `other`? (compartir un borde no cuenta).
    pub fn intersects(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// Convierte a pantalla.
    pub fn to_screen(self, layout: &Layout) -> Rect {
        layout.rect(self.x, self.y, self.w, self.h)
    }
}

/// Zona superior de un módulo (bajo el título): selector y/o gráfico.
pub const fn top_zone(module: DesignRect) -> DesignRect {
    DesignRect::new(
        module.x + MARGIN,
        module.y + TITLE_H + 6.0,
        module.w - 2.0 * MARGIN,
        TOP_ZONE_H,
    )
}

/// Fila de perillas de un módulo, pegada a su borde inferior.
pub const fn knob_row(module: DesignRect) -> DesignRect {
    DesignRect::new(
        module.x + GAP,
        module.bottom() - KNOB_ROW_H - 6.0,
        module.w - 2.0 * GAP,
        KNOB_ROW_H,
    )
}

/// Escala uniforme y origen del lienzo de diseño dentro de la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    origin: Pos2,
    scale: f32,
}

impl Layout {
    /// Ajusta el lienzo de diseño a `available`, centrado y sin deformar.
    pub fn fit(available: Rect) -> Self {
        Self::fit_canvas(available, CANVAS_W, CANVAS_H)
    }

    /// Como [`Layout::fit`] para un lienzo de `width` × `height` (la caja de ritmos tiene el
    /// suyo, [`drums::CANVAS_W`] × [`drums::CANVAS_H`]).
    pub fn fit_canvas(available: Rect, width: f32, height: f32) -> Self {
        let scale = (available.width() / width)
            .min(available.height() / height)
            .max(0.1);
        let size = vec2(width, height) * scale;
        let origin = available.center() - size / 2.0;
        Self { origin, scale }
    }

    /// Escala actual.
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    /// Longitud de diseño → píxeles.
    pub fn len(&self, design: f32) -> f32 {
        design * self.scale
    }

    /// Punto de diseño → pantalla.
    pub fn pos(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    /// Rectángulo de diseño → pantalla.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.pos(x, y), Vec2::new(w, h) * self.scale)
    }

    /// Punto de pantalla → diseño (inversa de [`Layout::pos`]).
    pub fn to_design(&self, screen: Pos2) -> (f32, f32) {
        let d = (screen - self.origin) / self.scale;
        (d.x, d.y)
    }

    /// Lienzo completo en pantalla.
    pub fn canvas(&self) -> Rect {
        self.rect(0.0, 0.0, CANVAS_W, CANVAS_H)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    const CANVAS: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, CANVAS_H);

    #[test]
    fn fits_preserving_aspect_and_centers() {
        // Ventana el doble de ancha y con alto de sobra: escala 2, centrado en vertical.
        let window = vec2(CANVAS_W * 2.0, CANVAS_H * 2.0 + 200.0);
        let l = Layout::fit(Rect::from_min_size(pos2(0.0, 0.0), window));
        assert!((l.scale() - 2.0).abs() < 1e-6);
        let c = l.canvas();
        assert!((c.width() - window.x).abs() < 1e-3);
        assert!((c.center().y - window.y / 2.0).abs() < 1e-3);
    }

    #[test]
    fn maps_points_and_lengths_both_ways() {
        let l = Layout::fit(Rect::from_min_size(
            pos2(10.0, 0.0),
            vec2(CANVAS_W, CANVAS_H),
        ));
        assert_eq!(l.pos(0.0, 0.0), pos2(10.0, 0.0));
        assert_eq!(l.len(5.0), 5.0);
        assert_eq!(l.to_design(l.pos(123.0, 45.0)), (123.0, 45.0));
    }

    #[test]
    fn modules_tile_the_canvas_without_overlap() {
        for (i, (name, rect)) in MODULES.iter().enumerate() {
            assert!(CANVAS.contains_rect(rect), "{name} se sale del lienzo");
            for (other_name, other) in MODULES.iter().skip(i + 1) {
                assert!(!rect.intersects(other), "{name} pisa {other_name}");
            }
        }
        // La rejilla llena el lienzo hasta el margen inferior y derecho.
        assert!((KEYBOARD.bottom() + MARGIN - CANVAS_H).abs() < 1e-3);
        assert!((OUTPUT.right() + MARGIN - CANVAS_W).abs() < 1e-3);
        assert!((REVERB.right() + MARGIN - CANVAS_W).abs() < 1e-3);
    }

    #[test]
    fn zones_fit_inside_their_module() {
        for module in [OSC, FILTER, OUTPUT, LFO, FILTER_ENV, AMP_ENV] {
            let (top, knobs) = (top_zone(module), knob_row(module));
            assert!(module.contains_rect(&top) && module.contains_rect(&knobs));
            assert!(
                top.bottom() <= knobs.y,
                "zona superior y perillas no se pisan"
            );
            assert!(top.y >= module.y + TITLE_H);
        }
        for module in [CHORUS, DELAY, REVERB] {
            let knobs = knob_row(module);
            assert!(module.contains_rect(&knobs) && knobs.y >= module.y + TITLE_H);
        }
    }

    #[test]
    fn rect_helpers() {
        let r = DesignRect::new(10.0, 20.0, 100.0, 40.0);
        assert_eq!(r.column(1, 4), DesignRect::new(35.0, 20.0, 25.0, 40.0));
        assert_eq!(r.inset(5.0), DesignRect::new(15.0, 25.0, 90.0, 30.0));
        assert_eq!(
            DesignRect::centered(50.0, 50.0, 20.0, 10.0).center(),
            (50.0, 50.0)
        );
        assert!(r.contains(10.0, 20.0) && !r.contains(110.0, 20.0));
        assert!(
            !r.intersects(&DesignRect::new(110.0, 20.0, 5.0, 5.0)),
            "borde compartido"
        );
        assert!(r.intersects(&DesignRect::new(109.0, 59.0, 5.0, 5.0)));
    }
}

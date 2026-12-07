//! Captura de la ventana para smoke tests visuales (`sinte-osc play --screenshot out.ppm`).
//! Formato PPM binario (P6): sin dependencias de codificación de imagen.

use egui::{ColorImage, Context, ViewportCommand};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Frames que se dejan pasar antes de capturar (asentamiento del layout).
const WARMUP_FRAMES: u32 = 10;

/// Codifica una imagen RGBA como PPM P6 (se descarta el canal alfa).
pub fn encode_ppm(image: &ColorImage) -> Vec<u8> {
    let [width, height] = image.size;
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    bytes.reserve(image.pixels.len() * 3);
    for pixel in &image.pixels {
        bytes.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b()]);
    }
    bytes
}

/// Plan de captura: espera unos frames, pide la captura, la guarda y cierra la ventana.
#[derive(Debug)]
pub struct ScreenshotPlan {
    path: PathBuf,
    warmup: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

impl ScreenshotPlan {
    /// Crea el plan para guardar en `path`.
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            warmup: WARMUP_FRAMES,
            requested: false,
            done: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Avanza el plan un frame.
    pub fn tick(&mut self, ctx: &Context) {
        if self.warmup > 0 {
            self.warmup -= 1;
        } else if !self.requested {
            self.requested = true;
            let (path, done) = (self.path.clone(), Arc::clone(&self.done));
            ctx.request_screenshot(move |image| {
                match std::fs::write(&path, encode_ppm(&image)) {
                    Ok(()) => tracing::info!(event = "screenshot_saved", path = %path.display()),
                    Err(e) => tracing::error!(event = "screenshot_failed", error = %e),
                }
                done.store(true, Ordering::Release);
            });
        } else if self.done.load(Ordering::Acquire) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn ppm_header_and_pixels() {
        let image = ColorImage::new(
            [2, 1],
            vec![Color32::from_rgb(1, 2, 3), Color32::from_rgb(4, 5, 6)],
        );
        assert_eq!(
            encode_ppm(&image),
            b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06".to_vec()
        );
    }
}

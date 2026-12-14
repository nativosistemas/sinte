//! Logging en la consola del navegador (Principio VI): `tracing` sin marca de tiempo (en
//! `wasm32` el reloj del sistema de `std` no existe) y pánicos visibles en la consola.

use std::io::Write;
use tracing::{Level, Metadata};
use tracing_subscriber::fmt::MakeWriter;

/// Escritor de una línea de log: la acumula y la envía a la consola al soltarse.
pub struct ConsoleWriter {
    level: Level,
    line: Vec<u8>,
}

impl Write for ConsoleWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.line.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for ConsoleWriter {
    fn drop(&mut self) {
        let text = String::from_utf8_lossy(&self.line);
        let text = wasm_bindgen::JsValue::from_str(text.trim_end());
        match self.level {
            Level::ERROR => web_sys::console::error_1(&text),
            Level::WARN => web_sys::console::warn_1(&text),
            _ => web_sys::console::log_1(&text),
        }
    }
}

/// Fábrica de [`ConsoleWriter`] para `tracing-subscriber`.
#[derive(Debug, Clone, Copy)]
pub struct Console;

impl<'a> MakeWriter<'a> for Console {
    type Writer = ConsoleWriter;

    fn make_writer(&'a self) -> Self::Writer {
        ConsoleWriter {
            level: Level::INFO,
            line: Vec::new(),
        }
    }

    fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Self::Writer {
        ConsoleWriter {
            level: *meta.level(),
            line: Vec::new(),
        }
    }
}

/// Instala el subscriber (nivel INFO) y un hook de pánico que escribe en la consola.
pub fn init() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("sinte: pánico: {info}").into());
    }));
    let _ = tracing_subscriber::fmt()
        .with_writer(Console)
        .without_time()
        .with_ansi(false)
        .with_max_level(Level::INFO)
        .try_init();
}

//! Binario `sinte-voz-web`: Sinte Voz en el navegador (spec 024).
//!
//! En `wasm32` lo arranca el módulo JS que genera `wasm-bindgen` (ver `web/voz.html`).
//! En nativo no hace nada útil: explica cómo construir la versión web.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {
    sinte_web::web::voz::main();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    eprintln!("{}", sinte_web::native_hint("sinte-voz-web"));
    std::process::ExitCode::from(2)
}

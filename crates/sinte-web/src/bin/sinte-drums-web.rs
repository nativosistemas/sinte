//! Binario `sinte-drums-web`: Sinte Drums en el navegador (spec 016).
//!
//! En `wasm32` lo arranca el módulo JS que genera `wasm-bindgen` (ver `web/drums.html`).
//! En nativo no hace nada útil: explica cómo construir la versión web.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {
    sinte_web::web::drums::main();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    eprintln!("{}", sinte_web::native_hint("sinte-drums-web"));
    std::process::ExitCode::from(2)
}

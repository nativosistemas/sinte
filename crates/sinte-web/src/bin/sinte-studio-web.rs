//! Binario `sinte-studio-web`: Sinte Studio en el navegador (spec 018).
//!
//! En `wasm32` lo arranca el módulo JS que genera `wasm-bindgen` (ver `web/studio.html`).
//! En nativo no hace nada útil: explica cómo construir la versión web.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {
    sinte_web::web::studio::main();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    eprintln!("{}", sinte_web::native_hint("sinte-studio-web"));
    std::process::ExitCode::from(2)
}

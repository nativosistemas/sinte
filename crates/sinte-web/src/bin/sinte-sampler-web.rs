//! Binario `sinte-sampler-web`: Sinte Sampler en el navegador (spec 017).
//!
//! En `wasm32` lo arranca el módulo JS que genera `wasm-bindgen` (ver `web/sampler.html`).
//! En nativo no hace nada útil: explica cómo construir la versión web.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {
    sinte_web::web::sampler::main();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    eprintln!("{}", sinte_web::native_hint("sinte-sampler-web"));
    std::process::ExitCode::from(2)
}

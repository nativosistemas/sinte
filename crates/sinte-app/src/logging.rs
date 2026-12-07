//! Logging estructurado (Principio VI): `tracing` a stderr, formato pretty o JSON,
//! nivel por `RUST_LOG` o `--log-level`, y panic hook que registra `app_panic`.

use crate::cli::{LogFormat, LogLevel};
use anyhow::anyhow;
use tracing_subscriber::EnvFilter;

/// Inicializa el suscriptor global.
///
/// # Errors
/// Si ya había un suscriptor global instalado.
pub fn init(format: LogFormat, level: LogLevel) -> anyhow::Result<()> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level.as_directive()));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(true);
    let result = match format {
        LogFormat::Pretty => builder.try_init(),
        LogFormat::Json => builder.json().with_current_span(false).try_init(),
    };
    result.map_err(|e| anyhow!("no se pudo inicializar el logging: {e}"))
}

/// Registra los panics como evento `app_panic` antes del comportamiento por defecto.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(ToString::to_string)
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic sin mensaje".to_owned());
        let location = info.location().map(ToString::to_string).unwrap_or_default();
        tracing::error!(event = "app_panic", message = %message, location = %location);
        default_hook(info);
    }));
}

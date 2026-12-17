//! Incrusta en cada `.exe` de Windows su icono y sus datos de versión (nombre del producto,
//! descripción, versión), para que el Explorador, la barra de tareas y el Administrador de
//! tareas distingan Sinte Osc, Sinte Drums, Sinte Studio y Sinte Voz. En otros sistemas no hace nada.

use std::env;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// (binario, nombre del producto, descripción) de cada programa del paquete.
const PROGRAMS: [(&str, &str, &str); 4] = [
    (
        "sinte-osc",
        "Sinte Osc",
        "Sinte Osc - sintetizador de un oscilador",
    ),
    ("sinte-drums", "Sinte Drums", "Sinte Drums - caja de ritmos"),
    (
        "sinte-studio",
        "Sinte Studio",
        "Sinte Studio - estudio para tocar y grabar",
    ),
    (
        "sinte-voz",
        "Sinte Voz",
        "Sinte Voz - voz cantada en español",
    ),
];

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let assets = manifest_dir.join("../../assets");
    for (bin, _, _) in PROGRAMS {
        println!(
            "cargo:rerun-if-changed={}",
            assets.join(format!("{bin}.ico")).display()
        );
    }
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let version = env::var("CARGO_PKG_VERSION")?;
    for (bin, product, description) in PROGRAMS {
        let icon = assets.join(format!("{bin}.ico"));
        let rc = out_dir.join(format!("{bin}.rc"));
        fs::write(
            &rc,
            resource_script(&icon, bin, product, description, &version),
        )?;
        embed_resource::compile_for(&rc, [bin], embed_resource::NONE)
            .manifest_required()
            .map_err(|error| format!("recursos de Windows de {bin} (rc.exe / windres): {error}"))?;
    }
    Ok(())
}

/// Script de recursos: icono principal (id 1, el que muestra el Explorador) y VERSIONINFO.
fn resource_script(
    icon: &Path,
    bin: &str,
    product: &str,
    description: &str,
    version: &str,
) -> String {
    let mut numbers: Vec<u16> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    numbers.resize(4, 0);
    let comma = numbers
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    // Las barras invertidas se escapan dentro de las cadenas del .rc.
    let icon = icon.display().to_string().replace('\\', "\\\\");
    let mut rc = String::new();
    let _ = writeln!(rc, "1 ICON \"{icon}\"");
    let _ = writeln!(rc, "1 VERSIONINFO");
    let _ = writeln!(rc, "FILEVERSION {comma}");
    let _ = writeln!(rc, "PRODUCTVERSION {comma}");
    let _ = writeln!(rc, "FILEOS 0x40004");
    let _ = writeln!(rc, "FILETYPE 0x1");
    let _ = writeln!(rc, "BEGIN");
    let _ = writeln!(rc, "  BLOCK \"StringFileInfo\"");
    let _ = writeln!(rc, "  BEGIN");
    let _ = writeln!(rc, "    BLOCK \"0c0a04b0\"");
    let _ = writeln!(rc, "    BEGIN");
    for (key, value) in [
        ("CompanyName", "Sinte"),
        ("FileDescription", description),
        ("FileVersion", version),
        ("InternalName", bin),
        ("OriginalFilename", &format!("{bin}.exe")),
        ("ProductName", product),
        ("ProductVersion", version),
        ("LegalCopyright", "MIT OR Apache-2.0"),
    ] {
        let _ = writeln!(rc, "      VALUE \"{key}\", \"{value}\"");
    }
    let _ = writeln!(rc, "    END");
    let _ = writeln!(rc, "  END");
    let _ = writeln!(rc, "  BLOCK \"VarFileInfo\"");
    let _ = writeln!(rc, "  BEGIN");
    let _ = writeln!(rc, "    VALUE \"Translation\", 0x0c0a, 1200");
    let _ = writeln!(rc, "  END");
    let _ = writeln!(rc, "END");
    rc
}

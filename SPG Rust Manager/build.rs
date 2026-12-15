//! Script de compilación:
//! 1. Incrusta en el `.exe` la carpeta `data` del instalador (Forge, jar de sincronización y logo),
//!    generando `$OUT_DIR/embedded.rs` con `include_bytes!` para cada archivo.
//! 2. En Windows, incrusta `app_icon.ico` y los metadatos del ejecutable.
//!
//! La carpeta `data` del proyecto contiene:
//!   - `forge/` (libraries y versions) → se fusiona en `.minecraft`
//!   - `SPGModpackSync0.9.jar`         → `.minecraft/SPGModpackSync0.9.jar`
//!   - `logo.png`                      → logo de la ventana
//! Se puede usar otra carpeta definiendo `SPG_DATA_DIR`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const DATA_POR_DEFECTO: &str = "data";
const JAR_REL: &str = "SPGModpackSync0.9.jar";
const LOGO_REL: &str = "logo.png";
const FORGE_REL: &str = "forge";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app_icon.ico");
    println!("cargo:rerun-if-env-changed=SPG_DATA_DIR");

    generar_embebidos();
    recursos_windows();
}

fn generar_embebidos() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let data = match std::env::var_os("SPG_DATA_DIR") {
        Some(d) => PathBuf::from(d),
        None => manifest.join(DATA_POR_DEFECTO),
    };
    let data = data.canonicalize().unwrap_or_else(|e| {
        panic!(
            "No se encuentra la carpeta data ({}): {e}. Define SPG_DATA_DIR con su ruta.",
            data.display()
        )
    });

    let jar = data.join(JAR_REL);
    let logo = data.join(LOGO_REL);
    let forge = data.join(FORGE_REL);
    for (ruta, que) in [(&jar, "el jar de sincronización"), (&logo, "el logo"), (&forge, "la carpeta forge")] {
        assert!(ruta.exists(), "Falta {que} en {}", ruta.display());
    }
    println!("cargo:rerun-if-changed={}", jar.display());
    println!("cargo:rerun-if-changed={}", logo.display());
    // Para un directorio, Cargo revisa recursivamente las fechas de todo su contenido.
    println!("cargo:rerun-if-changed={}", forge.display());

    let mut archivos = Vec::new();
    listar(&forge, &forge, &mut archivos);
    archivos.sort();

    let mut out = String::new();
    writeln!(out, "// Generado por build.rs. No editar.").unwrap();
    writeln!(out, "pub static SYNC_JAR: &[u8] = include_bytes!({:?});", ruta_str(&jar)).unwrap();
    writeln!(out, "pub static LOGO_PNG: &[u8] = include_bytes!({:?});", ruta_str(&logo)).unwrap();
    writeln!(out, "/// Archivos de Forge: (ruta relativa a `.minecraft` con '/', contenido).").unwrap();
    writeln!(out, "pub static FORGE: &[(&str, &[u8])] = &[").unwrap();
    for (rel, abs) in &archivos {
        writeln!(out, "    ({rel:?}, include_bytes!({:?})),", ruta_str(abs)).unwrap();
    }
    writeln!(out, "];").unwrap();

    let destino = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded.rs");
    fs::write(destino, out).unwrap();
}

fn listar(base: &Path, dir: &Path, salida: &mut Vec<(String, PathBuf)>) {
    for entrada in fs::read_dir(dir).unwrap_or_else(|e| panic!("No se pudo leer {}: {e}", dir.display())) {
        let ruta = entrada.unwrap().path();
        if ruta.is_dir() {
            listar(base, &ruta, salida);
        } else {
            let rel = ruta
                .strip_prefix(base)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            salida.push((rel, ruta));
        }
    }
}

fn ruta_str(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    // canonicalize en Windows devuelve rutas \\?\C:\...; include_bytes! las acepta, pero se limpian por claridad.
    s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s)
}

fn recursos_windows() {
    // #[cfg(windows)] en build.rs evalúa el host, no el destino; se comprueba el destino.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("app_icon.ico");
        res.set("ProductName", "SPG Modpack Manager");
        res.set("FileDescription", "SPG Modpack Manager");
        res.set("ProductVersion", "2.4.0.0");
        res.set("FileVersion", "2.4.0.0");
        let ver: u64 = (2u64 << 48) | (4u64 << 32);
        res.set_version_info(winres::VersionInfo::FILEVERSION, ver);
        res.set_version_info(winres::VersionInfo::PRODUCTVERSION, ver);
        if let Err(e) = res.compile() {
            panic!("No se pudo incrustar el icono/metadatos de Windows: {e}");
        }
    }
}

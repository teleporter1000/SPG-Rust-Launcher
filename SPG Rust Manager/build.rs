//! Script de compilación:
//! 1. Incrusta en el `.exe` la carpeta `data` del instalador (Forge y jar de sincronización),
//!    generando `$OUT_DIR/embedded.rs` con `include_bytes!` para cada archivo.
//! 2. En Windows, incrusta `app_icon.ico` y los metadatos del ejecutable.
//!
//! La carpeta `data` del proyecto contiene:
//!   - `forge/` (libraries y versions) → se fusiona en `.minecraft`
//!   - `SPG Modpack-SYNC/Minecraft Launcher/SPG-Modpack-SYNC-v0.9.jar`
//!                                    → `.minecraft/SPG-Modpack-SYNC-v0.9.jar`
//! Se puede usar otra carpeta definiendo `SPG_DATA_DIR`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const DATA_POR_DEFECTO: &str = "data";
/// Jar de sincronización para Minecraft Launcher, relativo a `data`.
const JAR_REL: [&str; 3] = ["SPG Modpack-SYNC", "Minecraft Launcher", "SPG-Modpack-SYNC-v0.9.jar"];
/// Jar de sincronización para PolyMC (descarga en la instancia SPG_5.2), relativo a `data`.
const JAR_POLYMC_REL: [&str; 3] = ["SPG Modpack-SYNC", "PolyMC", "SPG-Modpack-SYNC-v0.9.jar"];
/// Jar de sincronización para Prism Launcher (descarga en su instancia SPG_5.2), relativo a data.
const JAR_PRISM_REL: [&str; 3] = ["SPG Modpack-SYNC", "Prism Launcher", "SPG-Modpack-SYNC-v0.9.jar"];
/// Carpeta que se copia tal cual a `%APPDATA%\PolyMC` (instancia SPG_5.2 e icono).
const POLYMC_REL: &str = "PolyMC";
const FORGE_REL: &str = "forge";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app_icon.ico");
    println!("cargo:rerun-if-env-changed=SPG_DATA_DIR");

    generar_embebidos();
    generar_icono_ventana();
    generar_banner();
    recursos_windows();
}

/// Incrusta `data/assets/banner.png` si existe (fondo del panel izquierdo).
/// Si no está, la interfaz muestra un aviso en su lugar y el programa compila igual.
fn generar_banner() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets = manifest.join("data").join("assets");
    // Vigilar la carpeta: así, al añadir banner.png, se vuelve a compilar con él.
    println!("cargo:rerun-if-changed={}", assets.display());
    let banner = assets.join("banner.png");
    println!("cargo:rerun-if-changed={}", banner.display());

    let codigo = if banner.is_file() {
        format!(
            "pub static BANNER: Option<&[u8]> = Some(include_bytes!({:?}));\n",
            ruta_str(&banner)
        )
    } else {
        "pub static BANNER: Option<&[u8]> = None;\n".to_string()
    };
    let destino = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("banner.rs");
    fs::write(destino, codigo).unwrap();
}

/// Convierte `data/assets/rust.svg` en un PNG de 256x256 para el icono de la ventana.
fn generar_icono_ventana() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let svg = manifest.join("data").join("assets").join("rust.svg");
    println!("cargo:rerun-if-changed={}", svg.display());

    let datos = fs::read(&svg).unwrap_or_else(|e| panic!("No se pudo leer {}: {e}", svg.display()));
    let arbol = resvg::usvg::Tree::from_data(&datos, &resvg::usvg::Options::default())
        .unwrap_or_else(|e| panic!("rust.svg no es un SVG válido: {e}"));

    const TAM: u32 = 256;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(TAM, TAM).unwrap();
    let tam = arbol.size();
    let escala = TAM as f32 / tam.width().max(tam.height());
    resvg::render(
        &arbol,
        resvg::tiny_skia::Transform::from_scale(escala, escala),
        &mut pixmap.as_mut(),
    );
    let destino = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icono_ventana.png");
    pixmap
        .save_png(&destino)
        .unwrap_or_else(|e| panic!("No se pudo guardar el icono de ventana: {e}"));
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

    let jar = JAR_REL.iter().fold(data.clone(), |ruta, parte| ruta.join(parte));
    let jar_polymc = JAR_POLYMC_REL.iter().fold(data.clone(), |ruta, parte| ruta.join(parte));
    let jar_prism = JAR_PRISM_REL.iter().fold(data.clone(), |ruta, parte| ruta.join(parte));
    let forge = data.join(FORGE_REL);
    let polymc = data.join(POLYMC_REL);
    for (ruta, que) in [
        (&jar, "el jar de sincronización de Minecraft Launcher"),
        (&jar_polymc, "el jar de sincronización de PolyMC"),
        (&jar_prism, "el jar de sincronización de Prism Launcher"),
        (&forge, "la carpeta forge"),
        (&polymc, "la carpeta PolyMC"),
    ] {
        assert!(ruta.exists(), "Falta {que} en {}", ruta.display());
    }
    println!("cargo:rerun-if-changed={}", jar.display());
    println!("cargo:rerun-if-changed={}", jar_polymc.display());
    println!("cargo:rerun-if-changed={}", jar_prism.display());
    // Para un directorio, Cargo revisa recursivamente las fechas de todo su contenido.
    println!("cargo:rerun-if-changed={}", forge.display());
    println!("cargo:rerun-if-changed={}", polymc.display());

    let mut out = String::new();
    writeln!(out, "// Generado por build.rs. No editar.").unwrap();
    writeln!(out, "pub static SYNC_JAR: &[u8] = include_bytes!({:?});", ruta_str(&jar)).unwrap();
    writeln!(out, "pub static SYNC_JAR_POLYMC: &[u8] = include_bytes!({:?});", ruta_str(&jar_polymc)).unwrap();
    writeln!(out, "pub static SYNC_JAR_PRISM: &[u8] = include_bytes!({:?});", ruta_str(&jar_prism)).unwrap();
    escribir_lista(
        &mut out,
        "FORGE",
        "Archivos de Forge: (ruta relativa a `.minecraft` con '/', contenido).",
        &forge,
    );
    escribir_lista(
        &mut out,
        "POLYMC",
        "Archivos de PolyMC: (ruta relativa a `%APPDATA%\\PolyMC` con '/', contenido).",
        &polymc,
    );

    let destino = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded.rs");
    fs::write(destino, out).unwrap();
}

/// Escribe `pub static NOMBRE: &[(&str, &[u8])]` con todos los archivos de `carpeta`.
fn escribir_lista(out: &mut String, nombre: &str, doc: &str, carpeta: &Path) {
    let mut archivos = Vec::new();
    listar(carpeta, carpeta, &mut archivos);
    archivos.sort();
    writeln!(out, "/// {doc}").unwrap();
    writeln!(out, "pub static {nombre}: &[(&str, &[u8])] = &[").unwrap();
    for (rel, abs) in &archivos {
        writeln!(out, "    ({rel:?}, include_bytes!({:?})),", ruta_str(abs)).unwrap();
    }
    writeln!(out, "];").unwrap();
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
        res.set("ProductName", "SPG Modpack-SYNC Installer");
        res.set("FileDescription", "SPG Modpack-SYNC Installer");
        res.set("ProductVersion", "2.5r");
        res.set("FileVersion", "2.5.0.0");
        let ver: u64 = (2u64 << 48) | (5u64 << 32);
        res.set_version_info(winres::VersionInfo::FILEVERSION, ver);
        res.set_version_info(winres::VersionInfo::PRODUCTVERSION, ver);
        if let Err(e) = res.compile() {
            panic!("No se pudo incrustar el icono/metadatos de Windows: {e}");
        }
    }
}

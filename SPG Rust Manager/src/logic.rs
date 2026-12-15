//! Lógica de negocio del SPG Modpack Manager (solo "Minecraft Launcher").
//!
//! Todos los datos del instalador (Forge y `SPGModpackSync0.9.jar`) van incrustados
//! en el ejecutable; no hace falta ninguna carpeta externa. Destino: `%APPDATA%\.minecraft`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::SPG_VERSION;

/// Datos incrustados por `build.rs`: `SYNC_JAR` y `FORGE`.
pub mod embebido {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

/// Agente de sincronización que marca el modpack como instalado.
pub const SYNC_JAR: &str = "SPGModpackSync0.9.jar";

/// Versión de Forge del perfil del launcher.
pub const PROFILE_LAST_VERSION_ID: &str = "1.20.1-forge-47.4.23";
/// Argumentos de Java del perfil (carga el agente de sincronización al arrancar).
pub const PROFILE_JAVA_ARGS: &str = "-Xmx10G -XX:+UseZGC -javaagent:SPGModpackSync0.9.jar";
/// Icono (PNG en base64) del perfil, tomado del script Python v2.4.
const PROFILE_ICON: &str = include_str!("../data/assets/profile_icon.b64");

/// Acción seleccionada en la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Instalar,
    Desinstalar,
}

/// Clave (y nombre) del perfil en `launcher_profiles.json`: "SPG 5.2".
pub fn clave_perfil() -> String {
    format!("SPG {SPG_VERSION}")
}

/// `%APPDATA%\.minecraft`.
pub fn dir_minecraft() -> Result<PathBuf, String> {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .ok_or_else(|| "No se pudo localizar la carpeta %APPDATA%.".to_string())?;
    Ok(appdata.join(".minecraft"))
}

/// Si `SPGModpackSync0.9.jar` ya está en `.minecraft`, se propone `Desinstalar`; si no, `Instalar`.
pub fn detectar_estado_inicial() -> Modo {
    match dir_minecraft() {
        Ok(mc) if mc.join(SYNC_JAR).is_file() => Modo::Desinstalar,
        _ => Modo::Instalar,
    }
}

/// Crea o actualiza `launcher_profiles.json` en `mc`, preservando el resto de perfiles y ajustes.
pub fn manejar_launcher_profiles(mc: &Path, modo: Modo) -> Result<(), String> {
    fs::create_dir_all(mc)
        .map_err(|e| format!("No se pudo crear la carpeta {}: {e}", mc.display()))?;

    let ruta = mc.join("launcher_profiles.json");
    let mut data: Value = if ruta.is_file() {
        let texto = fs::read_to_string(&ruta)
            .map_err(|e| format!("No se pudo leer launcher_profiles.json: {e}"))?;
        // Algunos editores guardan con BOM UTF-8.
        let texto = texto.trim_start_matches('\u{feff}');
        serde_json::from_str(texto)
            .map_err(|e| format!("launcher_profiles.json no es un JSON válido: {e}"))?
    } else {
        json!({ "profiles": {}, "settings": {}, "version": 4 })
    };

    let raiz = data
        .as_object_mut()
        .ok_or_else(|| "launcher_profiles.json no contiene un objeto JSON en la raíz.".to_string())?;

    // Asegura que "profiles" exista y sea un objeto.
    if !raiz.get("profiles").map_or(false, Value::is_object) {
        raiz.insert("profiles".into(), Value::Object(Map::new()));
    }
    let perfiles = raiz
        .get_mut("profiles")
        .and_then(Value::as_object_mut)
        .expect("\"profiles\" se acaba de asegurar como objeto");

    let clave = clave_perfil();
    match modo {
        Modo::Instalar => {
            perfiles.insert(
                clave.clone(),
                json!({
                    "icon": PROFILE_ICON.trim(),
                    "javaArgs": PROFILE_JAVA_ARGS,
                    "lastVersionId": PROFILE_LAST_VERSION_ID,
                    "name": clave,
                    "type": "custom",
                }),
            );
        }
        Modo::Desinstalar => {
            perfiles.remove(&clave);
        }
    }

    let salida = serde_json::to_string_pretty(&data)
        .map_err(|e| format!("No se pudo serializar launcher_profiles.json: {e}"))?;
    fs::write(&ruta, salida)
        .map_err(|e| format!("No se pudo guardar launcher_profiles.json: {e}"))
}

/// Quita el atributo de solo lectura de un archivo existente (si lo tiene).
fn quitar_solo_lectura(ruta: &Path) {
    if let Ok(meta) = fs::metadata(ruta) {
        let mut permisos = meta.permissions();
        if permisos.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            permisos.set_readonly(false);
            let _ = fs::set_permissions(ruta, permisos);
        }
    }
}

/// Escribe `contenido` en `destino`, creando carpetas y sobrescribiendo si existe.
fn escribir_archivo(destino: &Path, contenido: &[u8]) -> io::Result<()> {
    if let Some(padre) = destino.parent() {
        fs::create_dir_all(padre)?;
    }
    quitar_solo_lectura(destino);
    fs::write(destino, contenido)
}

/// Convierte una ruta relativa con '/' (como la guarda `build.rs`) en una ruta bajo `base`.
fn ruta_bajo(base: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .filter(|p| !p.is_empty())
        .fold(base.to_path_buf(), |acc, p| acc.join(p))
}

/// Instala el modpack en `%APPDATA%\.minecraft` con los datos incrustados.
pub fn instalar_modpack() -> Result<(), String> {
    instalar_en(&dir_minecraft()?, embebido::FORGE, embebido::SYNC_JAR)
}

fn instalar_en(mc: &Path, forge: &[(&str, &[u8])], jar: &[u8]) -> Result<(), String> {
    fs::create_dir_all(mc)
        .map_err(|e| format!("No se pudo crear la carpeta {}: {e}", mc.display()))?;

    // Perfil del launcher.
    manejar_launcher_profiles(mc, Modo::Instalar)?;

    // Agente de sincronización en la raíz de .minecraft.
    escribir_archivo(&mc.join(SYNC_JAR), jar).map_err(|e| {
        format!("No se pudo copiar {SYNC_JAR}: {e}\n\nCierra Minecraft/Java si están abiertos e inténtalo de nuevo.")
    })?;

    // Forge (libraries y versions): se fusiona sin borrar otras versiones ya instaladas.
    for (rel, contenido) in forge {
        let destino = ruta_bajo(mc, rel);
        escribir_archivo(&destino, contenido)
            .map_err(|e| format!("No se pudo copiar {}: {e}", destino.display()))?;
    }
    Ok(())
}

/// Elimina un archivo; ignora que no exista y quita el atributo de solo lectura si hace falta.
fn eliminar_archivo(ruta: &Path) -> io::Result<()> {
    match fs::remove_file(ruta) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && ruta.exists() => {
            quitar_solo_lectura(ruta);
            fs::remove_file(ruta)
        }
        Err(e) => Err(e),
    }
}

/// Indica si un archivo de Forge incrustado se borra al desinstalar: todas las librerías
/// y la versión de Forge del perfil. La versión vanilla y los manifiestos del launcher se dejan.
fn es_de_forge(rel: &str) -> bool {
    rel.starts_with("libraries/")
        || rel
            .strip_prefix("versions/")
            .and_then(|r| r.strip_prefix(PROFILE_LAST_VERSION_ID))
            .is_some_and(|r| r.starts_with('/'))
}

/// Borra las carpetas vacías desde `dir` hacia arriba, sin llegar a `tope`.
fn podar_hacia_arriba(mut dir: &Path, tope: &Path) {
    while dir.starts_with(tope) && dir != tope {
        // remove_dir solo funciona si la carpeta está vacía.
        if fs::remove_dir(dir).is_err() {
            break;
        }
        match dir.parent() {
            Some(padre) => dir = padre,
            None => break,
        }
    }
}

/// Desinstala el modpack: quita `SPGModpackSync0.9.jar`, el perfil del launcher
/// y las librerías y la versión de Forge que se copiaron al instalar.
pub fn desinstalar_modpack() -> Result<(), String> {
    desinstalar_en(&dir_minecraft()?, embebido::FORGE)
}

fn desinstalar_en(mc: &Path, forge: &[(&str, &[u8])]) -> Result<(), String> {
    let mut errores: Vec<String> = Vec::new();

    let jar = mc.join(SYNC_JAR);
    if let Err(e) = eliminar_archivo(&jar) {
        errores.push(format!("{}: {e}", jar.display()));
    }

    for (rel, _) in forge.iter().filter(|(rel, _)| es_de_forge(rel)) {
        let ruta = ruta_bajo(mc, rel);
        match eliminar_archivo(&ruta) {
            Ok(()) => {
                // Tope: .minecraft/libraries o .minecraft/versions (nunca se borran).
                let raiz = rel.split('/').next().unwrap_or_default();
                if let Some(padre) = ruta.parent() {
                    podar_hacia_arriba(padre, &mc.join(raiz));
                }
            }
            Err(e) => errores.push(format!("{}: {e}", ruta.display())),
        }
    }

    manejar_launcher_profiles(mc, Modo::Desinstalar)?;

    if errores.is_empty() {
        Ok(())
    } else {
        let mut detalle = errores.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
        if errores.len() > 8 {
            detalle.push_str(&format!("\n... y {} más", errores.len() - 8));
        }
        Err(format!(
            "No se pudieron eliminar algunos archivos.\n\nCierra Minecraft/Java si están abiertos e inténtalo de nuevo.\n\n{detalle}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("spg_test_{}_{nombre}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn leer_perfiles(mc: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(mc.join("launcher_profiles.json")).unwrap())
            .unwrap()
    }

    #[test]
    fn datos_incrustados_presentes() {
        assert!(!embebido::SYNC_JAR.is_empty());
        assert!(embebido::FORGE
            .iter()
            .any(|(rel, _)| *rel == "versions/1.20.1-forge-47.4.23/1.20.1-forge-47.4.23.json"));
        assert!(embebido::FORGE.iter().any(|(rel, _)| rel.starts_with("libraries/")));
    }

    #[test]
    fn perfil_se_instala_y_desinstala_preservando_otros() {
        let mc = tmp("perfil").join(".minecraft");
        fs::create_dir_all(&mc).unwrap();
        fs::write(
            mc.join("launcher_profiles.json"),
            r#"{"profiles":{"otro":{"name":"Otro","type":"custom"}},"settings":{"x":1},"version":4}"#,
        )
        .unwrap();

        manejar_launcher_profiles(&mc, Modo::Instalar).unwrap();
        let v = leer_perfiles(&mc);
        let p = &v["profiles"]["SPG 5.2"];
        assert_eq!(p["lastVersionId"], PROFILE_LAST_VERSION_ID);
        assert_eq!(p["javaArgs"], PROFILE_JAVA_ARGS);
        assert_eq!(p["name"], "SPG 5.2");
        assert_eq!(p["type"], "custom");
        assert!(p["icon"].as_str().unwrap().starts_with("data:image/png;base64,"));
        assert_eq!(v["profiles"]["otro"]["name"], "Otro");
        assert_eq!(v["settings"]["x"], 1);

        manejar_launcher_profiles(&mc, Modo::Desinstalar).unwrap();
        let v = leer_perfiles(&mc);
        assert!(v["profiles"].get("SPG 5.2").is_none());
        assert_eq!(v["profiles"]["otro"]["name"], "Otro");
    }

    #[test]
    fn instala_y_desinstala_sin_tocar_lo_ajeno() {
        let base = tmp("instalar");
        let mc = base.join(".minecraft");
        fs::create_dir_all(mc.join("versions/otra")).unwrap();
        fs::write(mc.join("versions/otra/otra.json"), "{}").unwrap();

        // Librería ajena en una carpeta compartida con Forge.
        fs::create_dir_all(mc.join("libraries/net/ajena")).unwrap();
        fs::write(mc.join("libraries/net/ajena/a.jar"), "ajena").unwrap();

        let forge: &[(&str, &[u8])] = &[
            ("libraries/net/forge/f.jar", b"forge"),
            ("libraries/org/solo/forge/x.jar", b"x"),
            ("versions/1.20.1-forge-47.4.23/1.20.1-forge-47.4.23.json", b"{}"),
            ("versions/1.20.1/1.20.1.jar", b"vanilla"),
            ("versions/version_manifest_v2.json", b"{}"),
        ];
        instalar_en(&mc, forge, b"jar").unwrap();
        assert_eq!(fs::read(mc.join(SYNC_JAR)).unwrap(), b"jar");
        assert!(mc.join("libraries/net/forge/f.jar").is_file());
        assert!(mc.join("versions/1.20.1-forge-47.4.23/1.20.1-forge-47.4.23.json").is_file());
        assert!(mc.join("versions/otra/otra.json").is_file());
        assert!(leer_perfiles(&mc)["profiles"].get("SPG 5.2").is_some());

        // Reinstalar sobrescribe sin error.
        instalar_en(&mc, forge, b"jar2").unwrap();
        assert_eq!(fs::read(mc.join(SYNC_JAR)).unwrap(), b"jar2");

        desinstalar_en(&mc, forge).unwrap();
        assert!(!mc.join(SYNC_JAR).exists());
        assert!(leer_perfiles(&mc)["profiles"].get("SPG 5.2").is_none());
        // Forge borrado y sus carpetas vacías podadas.
        assert!(!mc.join("libraries/net/forge").exists());
        assert!(!mc.join("libraries/org").exists());
        assert!(!mc.join("versions/1.20.1-forge-47.4.23").exists());
        // Lo ajeno, lo vanilla y los manifiestos se mantienen.
        assert!(mc.join("libraries/net/ajena/a.jar").is_file());
        assert!(mc.join("libraries").is_dir());
        assert!(mc.join("versions/1.20.1/1.20.1.jar").is_file());
        assert!(mc.join("versions/version_manifest_v2.json").is_file());
        assert!(mc.join("versions/otra/otra.json").is_file());

        let _ = fs::remove_dir_all(&base);
    }
}

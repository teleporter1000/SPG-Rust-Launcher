# Añadir el sync al instalador (SPG Rust Manager)

El instalador solo configura el **Minecraft Launcher**, así que usa `SPGModpackSync-Minecraft-1.0.jar`.

1. Copia `dist/SPGModpackSync-Minecraft-1.0.jar` a `SPG Rust Manager/data/` y borra `SPGModpackSync0.9.jar`.

2. Cambia el nombre del jar en estos tres sitios:
   - `build.rs`:
     ```rust
     const JAR_REL: &str = "SPGModpackSync-Minecraft-1.0.jar";
     ```
   - `src/logic.rs`:
     ```rust
     pub const SYNC_JAR: &str = "SPGModpackSync-Minecraft-1.0.jar";
     pub const PROFILE_JAVA_ARGS: &str = "-Xmx10G -XX:+UseZGC -javaagent:SPGModpackSync-Minecraft-1.0.jar";
     ```

3. (Para macOS y Linux) En `src/logic.rs`, cambia `dir_minecraft()` por:
   ```rust
   pub fn dir_minecraft() -> Result<PathBuf, String> {
       let falta = || "No se pudo localizar la carpeta de Minecraft.".to_string();
       if cfg!(windows) {
           Ok(PathBuf::from(std::env::var_os("APPDATA").ok_or_else(falta)?).join(".minecraft"))
       } else if cfg!(target_os = "macos") {
           Ok(dirs::home_dir().ok_or_else(falta)?.join("Library/Application Support/minecraft"))
       } else {
           Ok(dirs::home_dir().ok_or_else(falta)?.join(".minecraft"))
       }
   }
   ```

4. Compila: `cargo build --release`.

Los jars de PolyMC y Prism no pasan por el instalador. Se instalan a mano, como explica `README.md`.

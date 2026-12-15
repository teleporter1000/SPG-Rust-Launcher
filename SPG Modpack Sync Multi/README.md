# SPG Modpack Sync 1.0 (uno por launcher)

Tres jars, uno por launcher. Hacen lo mismo que `SPGModpackSync0.9.jar`. Solo cambia cómo encuentran la carpeta del juego.

| Jar | Launcher | Cómo encuentra la carpeta del juego |
|---|---|---|
| `dist/SPGModpackSync-Minecraft-1.0.jar` | Minecraft Launcher | `--gameDir` del perfil → carpeta del .jar → ruta por defecto del sistema |
| `dist/SPGModpackSync-PolyMC-1.0.jar` | PolyMC | `INST_MC_DIR` → instancia donde está el .jar → directorio de trabajo → instancia llamada "SPG 5.2" |
| `dist/SPGModpackSync-Prism-1.0.jar` | Prism Launcher | igual que PolyMC, con las carpetas de Prism |

Rutas por defecto: Windows `%APPDATA%`, macOS `~/Library/Application Support`, Linux `~/.local/share` (también Flatpak).

## Instalación

### Minecraft Launcher
1. Copia `SPGModpackSync-Minecraft-1.0.jar` en `%APPDATA%\.minecraft`.
2. En **Instalaciones**, edita el perfil de Forge 1.20.1 → **Más opciones** → **Argumentos de JVM**. Añade:
   `-javaagent:SPGModpackSync-Minecraft-1.0.jar`

### PolyMC
1. Copia `SPGModpackSync-PolyMC-1.0.jar` en la carpeta de la instancia, junto a `instance.cfg` (clic derecho en la instancia → **Carpeta**).
2. **Editar instancia** → **Ajustes** → **Java** → marca **Argumentos de Java**. Añade:
   `-javaagent:../SPGModpackSync-PolyMC-1.0.jar`

### Prism Launcher
1. Copia `SPGModpackSync-Prism-1.0.jar` en la carpeta de la instancia, junto a `instance.cfg`.
2. **Editar** → **Ajustes** → **Java** → marca **Argumentos de Java**. Añade:
   `-javaagent:../SPGModpackSync-Prism-1.0.jar`

En PolyMC y Prism el juego arranca dentro de la carpeta `.minecraft` (o `minecraft`) de la instancia. Por eso la ruta empieza por `../`.

## Qué hace al abrir el juego
1. Compara `SPGModpackVersion.txt` local con el del repo `teleporter1000/SPG-Modpack-Sync` (carpeta `SPG 5.2`).
2. Si la versión es distinta, sincroniza `mods/`, `resourcepacks/`, `shaderpacks/` y `options.txt`:
   - descarga lo que falta o ha cambiado (compara el SHA de git, no solo el nombre);
   - **borra** lo que no está en el repo dentro de esas tres carpetas.
3. Guarda la versión y arranca el juego. Si falla la red, el juego arranca igual y se reintenta en el siguiente arranque.

Notas:
- Los jars de PolyMC y Prism solo sincronizan la carpeta `.minecraft`/`minecraft` de una instancia (con `instance.cfg` al lado). Nunca tocan `%APPDATA%\.minecraft`, ni siquiera con `--game-dir`.
- El jar del Minecraft Launcher no toca instancias de PolyMC/Prism. Si se ejecuta dentro de uno de esos launchers, no sincroniza nada.
- `config/` no se sincroniza, igual que en la 0.9.
- En macOS no sale ventana dentro del juego, porque Swing puede bloquear la JVM del juego. El progreso queda en el log.
- Log: `<carpeta del juego>/logs/spg-modpack-sync.log`.
- Registro de archivos descargados: `<carpeta del juego>/.spgsync-manifest`.

## Ejecutarlo a mano
```
java -jar SPGModpackSync-Prism-1.0.jar [--game-dir RUTA] [--dry-run] [--no-gui]
```
`--dry-run` muestra qué descargaría y borraría, sin tocar nada.

## Compilar
JDK 17 o superior. Linux/macOS: `./build.sh`. Windows: `build.bat`. Los jars salen en `dist/`.
Los ajustes (repo, rama, carpetas a sincronizar) están en `src/com/forgesync/Config.java`.

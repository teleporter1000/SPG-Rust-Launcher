package com.forgesync;

import java.io.IOException;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Los tres launchers soportados y cómo encontrar en cada uno la carpeta del juego
 * (la que contiene mods/, resourcepacks/, options.txt...).
 */
enum Launcher {
    MINECRAFT("Minecraft Launcher"),
    POLYMC("PolyMC"),
    PRISM("Prism Launcher");

    final String displayName;

    Launcher(String displayName) {
        this.displayName = displayName;
    }

    enum Os { WINDOWS, MAC, LINUX }

    static Os os() {
        String n = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        if (n.contains("win")) return Os.WINDOWS;
        if (n.contains("mac") || n.contains("darwin")) return Os.MAC;
        return Os.LINUX;
    }

    private static Path home() {
        return Paths.get(System.getProperty("user.home"));
    }

    private static Path appData() {
        String a = System.getenv("APPDATA");
        return a != null && !a.isBlank() ? Paths.get(a) : home().resolve("AppData").resolve("Roaming");
    }

    private static Path xdgData() {
        String x = System.getenv("XDG_DATA_HOME");
        return x != null && !x.isBlank() ? Paths.get(x) : home().resolve(".local").resolve("share");
    }

    /**
     * Busca la carpeta del juego.
     *
     * @param agentJar ruta del propio .jar (puede ser null)
     * @param log      para explicar qué se ha detectado
     * @return la carpeta, o null si no se ha podido encontrar
     */
    Path detectGameDir(Path agentJar, Log log) {
        return this == MINECRAFT ? detectOfficial(agentJar, log) : detectMultiMc(agentJar, log);
    }

    // ---------------------------------------------------------------- Minecraft Launcher

    /** Carpeta por defecto del launcher oficial en cada sistema. */
    static Path officialDefault() {
        switch (os()) {
            case WINDOWS: return appData().resolve(".minecraft");
            case MAC: return home().resolve("Library").resolve("Application Support").resolve("minecraft");
            default: return home().resolve(".minecraft");
        }
    }

    private Path detectOfficial(Path agentJar, Log log) {
        // 1. El launcher oficial pasa --gameDir al juego (incluye carpetas personalizadas del perfil).
        Path fromArgs = gameDirFromCommandLine();
        if (fromArgs != null && Files.isDirectory(fromArgs)) {
            log.info("Carpeta del juego (--gameDir): " + fromArgs);
            return fromArgs;
        }
        // 2. El .jar está en la raíz de .minecraft (ahí lo pone el instalador).
        if (agentJar != null) {
            Path dir = agentJar.getParent();
            if (dir != null && Files.isRegularFile(dir.resolve("launcher_profiles.json"))) {
                log.info("Carpeta del juego (junto al .jar): " + dir);
                return dir;
            }
        }
        // 3. Ruta por defecto del sistema.
        Path def = officialDefault();
        log.info("Carpeta del juego (ruta por defecto): " + def);
        return def;
    }

    /**
     * Saca el valor de --gameDir de la línea de comandos de la JVM. La ruta puede tener espacios,
     * así que se toma todo hasta la siguiente opción " --".
     */
    static Path gameDirFromCommandLine() {
        String cmd = System.getProperty("sun.java.command", "");
        int i = cmd.indexOf("--gameDir ");
        if (i < 0) return null;
        String rest = cmd.substring(i + "--gameDir ".length());
        int end = rest.indexOf(" --");
        String value = (end >= 0 ? rest.substring(0, end) : rest).trim();
        if (value.length() >= 2 && value.startsWith("\"") && value.endsWith("\"")) {
            value = value.substring(1, value.length() - 1);
        }
        return value.isEmpty() ? null : Paths.get(value);
    }

    // ---------------------------------------------------------------- PolyMC / Prism

    /** Carpetas de datos por defecto (instalación normal y Flatpak). */
    List<Path> dataDirs() {
        String name = this == POLYMC ? "PolyMC" : "PrismLauncher";
        String flatpakId = this == POLYMC ? "org.polymc.PolyMC" : "org.prismlauncher.PrismLauncher";
        List<Path> dirs = new ArrayList<>();
        switch (os()) {
            case WINDOWS:
                dirs.add(appData().resolve(name));
                break;
            case MAC:
                dirs.add(home().resolve("Library").resolve("Application Support").resolve(name));
                break;
            default:
                dirs.add(xdgData().resolve(name));
                dirs.add(home().resolve(".var").resolve("app").resolve(flatpakId)
                        .resolve("data").resolve(name));
        }
        return dirs;
    }

    private Path detectMultiMc(Path agentJar, Log log) {
        // 1. PolyMC y Prism exportan la carpeta del juego de la instancia al proceso.
        String env = System.getenv("INST_MC_DIR");
        if (env != null && !env.isBlank() && Files.isDirectory(Paths.get(env))) {
            Path p = Paths.get(env);
            log.info("Carpeta del juego (INST_MC_DIR): " + p);
            return p;
        }
        // 2. El .jar está en la carpeta de la instancia o dentro de su .minecraft.
        if (agentJar != null) {
            Path dir = agentJar.getParent();
            if (dir != null && isInstanceDir(dir)) {
                Path p = gameDirOfInstance(dir);
                log.info("Carpeta del juego (instancia del .jar): " + p);
                return p;
            }
            if (dir != null && dir.getParent() != null && isInstanceDir(dir.getParent())) {
                log.info("Carpeta del juego (junto al .jar): " + dir);
                return dir;
            }
        }
        // 3. El launcher arranca el juego con la carpeta del juego como directorio de trabajo.
        Path cwd = Paths.get(System.getProperty("user.dir")).toAbsolutePath();
        if (cwd.getParent() != null && isInstanceDir(cwd.getParent())) {
            log.info("Carpeta del juego (directorio de trabajo): " + cwd);
            return cwd;
        }
        // 4. Buscar la instancia por nombre en las carpetas por defecto del launcher.
        List<Path> found = new ArrayList<>();
        for (Path data : dataDirs()) {
            Path instances = instancesDir(data);
            if (!Files.isDirectory(instances)) continue;
            try (DirectoryStream<Path> ds = Files.newDirectoryStream(instances)) {
                for (Path inst : ds) {
                    if (isInstanceDir(inst) && Config.INSTANCE_NAME.equals(instanceName(inst))) {
                        found.add(inst);
                    }
                }
            } catch (IOException ignored) {
                // Carpeta ilegible: se sigue con la siguiente.
            }
        }
        if (found.size() == 1) {
            Path p = gameDirOfInstance(found.get(0));
            log.info("Carpeta del juego (instancia \"" + Config.INSTANCE_NAME + "\"): " + p);
            return p;
        }
        if (found.size() > 1) {
            log.error("Hay " + found.size() + " instancias llamadas \"" + Config.INSTANCE_NAME
                    + "\". Usa --game-dir para elegir una.");
        } else {
            log.error("No se encontró la instancia \"" + Config.INSTANCE_NAME + "\" de " + displayName
                    + ". Pon el .jar en la carpeta de la instancia o usa --game-dir.");
        }
        return null;
    }

    static boolean isInstanceDir(Path dir) {
        return Files.isRegularFile(dir.resolve("instance.cfg"));
    }

    /**
     * True si el juego lo ha lanzado PolyMC o Prism: exportan INST_DIR, arrancan con su propia
     * clase de entrada y usan la carpeta de la instancia como directorio de trabajo.
     */
    static boolean runningInMultiMc() {
        String inst = System.getenv("INST_DIR");
        if (inst != null && !inst.isBlank()) return true;
        String cmd = System.getProperty("sun.java.command", "");
        if (cmd.startsWith("org.multimc.") || cmd.startsWith("org.prismlauncher.")) return true;
        return isInstanceGameDir(Paths.get(System.getProperty("user.dir")).toAbsolutePath());
    }

    /** True si es la carpeta ".minecraft" o "minecraft" de una instancia de PolyMC / Prism. */
    static boolean isInstanceGameDir(Path dir) {
        Path name = dir.getFileName();
        Path parent = dir.getParent();
        return name != null && parent != null && isInstanceDir(parent)
                && (name.toString().equals(".minecraft") || name.toString().equals("minecraft"));
    }

    /** PolyMC usa ".minecraft" y Prism "minecraft"; se respeta la que ya exista. */
    Path gameDirOfInstance(Path inst) {
        Path dot = inst.resolve(".minecraft");
        Path plain = inst.resolve("minecraft");
        if (Files.isDirectory(dot)) return dot;
        if (Files.isDirectory(plain)) return plain;
        return this == PRISM ? plain : dot;
    }

    /** Respeta InstanceDir si se ha cambiado en la configuración del launcher. */
    private Path instancesDir(Path data) {
        String cfgName = this == POLYMC ? "polymc.cfg" : "prismlauncher.cfg";
        String custom = readCfgValue(data.resolve(cfgName), "InstanceDir");
        if (custom != null && !custom.isBlank()) {
            Path p = Paths.get(custom);
            return p.isAbsolute() ? p : data.resolve(p);
        }
        return data.resolve("instances");
    }

    private static String instanceName(Path inst) {
        return readCfgValue(inst.resolve("instance.cfg"), "name");
    }

    private static String readCfgValue(Path file, String key) {
        if (!Files.isRegularFile(file)) return null;
        try {
            for (String line : Files.readAllLines(file)) {
                if (line.startsWith(key + "=")) return line.substring(key.length() + 1).trim();
            }
        } catch (IOException ignored) {
            // Sin valor.
        }
        return null;
    }
}

package com.forgesync;

import java.awt.GraphicsEnvironment;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Arranque común de los tres jars. Como agente ({@code -javaagent}) se ejecuta dentro de la JVM de
 * Minecraft antes que el juego y bloquea hasta terminar. Nunca lanza excepciones hacia fuera:
 * si algo falla, el juego arranca igualmente.
 */
final class Agent {
    private Agent() {}

    /** Llamado desde premain de cada jar. */
    static void premain(Launcher launcher) {
        try {
            run(launcher, new String[0], true);
        } catch (Throwable t) {
            System.out.println("[SPG Sync] Error inesperado, se continúa sin sincronizar: " + t);
        }
    }

    /** Llamado desde main de cada jar (doble clic o java -jar). */
    static void main(Launcher launcher, String[] args) {
        boolean ok;
        try {
            ok = run(launcher, args, false);
        } catch (Throwable t) {
            t.printStackTrace();
            ok = false;
        }
        System.exit(ok ? 0 : 1);
    }

    /**
     * Opciones al ejecutarlo a mano:
     * --game-dir RUTA  carpeta del juego (si no, se detecta)
     * --dry-run        solo muestra qué descargaría y borraría
     * --no-gui         sin ventana
     */
    static boolean run(Launcher launcher, String[] args, boolean agentMode) throws InterruptedException {
        Path gameDirArg = null;
        boolean dryRun = false;
        boolean noGui = false;
        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--game-dir":
                    if (i + 1 < args.length) gameDirArg = Paths.get(args[++i]);
                    break;
                case "--dry-run": dryRun = true; break;
                case "--no-gui": noGui = true; break;
                default: System.out.println("[SPG Sync] Opción desconocida: " + args[i]);
            }
        }

        // En macOS el juego arranca con -XstartOnFirstThread y abrir ventanas de Swing dentro de
        // esa JVM puede bloquearla. Ahí, como agente, se trabaja sin ventana (sale en el log).
        boolean gui = !noGui && !GraphicsEnvironment.isHeadless()
                && !(agentMode && Launcher.os() == Launcher.Os.MAC);

        AtomicBoolean cancelled = new AtomicBoolean(false);
        Log log = new Log();
        Window window = gui ? Window.open(launcher, cancelled) : null;
        log.attach(window);

        boolean[] result = {false};
        Path finalGameDirArg = gameDirArg;
        boolean finalDryRun = dryRun;
        Thread worker = new Thread(() -> result[0] = work(launcher, finalGameDirArg, finalDryRun,
                agentMode, log, window, cancelled), "SPGSync-Worker");
        worker.setDaemon(true);
        worker.start();

        if (window != null) {
            window.waitClosed();
            if (worker.isAlive()) {
                // Se ha cancelado: se espera a que termine el archivo en curso (máx. 15 s).
                // Los archivos se escriben como .spgsync-tmp, así que nunca queda un mod a medias.
                cancelled.set(true);
                worker.interrupt();
                worker.join(15_000);
            }
        } else {
            worker.join();
        }
        return result[0];
    }

    private static boolean work(Launcher launcher, Path gameDirArg, boolean dryRun, boolean agentMode,
                                Log log, Window window, AtomicBoolean cancelled) {
        String continueText = agentMode ? "Jugar" : "Cerrar";
        try {
            log.info("SPG Modpack Sync " + Config.SYNC_VERSION + " para " + launcher.displayName
                    + " (" + System.getProperty("os.name") + ")");
            Path gameDir = gameDirArg != null ? gameDirArg : launcher.detectGameDir(agentJar(), log);
            if (gameDir == null) {
                finish(log, window, agentMode, "No se encontró la carpeta del juego", false, agentMode ? "Jugar sin sincronizar" : "Cerrar");
                return false;
            }
            gameDir = gameDir.toAbsolutePath().normalize();
            // Los jars de PolyMC y Prism solo tocan carpetas de sus instancias, nunca la del launcher oficial.
            if (launcher != Launcher.MINECRAFT && !Launcher.isInstanceGameDir(gameDir)) {
                log.error(gameDir + " no es la carpeta de una instancia de " + launcher.displayName
                        + " (falta instance.cfg en la carpeta de encima). No se sincroniza nada.");
                finish(log, window, agentMode, "Carpeta no válida para " + launcher.displayName, false,
                        agentMode ? "Jugar sin sincronizar" : "Cerrar");
                return false;
            }
            // El jar del launcher oficial nunca toca instancias de PolyMC / Prism, ni se ejecuta dentro de ellas.
            if (launcher == Launcher.MINECRAFT && (Launcher.isInstanceGameDir(gameDir)
                    || (agentMode && Launcher.runningInMultiMc()))) {
                log.error("Este jar es para el Minecraft Launcher, pero se está usando con PolyMC o Prism"
                        + " (" + gameDir + "). Usa el jar de ese launcher. No se sincroniza nada.");
                finish(log, window, agentMode, "Jar equivocado para este launcher", false,
                        agentMode ? "Jugar sin sincronizar" : "Cerrar");
                return false;
            }
            if (!Files.isDirectory(gameDir)) {
                if (gameDir.getParent() == null || !Files.isDirectory(gameDir.getParent())) {
                    log.error("La carpeta " + gameDir + " no existe. ¿Está instalado " + launcher.displayName + "?");
                    finish(log, window, agentMode, "No se encontró la carpeta del juego", false, continueText);
                    return false;
                }
                Files.createDirectories(gameDir);
            }
            log.openFile(gameDir);
            log.info("Carpeta del juego: " + gameDir);

            Syncer syncer = new Syncer(gameDir, new GitHub(log), log, cancelled);
            if (!syncer.needsSync() && !dryRun) {
                finish(log, window, agentMode, "El modpack está actualizado", true, continueText);
                return true;
            }
            log.status(dryRun ? "Simulando sincronización..." : "Sincronizando el modpack...");
            boolean ok = syncer.fullSync(dryRun);
            finish(log, window, agentMode, ok ? (dryRun ? "Simulación terminada" : "Sincronización completada")
                    : "Sincronización con errores", ok, agentMode && !ok ? "Jugar igualmente" : continueText);
            return ok;
        } catch (InterruptedException e) {
            log.info("Sincronización cancelada. Se completará en el próximo arranque.");
            finish(log, window, agentMode, "Cancelado", false, continueText);
            return false;
        } catch (Exception e) {
            log.error(e.getMessage() != null ? e.getMessage() : e.toString());
            finish(log, window, agentMode, "Error al conectar con el servidor", false,
                    agentMode ? "Jugar sin sincronizar" : "Cerrar");
            return false;
        } finally {
            log.closeFile();
        }
    }

    /** Como agente, si todo va bien la ventana se cierra sola y arranca el juego. */
    private static void finish(Log log, Window window, boolean agentMode, String msg, boolean ok,
                               String buttonText) {
        log.info(msg);
        if (window != null) window.finish(msg, ok, ok && agentMode ? 1500 : 0, buttonText);
    }

    /** Ruta del propio .jar, o null si no se puede saber. */
    private static Path agentJar() {
        try {
            Path p = Paths.get(Agent.class.getProtectionDomain().getCodeSource().getLocation().toURI());
            return Files.isRegularFile(p) ? p.toAbsolutePath() : null;
        } catch (Exception e) {
            return null;
        }
    }
}

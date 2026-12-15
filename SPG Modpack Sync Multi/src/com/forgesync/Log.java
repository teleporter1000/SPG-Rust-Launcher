package com.forgesync;

import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;

/**
 * Salida del sync: consola (aparece en el log del launcher), archivo de log y, si la hay,
 * la ventana. Es seguro llamarlo desde cualquier hilo.
 */
class Log {
    private static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm:ss");

    private Window window;
    private PrintWriter file;

    void attach(Window window) {
        this.window = window;
    }

    /** Empieza a copiar el log a gameDir/logs/spg-modpack-sync.log (se sobrescribe en cada arranque). */
    synchronized void openFile(Path gameDir) {
        try {
            Path p = gameDir.resolve(Config.LOG_FILE);
            Files.createDirectories(p.getParent());
            file = new PrintWriter(Files.newBufferedWriter(p, StandardCharsets.UTF_8,
                    StandardOpenOption.CREATE, StandardOpenOption.TRUNCATE_EXISTING), true);
        } catch (IOException e) {
            info("No se pudo crear el archivo de log: " + e.getMessage());
        }
    }

    synchronized void closeFile() {
        if (file != null) {
            file.close();
            file = null;
        }
    }

    /** Mensaje principal (encima de la barra de progreso). También va al log. */
    void status(String msg) {
        if (window != null) window.setStatus(msg);
        info(msg);
    }

    synchronized void info(String msg) {
        String line = "[SPG Sync " + LocalDateTime.now().format(TIME) + "] " + msg;
        System.out.println(line);
        if (file != null) file.println(line);
        if (window != null) window.append(msg);
    }

    void error(String msg) {
        info("ERROR: " + msg);
    }

    /** Con total 0 o menos la barra pasa a modo indeterminado. */
    void progress(int done, int total) {
        if (window != null) window.setProgress(done, total);
    }
}

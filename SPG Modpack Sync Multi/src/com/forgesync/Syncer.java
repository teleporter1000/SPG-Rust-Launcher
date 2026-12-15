package com.forgesync;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.stream.Stream;

/** Compara la carpeta del juego con el repo y la deja igual. */
final class Syncer {
    private final Path gameDir;
    private final GitHub github;
    private final Log log;
    private final AtomicBoolean cancelled;
    private String remoteVersionText;

    Syncer(Path gameDir, GitHub github, Log log, AtomicBoolean cancelled) {
        this.gameDir = gameDir;
        this.github = github;
        this.log = log;
        this.cancelled = cancelled;
    }

    /** "SPG 5.2 = 0.2.3" pasa a "0.2.3". Sin " = ", se usa la primera línea entera. */
    static String parseVersion(String text) {
        if (text == null) return null;
        String line = text.strip().split("\\R", 2)[0].strip();
        int eq = line.indexOf('=');
        String v = (eq >= 0 ? line.substring(eq + 1) : line).strip();
        return v.isEmpty() ? null : v;
    }

    private Path versionFile() {
        return gameDir.resolve(Config.VERSION_FILE);
    }

    /** True si la versión local no coincide con la del repo o si falta algo en la carpeta. */
    boolean needsSync() throws IOException, InterruptedException {
        log.status("Comprobando versión del modpack...");
        remoteVersionText = github.versionText();
        String remote = parseVersion(remoteVersionText);
        String local = Files.isRegularFile(versionFile())
                ? parseVersion(Files.readString(versionFile(), StandardCharsets.UTF_8)) : null;
        log.info("Versión servidor : " + remote);
        log.info("Versión local    : " + local);
        if (remote == null) throw new IOException(Config.VERSION_FILE + " del repo está vacío");
        if (!remote.equals(local)) return true;
        if (!Files.isRegularFile(gameDir.resolve(Config.MANIFEST_FILE))) {
            log.info("Falta el registro de archivos: se comprobará todo.");
            return true;
        }
        return false;
    }

    /** Resultado de comparar local con remoto. */
    record Plan(List<RemoteFile> download, List<Path> delete, Map<String, String> manifest) {}

    Plan plan() throws IOException, InterruptedException {
        log.status("Listando archivos del repositorio...");
        Map<String, RemoteFile> remote = new LinkedHashMap<>();
        for (RemoteFile f : github.files()) {
            if (isSynced(f.rel())) remote.put(f.rel(), f);
        }
        log.info("Total remoto: " + remote.size() + " archivos");
        for (String folder : Config.FOLDERS) {
            long n = remote.keySet().stream().filter(r -> r.startsWith(folder + "/")).count();
            log.info("  " + folder + "/: " + n + (n == 1 ? " archivo" : " archivos"));
        }

        log.status("Comparando con los archivos locales...");
        Map<String, String> manifest = readManifest();
        Map<String, String> newManifest = new TreeMap<>();
        List<RemoteFile> download = new ArrayList<>();
        int checked = 0;
        for (RemoteFile f : remote.values()) {
            if (cancelled.get()) throw new InterruptedException();
            log.progress(++checked, remote.size());
            Path local = resolve(f.rel());
            if (!Files.isRegularFile(local)) {
                download.add(f);
            } else if (f.sha().equals(manifest.get(f.rel())) || f.sha().equals(gitBlobSha(local))) {
                // Ya está: igual al registro o con el mismo contenido que el repo.
                newManifest.put(f.rel(), f.sha());
            } else {
                download.add(f);
            }
        }

        List<Path> delete = new ArrayList<>();
        for (String folder : Config.FOLDERS) {
            Path dir = gameDir.resolve(folder);
            if (!Files.isDirectory(dir)) continue;
            try (Stream<Path> walk = Files.walk(dir)) {
                walk.filter(Files::isRegularFile)
                        .filter(p -> !remote.containsKey(rel(p)))
                        .forEach(delete::add);
            }
        }
        return new Plan(download, delete, newManifest);
    }

    /** Descarga lo que falta, borra lo que sobra y actualiza la versión local. */
    boolean fullSync(boolean dryRun) throws IOException, InterruptedException {
        Plan plan = plan();
        log.info("Archivos a descargar: " + plan.download().size() + "  |  a borrar: " + plan.delete().size());
        if (dryRun) {
            plan.download().forEach(f -> log.info("  [GET] " + f.rel()));
            plan.delete().forEach(p -> log.info("  [DEL] " + rel(p)));
            log.status("Simulación: no se ha cambiado nada.");
            return true;
        }

        int errors = 0;
        for (Path p : plan.delete()) {
            try {
                Files.deleteIfExists(p);
                log.info("  [DEL] " + rel(p));
            } catch (IOException e) {
                errors++;
                log.error("No se pudo borrar " + rel(p) + ": " + e.getMessage());
            }
        }

        Map<String, String> manifest = plan.manifest();
        int total = plan.download().size();
        int done = 0;
        try {
            for (RemoteFile f : plan.download()) {
                if (cancelled.get()) throw new InterruptedException();
                done++;
                log.status("Descargando " + done + "/" + total + ": " + f.rel());
                log.progress(done - 1, total);
                try {
                    github.download(f, resolve(f.rel()));
                    manifest.put(f.rel(), f.sha());
                    log.info("  [GET] " + f.rel());
                } catch (IOException e) {
                    errors++;
                    log.error(f.rel() + ": " + e.getMessage());
                }
            }
            log.progress(total, total);
        } finally {
            // Se guarda lo descargado aunque se cancele, para no repetirlo la próxima vez.
            writeManifest(manifest);
        }

        if (errors > 0) {
            log.error(errors + " archivo(s) con error. Se reintentará en el próximo arranque.");
            return false;
        }
        Files.writeString(versionFile(), remoteVersionText, StandardCharsets.UTF_8);
        log.info(Config.VERSION_FILE + " actualizado.");
        return true;
    }

    private static boolean isSynced(String rel) {
        if (Config.ROOT_FILES.contains(rel)) return true;
        for (String folder : Config.FOLDERS) {
            if (rel.startsWith(folder + "/")) return true;
        }
        return false;
    }

    /** Ruta del repo ("mods/x.jar") a ruta local, sin dejar salir de la carpeta del juego. */
    private Path resolve(String rel) throws IOException {
        Path p = gameDir.resolve(rel).normalize();
        if (!p.startsWith(gameDir.normalize())) throw new IOException("Ruta no válida en el repo: " + rel);
        return p;
    }

    private String rel(Path p) {
        return gameDir.relativize(p).toString().replace('\\', '/');
    }

    private Map<String, String> readManifest() {
        Map<String, String> m = new LinkedHashMap<>();
        Path file = gameDir.resolve(Config.MANIFEST_FILE);
        if (!Files.isRegularFile(file)) return m;
        try {
            for (String line : Files.readAllLines(file, StandardCharsets.UTF_8)) {
                int tab = line.indexOf('\t');
                if (tab > 0) m.put(line.substring(tab + 1), line.substring(0, tab));
            }
        } catch (IOException e) {
            log.info("No se pudo leer " + Config.MANIFEST_FILE + ": " + e.getMessage());
        }
        return m;
    }

    private void writeManifest(Map<String, String> m) {
        StringBuilder b = new StringBuilder();
        new TreeMap<>(m).forEach((rel, sha) -> b.append(sha).append('\t').append(rel).append('\n'));
        try {
            Files.writeString(gameDir.resolve(Config.MANIFEST_FILE), b.toString(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            log.error("No se pudo guardar " + Config.MANIFEST_FILE + ": " + e.getMessage());
        }
    }

    /** SHA-1 que git calcula para un archivo ("blob <tamaño>\0" + contenido). */
    static String gitBlobSha(Path p) throws IOException {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-1");
            md.update(("blob " + Files.size(p) + "\0").getBytes(StandardCharsets.US_ASCII));
            byte[] buf = new byte[1 << 16];
            try (InputStream in = Files.newInputStream(p)) {
                for (int n; (n = in.read(buf)) > 0; ) md.update(buf, 0, n);
            }
            StringBuilder hex = new StringBuilder();
            for (byte x : md.digest()) hex.append(String.format("%02x", x));
            return hex.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}

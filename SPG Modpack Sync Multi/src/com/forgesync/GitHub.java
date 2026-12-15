package com.forgesync;

import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * Acceso a GitHub. Todo se lee de un commit fijo (el último de la rama al arrancar), así la
 * versión y la lista de archivos siempre coinciden aunque alguien suba cambios a mitad.
 */
final class GitHub {
    private static final String UA = "SPG-Modpack-Sync/" + Config.SYNC_VERSION;
    private static final String LFS_POINTER = "version https://git-lfs.github.com/spec/v1";
    private static final int RETRIES = 3;

    private final HttpClient http = HttpClient.newBuilder()
            .connectTimeout(Duration.ofSeconds(15))
            .followRedirects(HttpClient.Redirect.NORMAL)
            .build();
    private final Log log;
    private String commit;

    GitHub(Log log) {
        this.log = log;
    }

    private static String api(String rest) {
        return "https://api.github.com/repos/" + Config.GITHUB_USER + "/" + Config.GITHUB_REPO + rest;
    }

    /** Codifica cada tramo de una ruta para una URL (espacios como %20). */
    static String encodePath(String path) {
        StringBuilder b = new StringBuilder();
        for (String part : path.split("/", -1)) {
            if (b.length() > 0) b.append('/');
            b.append(URLEncoder.encode(part, StandardCharsets.UTF_8).replace("+", "%20"));
        }
        return b.toString();
    }

    private HttpRequest.Builder request(String url) {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(url))
                .timeout(Duration.ofSeconds(60))
                .header("User-Agent", UA);
        String token = Config.token();
        if (!token.isEmpty() && url.startsWith("https://api.github.com/")) {
            b.header("Authorization", "Bearer " + token);
        }
        return b;
    }

    private String getText(HttpRequest req, String what) throws IOException, InterruptedException {
        HttpResponse<String> r = http.send(req, HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
        if (r.statusCode() != 200) {
            String hint = "";
            if (r.statusCode() == 404) {
                hint = ". Si el repo es privado, configura GITHUB_TOKEN en Config.java";
            } else if (r.statusCode() == 403 || r.statusCode() == 429) {
                hint = ". Límite de peticiones de GitHub alcanzado, prueba más tarde";
            }
            throw new IOException("HTTP " + r.statusCode() + " al pedir " + what + hint);
        }
        return r.body();
    }

    /** SHA del último commit de la rama. Se pide una vez por arranque. */
    String commit() throws IOException, InterruptedException {
        if (commit == null) {
            HttpRequest req = request(api("/commits/" + encodePath(Config.GITHUB_BRANCH)))
                    .header("Accept", "application/vnd.github.sha").build();
            commit = getText(req, "el último commit").trim();
            if (!commit.matches("[0-9a-f]{40}")) {
                throw new IOException("Respuesta inesperada al pedir el commit: " + commit);
            }
        }
        return commit;
    }

    private String rawUrl(String repoPath) throws IOException, InterruptedException {
        return "https://raw.githubusercontent.com/" + Config.GITHUB_USER + "/" + Config.GITHUB_REPO + "/"
                + commit() + "/" + encodePath(repoPath);
    }

    /** Contenido de SPGModpackVersion.txt del repo. */
    String versionText() throws IOException, InterruptedException {
        String path = Config.REPO_ROOT + "/" + Config.VERSION_FILE;
        return getText(request(rawUrl(path)).build(), path);
    }

    /** Archivos del modpack (todo lo que hay bajo REPO_ROOT/.minecraft/). */
    List<RemoteFile> files() throws IOException, InterruptedException {
        HttpRequest req = request(api("/git/trees/" + commit() + "?recursive=1"))
                .header("Accept", "application/vnd.github+json").build();
        Map<String, Object> root = Json.obj(Json.parse(getText(req, "la lista de archivos")));
        if (Boolean.TRUE.equals(root.get("truncated"))) {
            log.info("AVISO: GitHub ha recortado la lista de archivos (repo demasiado grande).");
        }
        String prefix = Config.REPO_ROOT + "/.minecraft/";
        List<RemoteFile> out = new ArrayList<>();
        for (Object o : Json.arr(root.get("tree"))) {
            Map<String, Object> e = Json.obj(o);
            String path = Json.str(e.get("path"));
            if (!"blob".equals(e.get("type")) || path == null || !path.startsWith(prefix)) continue;
            out.add(new RemoteFile(path, path.substring(prefix.length()), Json.str(e.get("sha")),
                    Json.num(e.get("size"))));
        }
        return out;
    }

    /**
     * Descarga un archivo a {@code dest}. Escribe primero en un temporal y lo mueve al final, así
     * un corte a mitad nunca deja un mod roto. Reintenta si falla la red.
     */
    void download(RemoteFile f, Path dest) throws IOException, InterruptedException {
        IOException last = null;
        for (int attempt = 1; attempt <= RETRIES; attempt++) {
            try {
                downloadOnce(f, dest);
                return;
            } catch (IOException e) {
                last = e;
                if (attempt < RETRIES) {
                    log.info("  reintentando (" + attempt + "/" + (RETRIES - 1) + "): " + e.getMessage());
                    Thread.sleep(1000L * attempt);
                }
            }
        }
        throw last;
    }

    private void downloadOnce(RemoteFile f, Path dest) throws IOException, InterruptedException {
        Files.createDirectories(dest.getParent());
        Path tmp = dest.resolveSibling(dest.getFileName() + ".spgsync-tmp");
        try {
            fetchTo(request(rawUrl(f.repoPath())).build(), tmp, f.repoPath());
            if (Files.size(tmp) < 1024 && isLfsPointer(tmp)) {
                fetchLfs(Files.readString(tmp), tmp, f.repoPath());
            }
            try {
                Files.move(tmp, dest, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, dest, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    /** Error de red o HTTP (no de disco). */
    private static final class HttpException extends IOException {
        private static final long serialVersionUID = 1L;

        HttpException(String msg) {
            super(msg);
        }
    }

    private void fetchTo(HttpRequest req, Path tmp, String what) throws IOException, InterruptedException {
        HttpResponse<InputStream> r;
        try {
            r = http.send(req, HttpResponse.BodyHandlers.ofInputStream());
        } catch (IOException e) {
            throw new HttpException("sin conexión con " + req.uri().getHost() + ": " + e.getMessage());
        }
        try (InputStream in = r.body()) {
            if (r.statusCode() != 200) {
                throw new HttpException("HTTP " + r.statusCode() + " descargando " + what);
            }
            try {
                Files.copy(in, tmp, StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException e) {
                Files.deleteIfExists(tmp);
                throw new HttpException("descarga cortada de " + what + ": " + e.getMessage());
            }
        }
    }

    private static boolean isLfsPointer(Path p) throws IOException {
        return Files.readString(p, StandardCharsets.ISO_8859_1).startsWith(LFS_POINTER);
    }

    /** Descarga el contenido real de un archivo guardado con Git LFS. */
    private void fetchLfs(String pointer, Path tmp, String what) throws IOException, InterruptedException {
        String oid = null;
        long size = -1;
        for (String line : pointer.split("\n")) {
            if (line.startsWith("oid sha256:")) oid = line.substring("oid sha256:".length()).trim();
            if (line.startsWith("size ")) size = Long.parseLong(line.substring(5).trim());
        }
        if (oid == null || size < 0) throw new HttpException("puntero de Git LFS no válido: " + what);

        String body = "{\"operation\":\"download\",\"transfers\":[\"basic\"],\"objects\":[{\"oid\":"
                + Json.quote(oid) + ",\"size\":" + size + "}]}";
        String url = "https://github.com/" + Config.GITHUB_USER + "/" + Config.GITHUB_REPO
                + ".git/info/lfs/objects/batch";
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(url))
                .timeout(Duration.ofSeconds(60))
                .header("User-Agent", UA)
                .header("Accept", "application/vnd.git-lfs+json")
                .header("Content-Type", "application/vnd.git-lfs+json")
                .POST(HttpRequest.BodyPublishers.ofString(body));
        String token = Config.token();
        if (!token.isEmpty()) b.header("Authorization", "Bearer " + token);
        HttpResponse<String> r = http.send(b.build(), HttpResponse.BodyHandlers.ofString());
        if (r.statusCode() != 200) throw new HttpException("[LFS] HTTP " + r.statusCode() + " en " + what);

        Map<String, Object> obj = Json.obj(Json.arr(Json.obj(Json.parse(r.body())).get("objects")).get(0));
        Object actions = obj.get("actions");
        if (!(actions instanceof Map)) throw new HttpException("[LFS] sin enlace de descarga para " + what);
        Map<String, Object> dl = Json.obj(Json.obj(actions).get("download"));
        String href = Json.str(dl.get("href"));
        if (href == null) throw new HttpException("[LFS] sin 'href' para " + what);

        HttpRequest.Builder get = HttpRequest.newBuilder(URI.create(href))
                .timeout(Duration.ofMinutes(10)).header("User-Agent", UA);
        if (dl.get("header") instanceof Map) {
            for (Map.Entry<String, Object> h : Json.obj(dl.get("header")).entrySet()) {
                if (h.getValue() instanceof String) get.header(h.getKey(), (String) h.getValue());
            }
        }
        fetchTo(get.build(), tmp, what);
        if (Files.size(tmp) != size) {
            throw new HttpException("[LFS] tamaño incorrecto en " + what);
        }
    }
}

package com.forgesync;

import java.util.List;
import java.util.Set;

/** Ajustes fijos del sync. Cambia aquí el repo, la carpeta del modpack o qué se sincroniza. */
final class Config {
    static final String SYNC_VERSION = "1.0";

    static final String GITHUB_USER = "teleporter1000";
    static final String GITHUB_REPO = "SPG-Modpack-Sync";
    static final String GITHUB_BRANCH = "main";
    /** Carpeta del modpack dentro del repo. Los archivos del juego están en REPO_ROOT/.minecraft/. */
    static final String REPO_ROOT = "SPG 5.2";
    /** Solo hace falta si el repo es privado. También se puede pasar con la variable SPG_GITHUB_TOKEN. */
    static final String GITHUB_TOKEN = "";

    /** Nombre de la instancia en PolyMC / Prism (se usa solo si no se puede detectar de otra forma). */
    static final String INSTANCE_NAME = "SPG 5.2";

    static final String VERSION_FILE = "SPGModpackVersion.txt";
    /** Registro local de qué versión (SHA de git) de cada archivo hay descargada. */
    static final String MANIFEST_FILE = ".spgsync-manifest";
    static final String LOG_FILE = "logs/spg-modpack-sync.log";

    /** Carpetas que se sincronizan por completo: lo que no esté en el repo se borra. */
    static final List<String> FOLDERS = List.of("mods", "resourcepacks", "shaderpacks");
    /** Archivos sueltos en la raíz de .minecraft que se sincronizan. */
    static final Set<String> ROOT_FILES = Set.of("options.txt");

    static String token() {
        String env = System.getenv("SPG_GITHUB_TOKEN");
        return env != null && !env.isBlank() ? env.trim() : GITHUB_TOKEN;
    }

    private Config() {}
}

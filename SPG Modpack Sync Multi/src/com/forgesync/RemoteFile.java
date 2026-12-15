package com.forgesync;

/**
 * Un archivo del modpack en el repo.
 *
 * @param repoPath ruta completa en el repo ("SPG 5.2/.minecraft/mods/x.jar")
 * @param rel      ruta relativa a .minecraft con '/' ("mods/x.jar")
 * @param sha      SHA del blob de git
 * @param size     tamaño en el repo (si es un puntero de Git LFS, el del puntero)
 */
record RemoteFile(String repoPath, String rel, String sha, long size) {}

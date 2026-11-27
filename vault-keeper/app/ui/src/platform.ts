// Plateforme hôte, lue côté UI (zéro IPC). Sert à poser `platform-macos` sur <html> : la barre de
// titre macOS est en surimpression (feux de signalisation sur la barre du haut).

/** Vrai seulement dans la fenêtre Tauri sous macOS : dans un navigateur, la barre native existe. */
export function isMacosWindow(userAgent: string, inTauri: boolean): boolean {
  return inTauri && /Mac OS X|Macintosh/.test(userAgent) && !/iPhone|iPad/.test(userAgent);
}

export function applyPlatformClass(root: HTMLElement, userAgent: string, inTauri: boolean): void {
  root.classList.toggle("platform-macos", isMacosWindow(userAgent, inTauri));
}

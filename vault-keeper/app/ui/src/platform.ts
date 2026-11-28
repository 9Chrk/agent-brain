// Détection plateforme hôte côté UI (zéro IPC). Pose `platform-macos` sur <html>
// quand l'app tourne dans une fenêtre Tauri sous macOS (barre de titre en surimpression).

/** Vrai uniquement dans la fenêtre Tauri sous macOS (dans un navigateur, la barre native existe). */
export function isMacosWindow(userAgent: string, inTauri: boolean): boolean {
  return inTauri && /Mac OS X|Macintosh/.test(userAgent) && !/iPhone|iPad/.test(userAgent);
}

export function applyPlatformClass(root: HTMLElement, userAgent: string, inTauri: boolean): void {
  root.classList.toggle("platform-macos", isMacosWindow(userAgent, inTauri));
}

// Gestion du matériau d'interface « Liquid Glass » (style Apple macOS / visionOS).
// Désactivé par défaut : aucun coût GPU ni modification visuelle tant que l'utilisateur ne l'active pas.

export const LIQUID_GLASS_KEY = "vk.liquid_glass";

/** Lit la préférence Liquid Glass (désactivée par défaut : strictement `true` requis). */
export function readLiquidGlass(storage: Pick<Storage, "getItem"> | null = safeStorage()): boolean {
  try {
    const raw = storage?.getItem(LIQUID_GLASS_KEY);
    return raw !== null && raw !== undefined && JSON.parse(raw) === true;
  } catch {
    return false;
  }
}

/** Persiste la préférence Liquid Glass. */
export function writeLiquidGlass(enabled: boolean, storage: Pick<Storage, "setItem"> | null = safeStorage()): void {
  try {
    storage?.setItem(LIQUID_GLASS_KEY, JSON.stringify(Boolean(enabled)));
  } catch {
    /* stockage indisponible */
  }
}

/** Applique ou retire l'attribut `data-material="liquid-glass"` sur `<html>`. */
export function applyLiquidGlass(enabled: boolean, root: HTMLElement = document.documentElement): void {
  if (enabled) {
    root.dataset.material = "liquid-glass";
  } else {
    delete root.dataset.material;
  }
}

function safeStorage(): Storage | null {
  try {
    return typeof localStorage !== "undefined" ? localStorage : null;
  } catch {
    return null;
  }
}

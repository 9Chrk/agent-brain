// Replis mémorisés (barre latérale, sections de navigation, panneaux) : logique PURE + un hook.
// Toutes les préférences vivent dans localStorage sous `vk.*` ; stockage indisponible = défaut.
import { useCallback, useState } from "react";

export interface KvStore {
  getItem(k: string): string | null;
  setItem(k: string, v: string): void;
}

const store = (): KvStore | null => {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
};

export function readPref<T>(k: string, d: T, s: KvStore | null = store()): T {
  try {
    const v = s?.getItem(k) ?? null;
    return v === null ? d : (JSON.parse(v) as T);
  } catch {
    return d;
  }
}

export function writePref<T>(k: string, v: T, s: KvStore | null = store()): void {
  try {
    s?.setItem(k, JSON.stringify(v));
  } catch {
    /* stockage plein ou interdit : préférence non mémorisée */
  }
}

/** Préférence React persistée (même API que useState, valeur sérialisable en JSON). */
export function usePref<T>(k: string, d: T): [T, (v: T | ((p: T) => T)) => void] {
  const [v, setV] = useState<T>(() => readPref(k, d));
  const set = useCallback(
    (n: T | ((p: T) => T)) =>
      setV((p) => {
        const next = typeof n === "function" ? (n as (p: T) => T)(p) : n;
        writePref(k, next);
        return next;
      }),
    [k],
  );
  return [v, set];
}

/** Identifiant stable d'un panneau : `id` explicite, sinon titre sans compteur (« En attente (3) »). */
export function panelKey(id: string | undefined, title: string): string {
  const base = (id ?? title)
    .replace(/\s*\(\d+\)\s*$/, "")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
  return `vk.panel.${base || "sans-titre"}`;
}

export interface KeyLike {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

/** ⌘B ou ⌘\ (Ctrl hors macOS) : réduire / déplier la barre latérale. */
export function isSidebarToggle(e: KeyLike): boolean {
  if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return false;
  const k = e.key.toLowerCase();
  return k === "b" || k === "\\";
}

/** Ajoute ou retire `id` d'une liste de sections repliées (sans doublon, ordre conservé). */
export function toggleIn(list: readonly string[], id: string): string[] {
  return list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
}

/**
 * Pages affichées d'une section : toutes si elle est dépliée (ou en barre réduite, où les icônes
 * montrent tout) ; repliée, seule la page courante reste visible — on ne cache jamais où l'on est.
 */
export function visiblePages<P extends { id: string; hidden?: boolean; parent?: string }>(pages: readonly P[], folded: boolean, activeId: string, railMode: boolean): P[] {
  // une page « onglet » (parent) vit sous le titre de son parent, pas dans le menu
  const shown = pages.filter((p) => !p.hidden && !p.parent);
  if (!folded || railMode) return shown;
  return shown.filter((p) => p.id === activeId);
}

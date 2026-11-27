// Outils partagés des surfaces flottantes (modale, inspecteur, liste, info-bulle).
import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";

const FOCUSABLE = 'a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';

export function focusables(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter((el) => !el.hasAttribute("hidden") && el.getAttribute("aria-hidden") !== "true");
}

/**
 * Tant que `active` : le focus entre dans `ref` (sur le conteneur lui-même, `tabIndex={-1}` : le
 * lecteur d'écran annonce le dialogue et aucun bouton ne s'affiche « focalisé » à l'ouverture),
 * Tab / Maj+Tab bouclent à l'intérieur si `trap`, et le focus revient à l'élément d'origine à la fermeture.
 */
export function useFocusScope(ref: RefObject<HTMLElement | null>, active: boolean, trap: boolean): void {
  useEffect(() => {
    if (!active) return;
    const root = ref.current;
    if (!root) return;
    const before = document.activeElement as HTMLElement | null;
    root.focus();
    const onTab = (e: KeyboardEvent) => {
      if (!trap || e.key !== "Tab") return;
      const list = focusables(root);
      if (list.length === 0) {
        e.preventDefault();
        root.focus();
        return;
      }
      const head = list[0];
      const tail = list[list.length - 1];
      const cur = document.activeElement;
      if (e.shiftKey && (cur === head || cur === root)) {
        e.preventDefault();
        tail.focus();
      } else if (!e.shiftKey && cur === tail) {
        e.preventDefault();
        head.focus();
      }
    };
    root.addEventListener("keydown", onTab);
    return () => {
      root.removeEventListener("keydown", onTab);
      if (before && document.contains(before)) before.focus();
    };
  }, [ref, active, trap]);
}

/**
 * Échap ferme la surface du dessus. Les surfaces s'empilent : seule la plus récente
 * (dernière ouverte) réagit, puis elle consomme l'événement.
 */
const stack: number[] = [];
let seq = 0;

export function useEscape(active: boolean, onEscape: () => void): void {
  const cb = useRef(onEscape);
  useLayoutEffect(() => {
    cb.current = onEscape;
  });
  useEffect(() => {
    if (!active) return;
    const id = ++seq;
    stack.push(id);
    const onEsc = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || stack[stack.length - 1] !== id) return;
      e.preventDefault();
      e.stopPropagation();
      cb.current();
    };
    window.addEventListener("keydown", onEsc, true);
    return () => {
      window.removeEventListener("keydown", onEsc, true);
      const i = stack.indexOf(id);
      if (i >= 0) stack.splice(i, 1);
    };
  }, [active]);
}

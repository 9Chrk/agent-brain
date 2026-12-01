import { useEffect, useMemo, useRef, useState } from "react";
import { PAGES, SECTIONS, type ScreenId } from "../nav";
import type { SearchHit } from "../ipc/api";
import { useVk } from "../store";
import { TOUR_UI } from "../features/tour/steps";
import { Icon, type IconName } from "./Icon";

interface Item {
  id: string;
  label: string;
  icon: IconName;
  group: string;
  where?: string;
  run: () => unknown;
}

const IS_MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
const MOD = IS_MAC ? "⌘" : "Ctrl+";

/** Recherche ⌘/Ctrl+K : écrans, actions et recherche rapide de notes en direct. */
export function Palette({
  onClose,
  go,
  liquidGlass = false,
  setLiquidGlass,
}: {
  onClose: () => void;
  go: (s: ScreenId) => void;
  liquidGlass?: boolean;
  setLiquidGlass?: (v: boolean) => void;
}) {
  const { b, globalPaused, refresh, toast, status, startTour } = useVk();
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const [noteHits, setNoteHits] = useState<SearchHit[]>([]);
  const prevFocus = useRef<HTMLElement | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  // Sauvegarde et restaure le focus à la fermeture.
  useEffect(() => {
    prevFocus.current = document.activeElement as HTMLElement | null;
    inputRef.current?.focus();
    return () => {
      prevFocus.current?.focus?.();
    };
  }, []);

  // Recherche de notes en direct (débouncée à 200 ms) dès 2 caractères.
  useEffect(() => {
    const trimmed = q.trim();
    if (!b || trimmed.length < 2) {
      setNoteHits([]);
      return;
    }
    let alive = true;
    const t = setTimeout(() => {
      b.searchNotes(trimmed, undefined, 6)
        .then((hits) => {
          if (alive) setNoteHits(hits);
        })
        .catch(() => {
          if (alive) setNoteHits([]);
        });
    }, 200);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [b, q]);

  const items = useMemo(() => {
    const sectionOf = (id: string) => SECTIONS.find((s) => s.pages.some((p) => p.id === id))?.label ?? "";
    const base: Item[] = [
      ...PAGES.map((p) => ({
        id: `page-${p.id}`,
        label: p.label,
        icon: p.icon,
        group: "Aller à",
        where: [sectionOf(p.id), p.key ? `${MOD}${p.key}` : ""].filter(Boolean).join(" · "),
        run: () => go(p.id),
      })),
      ...(setLiquidGlass
        ? [
            {
              id: "act-liquid-glass",
              label: liquidGlass ? "Désactiver Liquid Glass (Apple)" : "Activer Liquid Glass (Apple)",
              icon: "settings" as IconName,
              group: "Actions",
              where: "Apparence",
              run: () => setLiquidGlass(!liquidGlass),
            },
          ]
        : []),
      {
        id: "act-pause",
        label: globalPaused ? "Reprendre tout" : "Mettre tout en pause",
        icon: globalPaused ? "play" : "pause",
        group: "Actions",
        run: () => b?.setPause({ scope: "global" }, !globalPaused),
      },
      {
        id: "act-undo-1h",
        label: "Annuler les écritures de la dernière heure",
        icon: "history",
        group: "Actions",
        where: "Historique",
        run: async () => {
          const r = await b!.undoHours(1);
          const { undoFeedback } = await import("../features/history/model");
          const fb = undoFeedback(r);
          toast(fb.text, fb.level);
        },
      },
      { id: "act-tour", label: TOUR_UI.restart, icon: "onboarding", group: "Actions", run: startTour },
      { id: "act-refresh", label: "Rafraîchir", icon: "refresh", group: "Actions", run: refresh },
      ...(status?.vaults ?? []).map(([id]) => ({
        id: `vault-garden-${id}`,
        label: `Jardiner le coffre ${id}`,
        icon: "vaults" as IconName,
        group: "Coffres",
        run: async () => toast(`${await b!.garden(id)} fichier(s) mis à jour`, "ok"),
      })),
    ];
    const n = q.trim().toLowerCase();
    const filtered = n ? base.filter((i) => `${i.label} ${i.where ?? ""}`.toLowerCase().includes(n)) : base;
    const notes: Item[] = noteHits.map((h) => ({
      id: `note-${h.vault}-${h.path}`,
      label: h.title || h.path.split("/").pop() || h.path,
      icon: "search",
      group: "Notes",
      where: `${h.vault} · ${h.path}`,
      run: () => {
        b?.openNote(h.vault, h.path)
          .then(() => toast(`Ouverture dans Obsidian : ${h.title || h.path}`, "ok"))
          .catch((e) => toast(String(e), "error"));
      },
    }));
    return [...notes, ...filtered];
  }, [q, b, globalPaused, go, refresh, toast, status, startTour, noteHits, liquidGlass, setLiquidGlass]);

  const activeIdx = Math.min(sel, Math.max(items.length - 1, 0));

  const run = (i: number) => {
    items[i]?.run();
    onClose();
  };

  let lastGroup = "";
  return (
    <div className="palette-backdrop" onClick={onClose}>
      <div
        className="palette"
        role="dialog"
        aria-modal="true"
        aria-label="Palette de commandes et recherche de notes"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          } else if (e.key === "Tab") {
            // Piège le focus dans la palette.
            e.preventDefault();
            inputRef.current?.focus();
          }
        }}
      >
        <div className="palette-input">
          <Icon name="search" size={17} className="glyph" />
          <input
            ref={inputRef}
            role="combobox"
            aria-expanded="true"
            aria-controls="pal-list"
            aria-autocomplete="list"
            placeholder="Chercher une note, aller à un écran, lancer une action…"
            value={q}
            aria-activedescendant={items.length > 0 ? `pal-${activeIdx}` : undefined}
            onChange={(e) => {
              setQ(e.target.value);
              setSel(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setSel((s) => Math.min(s + 1, items.length - 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setSel((s) => Math.max(s - 1, 0));
              } else if (e.key === "Enter" && items.length > 0) {
                e.preventDefault();
                run(activeIdx);
              }
            }}
          />
          <span className="kbd">esc</span>
        </div>
        <ul id="pal-list" role="listbox">
          {items.map((it, i) => {
            const head = it.group !== lastGroup ? it.group : null;
            lastGroup = it.group;
            return [
              head && (
                <li key={`g-${head}`} className="group" role="presentation">
                  {head}
                </li>
              ),
              <li
                key={it.id}
                id={`pal-${i}`}
                role="option"
                aria-selected={i === activeIdx}
                className={`item ${i === activeIdx ? "sel" : ""}`}
                onMouseEnter={() => setSel(i)}
                onClick={() => run(i)}
              >
                <Icon name={it.icon} size={16} className="glyph" />
                {it.label}
                {it.where && <span className="where">{it.where}</span>}
              </li>,
            ];
          })}
          {items.length === 0 && <li className="item muted">Aucun résultat</li>}
        </ul>
      </div>
    </div>
  );
}

import { useMemo, useState } from "react";
import { PAGES, SECTIONS, type ScreenId } from "../nav";
import { useVk } from "../store";
import { TOUR_UI } from "../features/tour/steps";
import { Icon, type IconName } from "./Icon";

interface Item {
  label: string;
  icon: IconName;
  group: string;
  where?: string;
  run: () => unknown;
}

/** Recherche ⌘/Ctrl+K : écrans (groupés par section) et actions. Tout est faisable au clavier. */
export function Palette({ onClose, go }: { onClose: () => void; go: (s: ScreenId) => void }) {
  const { b, globalPaused, refresh, toast, status, startTour } = useVk();
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const items = useMemo(() => {
    const sectionOf = (id: string) => SECTIONS.find((s) => s.pages.some((p) => p.id === id))?.label ?? "";
    const base: Item[] = [
      ...PAGES.map((p) => ({ label: p.label, icon: p.icon, group: "Aller à", where: [sectionOf(p.id), p.key ? `⌘${p.key}` : ""].filter(Boolean).join(" · "), run: () => go(p.id) })),
      { label: globalPaused ? "Reprendre tout" : "Mettre tout en pause", icon: globalPaused ? "play" : "pause", group: "Actions", where: "⌘⇧P", run: () => b?.setPause({ scope: "global" }, !globalPaused) },
      { label: "Annuler les écritures de la dernière heure", icon: "history", group: "Actions", where: "Historique", run: async () => toast(`${(await b!.undoHours(1))[0]} écriture(s) annulée(s)`, "ok") },
      { label: TOUR_UI.restart, icon: "onboarding", group: "Actions", run: startTour },
      { label: "Rafraîchir", icon: "refresh", group: "Actions", run: refresh },
      ...(status?.vaults ?? []).map(([id]) => ({ label: `Jardiner le coffre ${id}`, icon: "vaults" as IconName, group: "Coffres", run: async () => toast(`${await b!.garden(id)} fichier(s) mis à jour`, "ok") })),
    ];
    const n = q.trim().toLowerCase();
    return n ? base.filter((i) => `${i.label} ${i.where ?? ""}`.toLowerCase().includes(n)) : base;
  }, [q, b, globalPaused, go, refresh, toast, status, startTour]);

  const run = (i: number) => {
    items[i]?.run();
    onClose();
  };

  let lastGroup = "";
  return (
    <div className="palette-backdrop" onClick={onClose}>
      <div className="palette" role="dialog" aria-label="Palette de commandes" onClick={(e) => e.stopPropagation()}>
        <div className="palette-input">
          <Icon name="search" size={17} className="glyph" />
          <input
            autoFocus
            placeholder="Aller à un écran, lancer une action…"
            value={q}
            aria-activedescendant={`pal-${sel}`}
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
              } else if (e.key === "Enter") run(sel);
            }}
          />
          <span className="kbd">esc</span>
        </div>
        <ul role="listbox">
          {items.map((it, i) => {
            const head = it.group !== lastGroup ? it.group : null;
            lastGroup = it.group;
            return [
              head && (
                <li key={`g-${head}`} className="group" role="presentation">
                  {head}
                </li>
              ),
              <li key={it.label} id={`pal-${i}`} role="option" aria-selected={i === sel} className={`item ${i === sel ? "sel" : ""}`} onMouseEnter={() => setSel(i)} onClick={() => run(i)}>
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

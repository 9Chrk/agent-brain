import { useMemo, useState } from "react";
import { SCREENS, type ScreenId } from "../App";
import { useVk } from "../store";

/** Palette de commandes ⌘/Ctrl+K : tout est faisable au clavier. */
export function Palette({ onClose, go }: { onClose: () => void; go: (s: ScreenId) => void }) {
  const { b, globalPaused, refresh, toast, status } = useVk();
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const items = useMemo(() => {
    const base: { label: string; run: () => unknown }[] = [
      ...SCREENS.map((s) => ({ label: `Aller à : ${s.label}`, run: () => go(s.id) })),
      { label: globalPaused ? "Reprendre tout" : "Mettre tout en pause", run: () => b?.setPause({ scope: "global" }, !globalPaused) },
      { label: "Annuler les écritures de la dernière heure", run: async () => toast(`${(await b!.undoHours(1))[0]} écriture(s) annulée(s)`, "ok") },
      { label: "Rafraîchir", run: refresh },
      ...(status?.vaults ?? []).map(([id]) => ({ label: `Jardiner le coffre ${id}`, run: async () => toast(`${await b!.garden(id)} fichier(s) mis à jour`, "ok") })),
    ];
    const n = q.trim().toLowerCase();
    return n ? base.filter((i) => i.label.toLowerCase().includes(n)) : base;
  }, [q, b, globalPaused, go, refresh, toast, status]);

  const run = (i: number) => {
    items[i]?.run();
    onClose();
  };

  return (
    <div className="palette-backdrop" onClick={onClose}>
      <div className="palette" role="dialog" aria-label="Palette de commandes" onClick={(e) => e.stopPropagation()}>
        <input
          autoFocus
          placeholder="Tape une commande…"
          value={q}
          onChange={(e) => {
            setQ(e.target.value);
            setSel(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setSel((s) => Math.min(s + 1, items.length - 1));
            else if (e.key === "ArrowUp") setSel((s) => Math.max(s - 1, 0));
            else if (e.key === "Enter") run(sel);
          }}
        />
        <ul role="listbox">
          {items.map((it, i) => (
            <li key={it.label} role="option" aria-selected={i === sel} className={i === sel ? "sel" : ""} onMouseEnter={() => setSel(i)} onClick={() => run(i)}>
              {it.label}
            </li>
          ))}
          {items.length === 0 && <li className="muted">Aucune commande</li>}
        </ul>
      </div>
    </div>
  );
}

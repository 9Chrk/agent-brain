import { useEffect, useState } from "react";
import type { VaultScan } from "../../ipc/api";
import { useVk } from "../../store";
import { Pre } from "../../components/ui";
import { schemaLines, showVaultList, verdict } from "./vaultScan";

/** Sous le champ « chemin du coffre » : analyse (lecture seule) du dossier + choix d'un coffre si plusieurs. */
export function VaultPicker({ value, onPick }: { value: string; onPick: (path: string) => void }) {
  const { b } = useVk();
  const [res, setRes] = useState<{ typed: string; scan: VaultScan } | null>(null);
  const [parent, setParent] = useState<{ typed: string; scan: VaultScan } | null>(null);

  useEffect(() => {
    const typed = value.trim();
    if (!typed || !b) {
      setRes(null);
      return;
    }
    let live = true;
    const t = setTimeout(() => {
      b.scanVaultPath(typed)
        .then((s) => {
          if (!live) return;
          if (s.kind === "parent") setParent({ typed, scan: s });
          setRes({ typed, scan: s });
        })
        .catch(
          () =>
            live &&
            setRes({ typed, scan: { path: typed, kind: "invalid", vaults: [], truncated: false, message: "Analyse impossible pour le moment." } }),
        );
    }, 300);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [b, value]);

  // Tant que la saisie est le dossier parent (ou un de ses coffres), on garde la liste pour pouvoir changer d'avis.
  const list = showVaultList(parent, value) ? parent : null;
  // Pas de verdict périmé : on n'affiche que l'analyse de la saisie actuelle.
  const scan = res && res.typed === value.trim() ? res.scan : null;
  const shown = list ? list.scan : scan;
  if (!shown) return null;
  const v = verdict(shown);
  const lines = schemaLines(shown);

  return (
    <section className={`panel onb-vp ${v.tone}`} aria-live="polite" aria-label="Analyse du dossier">
      <p className="onb-vp-title">
        <span aria-hidden="true">{v.tone === "ok" ? "✓" : v.tone === "warn" ? "!" : v.tone === "error" ? "✕" : "·"} </span>
        {v.title}
      </p>
      <p className="hint">{v.detail}</p>
      {list && (
        <fieldset className="onb-vp-list">
          <legend className="hint">Coffres trouvés</legend>
          {list.scan.vaults.map((f) => (
            <label key={f.path} className={`onb-vp-row${value.trim() === f.path ? " on" : ""}`}>
              <input type="radio" name="vault-pick" checked={value.trim() === f.path} onChange={() => onPick(f.path)} />
              <span className="onb-vp-name">{f.name}</span>
              <span className="hint">{f.notes_estimate == null ? "" : `${f.notes_estimate} note${f.notes_estimate > 1 ? "s" : ""}`}</span>
            </label>
          ))}
        </fieldset>
      )}
      {lines.length > 0 && <Pre className="pre onb-vp-tree" text={lines.join("\n")} />}
    </section>
  );
}

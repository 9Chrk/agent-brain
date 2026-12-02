import { useCallback, useEffect, useState } from "react";
import type { PresetDiff, PresetInfo } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, LoadingBlock, Panel } from "../../components/ui";
import { canAdd, countLabel, keptLabel, previewHeadline, resultHeadline, ruleLine } from "./presetsModel";

/**
 * Règles préfaites par usage : on voit ce qu'un preset ajoute, puis on confirme.
 * L'ajout ne remplace rien (dossiers et règles déjà là restent) et peut être refait sans doublon.
 */
export function Presets({ dirty, profileRev = 0, onApplied }: { dirty: boolean; profileRev?: number; onApplied: () => void }) {
  const { b, toast, presets: cachedPresets, setCachedPresets } = useVk();
  const [list, setList] = useState<PresetInfo[] | null>(() => cachedPresets ?? null);
  const [open, setOpen] = useState<{ id: string; diff: PresetDiff } | null>(null);
  const [done, setDone] = useState<Record<string, PresetDiff>>({});
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(
    () =>
      b
        ?.listPresets()
        .then((ps) => {
          setList(ps);
          setCachedPresets?.(ps);
        })
        .catch((er) => toast(String(er), "error")),
    [b, toast, setCachedPresets],
  );
  useEffect(() => {
    setOpen(null);
    void refresh();
  }, [refresh, profileRev]);

  const preview = (id: string) =>
    b!
      .previewPreset(id)
      .then((diff) => setOpen({ id, diff }))
      .catch((er) => toast(String(er), "error"));

  const confirm = async (id: string) => {
    setBusy(true);
    try {
      const diff = await b!.applyPreset(id);
      setDone((d) => ({ ...d, [id]: diff }));
      setOpen(null);
      toast(`« ${diff.name} » ajouté`, "ok");
      onApplied();
      await refresh();
    } catch (er) {
      toast(String(er), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel title="Règles préfaites" help="preset" tour="presets" actions={<span className="hint">{dirty ? "Enregistre tes changements avant d'en ajouter" : "ajout sans rien écraser"}</span>}>
      {list === null ? (
        <LoadingBlock label="Chargement des règles préfaites…" rows={2} />
      ) : list.length === 0 ? (
        <Empty kind="presets" />
      ) : (
        <div className="cards stagger">
          {list.map((p) => {
            const isOpen = open?.id === p.id;
            const result = done[p.id];
            return (
              <article key={p.id} className="card preset">
                <header>
                  <b>{p.name}</b>
                  <span className="spacer" />
                  {p.applied && <span className="tag tag-ok">ajouté</span>}
                </header>
                <p>{p.summary}</p>
                <span className="hint">
                  Pour : {p.audience} · {countLabel(p)}
                </span>
                {isOpen && (
                  <div className="preset-preview" role="group" aria-label={`Aperçu de ${p.name}`}>
                    <p className="hint">{previewHeadline(open.diff)}</p>
                    {open.diff.added_folders.length > 0 && (
                      <ul>
                        {open.diff.added_folders.map((f) => (
                          <li key={f}>
                            <span className="k">dossier</span> {f}
                          </li>
                        ))}
                      </ul>
                    )}
                    {open.diff.added_rules.length > 0 && (
                      <ul>
                        {open.diff.added_rules.map((r) => (
                          <li key={r.pattern}>
                            <span className="k">règle</span> <code>{ruleLine(r)}</code>
                          </li>
                        ))}
                      </ul>
                    )}
                    {keptLabel(open.diff) && <p className="hint">Déjà chez toi, laissé tel quel : {keptLabel(open.diff)}.</p>}
                  </div>
                )}
                {!isOpen && result && <p className="hint preset-done">✓ {resultHeadline(result)}</p>}
                <footer className="row">
                  {isOpen ? (
                    <>
                      <button className="btn btn-sm btn-primary" onClick={() => confirm(p.id)} disabled={busy || dirty || open.diff.added_folders.length + open.diff.added_rules.length === 0}>
                        Confirmer l'ajout
                      </button>
                      <button className="btn btn-sm btn-ghost" onClick={() => setOpen(null)} disabled={busy}>
                        Annuler
                      </button>
                    </>
                  ) : (
                    <button className="btn btn-sm" onClick={() => preview(p.id)} disabled={!canAdd(p, dirty)} aria-label={`Ajouter ${p.name}`}>
                      {p.applied ? "Déjà ajouté" : "Ajouter"}
                    </button>
                  )}
                </footer>
              </article>
            );
          })}
        </div>
      )}
    </Panel>
  );
}

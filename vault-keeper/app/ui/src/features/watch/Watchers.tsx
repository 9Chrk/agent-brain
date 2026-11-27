import { useEffect, useState } from "react";
import type { ScreenProps } from "../../nav";
import type { ProfileJson, WatcherCfg } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, Panel } from "../../components/ui";
import { Help } from "../../components/Help";

/** Dossiers suivis : chemin, coffre, pipeline, sensibilité, politique, filtres, pause. */
export function Watchers({ go }: ScreenProps) {
  const { b, status, toast, refresh } = useVk();
  const [p, setP] = useState<ProfileJson | null>(null);
  useEffect(() => {
    b?.profileJson().then(setP);
  }, [b]);
  if (!p) return null;

  const save = async (next: ProfileJson, msg: string) => {
    try {
      await b!.saveProfileJson(next);
      setP(next);
      toast(msg, "ok");
      refresh();
    } catch (e) {
      toast(String(e), "error");
    }
  };
  const update = (i: number, w: Partial<WatcherCfg>) => setP({ ...p, watchers: p.watchers.map((x, k) => (k === i ? { ...x, ...w } : x)) });
  const sourcePaused = (id: string) => status?.paused.some((s) => s.scope === "source" && s.id === id);

  return (
    <Panel
      plain
      title="Surveillés"
      help="dossier-suivi"
      actions={
        <>
          <button
            className="btn btn-sm"
            onClick={() =>
              setP({
                ...p,
                watchers: [...p.watchers, { id: `w${p.watchers.length + 1}`, path: "", vault: p.vaults[0]?.id ?? "", pipeline: "ingest-default", include: ["*"], exclude: [".*", "*.tmp"], paused: false }],
              })
            }
          >
            + Ajouter
          </button>
          <button className="btn btn-sm btn-primary" onClick={() => save(p, "Watchers enregistrés (redémarrage des watchers)")}>
            Enregistrer
          </button>
        </>
      }
    >
      {p.watchers.length === 0 && <Empty kind="watch" go={go} />}
      {p.watchers.map((w, i) => (
        <fieldset key={i} className="form watcher">
          <legend>
            {w.id} {sourcePaused(w.id) && <span className="tag tag-paused">en pause</span>}
          </legend>
          <label>
            Dossier <input value={w.path} onChange={(e) => update(i, { path: e.target.value })} placeholder="~/Documents/Cours" />
          </label>
          <label>
            Coffre
            <select value={w.vault} onChange={(e) => update(i, { vault: e.target.value })}>
              {p.vaults.map((v) => (
                <option key={v.id}>{v.id}</option>
              ))}
            </select>
          </label>
          <label>
            Pipeline <input value={w.pipeline} onChange={(e) => update(i, { pipeline: e.target.value })} />
          </label>
          <label>
            <span>
              Sensibilité <Help term="sensibilite" />
            </span>
            <select value={w.sensitivity ?? ""} onChange={(e) => update(i, { sensitivity: (e.target.value || undefined) as WatcherCfg["sensitivity"] })}>
              <option value="">(celle du coffre)</option>
              <option value="public">publique</option>
              <option value="private">privée</option>
              <option value="secret">secrète (local uniquement)</option>
            </select>
          </label>
          <label>
            Politique
            <select value={w.policy ?? ""} onChange={(e) => update(i, { policy: (e.target.value || undefined) as WatcherCfg["policy"] })}>
              <option value="">(celle du coffre)</option>
              <option value="review">tout valider</option>
              <option value="auto">auto si confiance haute</option>
              <option value="never_llm">règles seulement</option>
            </select>
          </label>
          <label>
            Inclure <input value={w.include.join(", ")} onChange={(e) => update(i, { include: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })} />
          </label>
          <label>
            Exclure <input value={w.exclude.join(", ")} onChange={(e) => update(i, { exclude: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })} />
          </label>
          <div className="row">
            <button type="button" className="btn btn-sm" onClick={() => b!.setPause({ scope: "source", id: w.id }, !sourcePaused(w.id)).then(refresh)}>
              {sourcePaused(w.id) ? "▶ Reprendre" : "⏸ Pause"}
            </button>
            <button type="button" className="btn btn-sm btn-danger" onClick={() => setP({ ...p, watchers: p.watchers.filter((_, k) => k !== i) })}>
              Retirer
            </button>
          </div>
        </fieldset>
      ))}
    </Panel>
  );
}

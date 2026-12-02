import { useEffect, useState } from "react";
import type { ScreenProps } from "../../nav";
import type { ProfileJson, WatcherCfg } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, LoadingBlock, Panel } from "../../components/ui";
import { Help } from "../../components/Help";

type GlobField = "include" | "exclude";
type GlobDrafts = Record<string, Partial<Record<GlobField, string>>>;

function nextWatcherId(watchers: WatcherCfg[]): string {
  const used = new Set(watchers.map((w) => w.id));
  let n = 1;
  while (used.has(`w${n}`)) n++;
  return `w${n}`;
}

function parseGlobs(raw: string): string[] {
  return raw
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
}

/** Dossiers suivis : chemin, coffre, pipeline, sensibilité, politique, filtres, pause. */
export function Watchers({ go }: ScreenProps) {
  const { b, status, toast, refresh, profile: cachedProfile, setCachedProfile } = useVk();
  const [p, setP] = useState<ProfileJson | null>(() => cachedProfile ?? null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<GlobDrafts>({});

  useEffect(() => {
    if (!b) return;
    let cancelled = false;
    setLoadError(null);
    b.profileJson()
      .then((prof) => {
        if (cancelled) return;
        setCachedProfile?.(prof);
        setP(prof);
      })
      .catch((e) => {
        if (cancelled) return;
        setLoadError(String(e));
        toast(String(e), "error");
      });
    return () => {
      cancelled = true;
    };
  }, [b, toast, setCachedProfile]);

  if (loadError && !p) {
    return (
      <Panel plain title="Surveillés" help="dossier-suivi">
        <div className="callout warn" role="alert">
          Impossible de charger les dossiers suivis : {loadError}
        </div>
      </Panel>
    );
  }
  if (!p) {
    return (
      <Panel plain title="Surveillés" help="dossier-suivi">
        <LoadingBlock label="Chargement des dossiers suivis…" rows={2} />
      </Panel>
    );
  }

  const materialize = (prof: ProfileJson): ProfileJson => ({
    ...prof,
    watchers: prof.watchers.map((w) => {
      const d = drafts[w.id];
      if (!d) return w;
      return {
        ...w,
        include: d.include !== undefined ? parseGlobs(d.include) : w.include,
        exclude: d.exclude !== undefined ? parseGlobs(d.exclude) : w.exclude,
      };
    }),
  });

  const save = async (next: ProfileJson, msg: string) => {
    const resolved = materialize(next);
    try {
      await b!.saveProfileJson(resolved);
      setCachedProfile?.(resolved);
      setP(resolved);
      setDrafts({});
      toast(msg, "ok");
      refresh();
    } catch (e) {
      toast(String(e), "error");
    }
  };
  const update = (i: number, w: Partial<WatcherCfg>) => setP({ ...p, watchers: p.watchers.map((x, k) => (k === i ? { ...x, ...w } : x)) });
  const setGlobDraft = (i: number, id: string, field: GlobField, raw: string) => {
    setDrafts((cur) => ({ ...cur, [id]: { ...cur[id], [field]: raw } }));
    update(i, { [field]: parseGlobs(raw) });
  };
  const flushGlobDraft = (i: number, id: string, field: GlobField, raw: string) => {
    update(i, { [field]: parseGlobs(raw) });
    setDrafts((cur) => {
      const entry = cur[id];
      if (!entry || entry[field] === undefined) return cur;
      const nextEntry = { ...entry };
      delete nextEntry[field];
      const next = { ...cur };
      if (nextEntry.include === undefined && nextEntry.exclude === undefined) {
        delete next[id];
      } else {
        next[id] = nextEntry;
      }
      return next;
    });
  };
  const removeWatcher = (i: number, id: string) => {
    setP({ ...p, watchers: p.watchers.filter((_, k) => k !== i) });
    setDrafts((cur) => {
      if (!(id in cur)) return cur;
      const next = { ...cur };
      delete next[id];
      return next;
    });
  };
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
                watchers: [
                  ...p.watchers,
                  {
                    id: nextWatcherId(p.watchers),
                    path: "",
                    vault: p.vaults[0]?.id ?? "",
                    pipeline: "ingest-default",
                    include: ["*"],
                    exclude: [".*", "*.tmp"],
                    paused: false,
                  },
                ],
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
        <fieldset key={w.id} className="form watcher">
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
            Inclure{" "}
            <input
              value={drafts[w.id]?.include ?? w.include.join(", ")}
              onChange={(e) => setGlobDraft(i, w.id, "include", e.target.value)}
              onBlur={(e) => flushGlobDraft(i, w.id, "include", e.target.value)}
            />
          </label>
          <label>
            Exclure{" "}
            <input
              value={drafts[w.id]?.exclude ?? w.exclude.join(", ")}
              onChange={(e) => setGlobDraft(i, w.id, "exclude", e.target.value)}
              onBlur={(e) => flushGlobDraft(i, w.id, "exclude", e.target.value)}
            />
          </label>
          <div className="row">
            <button
              type="button"
              className="btn btn-sm"
              onClick={() =>
                b!
                  .setPause({ scope: "source", id: w.id }, !sourcePaused(w.id))
                  .then(refresh)
                  .catch((e) => toast(String(e), "error"))
              }
            >
              {sourcePaused(w.id) ? "▶ Reprendre" : "⏸ Pause"}
            </button>
            <button type="button" className="btn btn-sm btn-danger" onClick={() => removeWatcher(i, w.id)}>
              Retirer
            </button>
          </div>
        </fieldset>
      ))}
    </Panel>
  );
}

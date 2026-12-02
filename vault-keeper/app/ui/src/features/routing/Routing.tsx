import { useEffect, useRef, useState } from "react";
import { fmtCost, fmtTokens, type LlmRouteJson, type ProfileJson, type RouteDecision, type RouteExplanation } from "../../ipc/api";
import type { ScreenProps } from "../../nav";
import { useVk } from "../../store";
import { Empty, LoadingBlock, Panel } from "../../components/ui";
import { fxRipple } from "../../ascii/bus";
import { Destinations } from "./Destinations";
import { Presets } from "./Presets";
import { describeDecision, describeWhen } from "./model";
import "./routing.css";

const KINDS = ["", "cours", "code", "article", "notes", "transcript", "journal", "admin", "recette", "autre"];
const ACTIONS = ["", "create", "enrich", "split", "merge", "tag_link", "journal", "tasks"];
const ACTION_LABEL: Record<string, string> = { create: "créer une note", enrich: "enrichir", split: "découper + MOC", merge: "fusionner", tag_link: "tagger / lier", journal: "journal du jour", tasks: "extraire les tâches" };

/**
 * Aiguillage (ex-« Règles » + routes LLM) : UN simulateur répond à « où va ce fichier et qui le traite ? »,
 * puis deux onglets éditent les deux tables qui le décident. Un seul bouton Enregistrer.
 */
export function Routing({ go }: ScreenProps) {
  const { b, toast, profile: cachedProfile, setCachedProfile } = useVk();
  const [p, setP] = useState<ProfileJson | null>(() => cachedProfile ?? null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const dirtyRef = useRef(false);
  dirtyRef.current = dirty;
  const [profileRev, setProfileRev] = useState(0);
  const [tab, setTab] = useState<"dest" | "models">("dest");
  const [name, setName] = useState("");
  const [content, setContent] = useState("");
  const [sim, setSim] = useState<{ dest: RouteDecision; llm: RouteExplanation } | null>(null);
  const [run, setRun] = useState(0);

  useEffect(() => {
    if (!b) return;
    let cancelled = false;
    setLoadError(null);
    b.profileJson()
      .then((prof) => {
        if (cancelled) return;
        setCachedProfile?.(prof);
        if (!dirtyRef.current) setP(prof);
      })
      .catch((er) => {
        if (cancelled) return;
        setLoadError(String(er));
        toast(String(er), "error");
      });
    return () => {
      cancelled = true;
    };
  }, [b, toast, setCachedProfile]);

  const edit = (np: ProfileJson) => {
    setP(np);
    setDirty(true);
  };

  const simulate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!b) return;
    try {
      const [dest, llm] = await Promise.all([b.routeTest(name, content), b.explainRoute(name, content)]);
      setSim({ dest, llm });
      setRun((r) => r + 1);
      const r = (e.target as HTMLElement).getBoundingClientRect();
      fxRipple("click", r.right - 40, r.top + 20);
    } catch (er) {
      toast(String(er), "error");
    }
  };

  const save = () => {
    if (!b || !p) return;
    return b
      .saveProfileJson(p)
      .then(() => {
        setCachedProfile?.(p);
        setDirty(false);
        setProfileRev((n) => n + 1);
        toast("Aiguillage enregistré", "ok");
      })
      .catch((er) => toast(String(er), "error"));
  };

  const d = sim && describeDecision(sim.dest);
  return (
    <div className="stack stagger">
      <Panel
        title={tab === "dest" ? "Destinations" : "Modèles"}
        help="routage"
        actions={
          <>
            <div className="segmented" role="group" aria-label="Table à éditer">
              <button aria-pressed={tab === "dest"} onClick={() => setTab("dest")}>
                Où ranger
              </button>
              <button aria-pressed={tab === "models"} onClick={() => setTab("models")}>
                Quel modèle
              </button>
            </div>
            <button className="btn btn-sm btn-primary" onClick={save} disabled={!p || !dirty}>
              {dirty ? "Enregistrer" : "Enregistré"}
            </button>
          </>
        }
      >
        <div key={tab} className="tab-body">
          {loadError && !p ? (
            <div className="callout warn" role="alert">
              Impossible de charger le profil : {loadError}
            </div>
          ) : !p ? (
            <LoadingBlock label="Chargement des règles d'aiguillage…" rows={3} />
          ) : tab === "dest" ? (
            <Destinations p={p} setP={edit} go={go} />
          ) : (
            <ModelRoutes p={p} setP={edit} go={go} />
          )}
        </div>
      </Panel>
      <Presets
        dirty={dirty}
        profileRev={profileRev}
        onApplied={() => {
          void b?.profileJson().then((prof) => {
            setCachedProfile?.(prof);
            setP(prof);
          }).catch((er) => toast(String(er), "error"));
        }}
      />
      <Panel title="Tester un fichier" id="simulateur" actions={<span className="hint">sans appel au modèle, sans réseau</span>}>
        <form className="sim-form" onSubmit={simulate}>
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="cours-algebre-ch3.pdf" aria-label="Nom de fichier" required />
          <textarea value={content} onChange={(e) => setContent(e.target.value)} placeholder="Début du contenu (optionnel, améliore le classement)" aria-label="Contenu" rows={2} />
          <button className="btn btn-primary">Simuler ↵</button>
        </form>
        {sim && d && (
          <ol className="chain" key={run} aria-label="Parcours du fichier">
            <li>
              <span className="k">Fichier</span>
              <b>{name}</b>
            </li>
            <li>
              <span className="k">Classé</span>
              <b>{sim.llm.classification.kind}</b>
              <span className="m">
                {sim.llm.classification.lang} · {sim.llm.classification.sensitivity} · {sim.llm.classification.length}
                {sim.llm.classification.has_code ? " · code" : ""}
                {sim.llm.classification.has_math ? " · maths" : ""}
              </span>
            </li>
            <li className={d.tone}>
              <span className="k">Destination</span>
              <b>{d.title}</b>
              <span className="m">{d.detail}</span>
            </li>
            <li>
              <span className="k">Modèle</span>
              <b>
                {sim.llm.provider}
                {sim.llm.model ? ` / ${sim.llm.model}` : ""}
              </b>
              <span className="m">{sim.llm.route ? `route « ${sim.llm.route} »` : "aucune route : choix par défaut"}{sim.llm.reviewer ? ` · relu par ${sim.llm.reviewer}` : ""}</span>
            </li>
            <li>
              <span className="k">Action</span>
              <b>{ACTION_LABEL[sim.llm.action] ?? sim.llm.action}</b>
            </li>
            <li>
              <span className="k">Estimation</span>
              <b>{fmtCost(sim.llm.est_cost_usd)}</b>
              <span className="m">
                ≈ {fmtTokens(sim.llm.est_input_tokens)} + {fmtTokens(sim.llm.est_output_tokens)} tok
              </span>
            </li>
          </ol>
        )}
        {sim?.llm.notes.length ? <p className="hint">{sim.llm.notes.join(" · ")}</p> : null}
      </Panel>
    </div>
  );
}

const ROUTE_PAGE_SIZE = 25;

/** Routes LLM par contenu (`[[llm.routes]]`, la première qui correspond gagne). */
function ModelRoutes({ p, setP, go }: { p: ProfileJson; setP: (p: ProfileJson) => void; go: (page: string) => void }) {
  const routes = p.llm.routes ?? [];
  const [hydrated, setHydrated] = useState(() => routes.length <= ROUTE_PAGE_SIZE);
  const [visibleCount, setVisibleCount] = useState(ROUTE_PAGE_SIZE);
  useEffect(() => {
    if (hydrated) return;
    const id = requestAnimationFrame(() => setHydrated(true));
    return () => cancelAnimationFrame(id);
  }, [hydrated]);
  const set = (rs: LlmRouteJson[]) => setP({ ...p, llm: { ...p.llm, routes: rs } });
  const upd = (i: number, r: Partial<LlmRouteJson>) => set(routes.map((x, k) => (k === i ? { ...x, ...r } : x)));
  const providers = p.providers.map((x) => x.id);
  const one = (v: string | string[] | undefined) => (Array.isArray(v) ? v[0] : v) ?? "";
  const shown = hydrated ? routes.slice(0, visibleCount) : [];
  const remaining = routes.length - shown.length;

  return (
    <>
      <div className="row tab-actions">
        <span className="hint">Le document est d'abord classé (type, langue, sensibilité…), puis la première route qui correspond choisit le modèle.</span>
        <span className="spacer" />
        <button
          className="btn btn-sm"
          onClick={() => {
            setHydrated(true);
            setVisibleCount((n) => Math.max(n, routes.length + 1));
            set([...routes, { name: `route-${routes.length + 1}`, when: {}, provider: providers[0] ?? "" }]);
          }}
          disabled={providers.length === 0}
        >
          + Route
        </button>
      </div>
      {!hydrated ? (
        <LoadingBlock label={`Préparation des ${routes.length} routes…`} rows={3} />
      ) : (
        <>
          <table className="table rules-table">
            <thead>
              <tr>
                <th>Nom</th>
                <th>Quand</th>
                <th>Type</th>
                <th>Modèle</th>
                <th>Action</th>
                <th>Relecture</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {shown.map((r, i) => (
                <tr key={i}>
                  <td>
                    <input value={r.name} onChange={(e) => upd(i, { name: e.target.value })} aria-label="Nom de la route" />
                  </td>
                  <td className="when">{describeWhen(r.when)}</td>
                  <td>
                    <select value={one(r.when.kind)} onChange={(e) => upd(i, { when: { ...r.when, kind: e.target.value || undefined } })} aria-label="Type de document">
                      {KINDS.map((k) => (
                        <option key={k} value={k}>
                          {k || "tous"}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td className="row">
                    <select value={r.provider} onChange={(e) => upd(i, { provider: e.target.value })} aria-label="Fournisseur">
                      {providers.map((x) => (
                        <option key={x}>{x}</option>
                      ))}
                    </select>
                    <input value={r.model ?? ""} onChange={(e) => upd(i, { model: e.target.value || undefined })} placeholder="modèle (défaut)" aria-label="Modèle" size={12} />
                  </td>
                  <td>
                    <select value={r.action ?? ""} onChange={(e) => upd(i, { action: e.target.value || undefined })} aria-label="Action">
                      {ACTIONS.map((a) => (
                        <option key={a} value={a}>
                          {a ? ACTION_LABEL[a] : "par défaut"}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <select
                      value={r.review?.provider ?? ""}
                      onChange={(e) =>
                        upd(i, {
                          review: e.target.value
                            ? { ...r.review, provider: e.target.value, mode: r.review?.mode ?? "review" }
                            : undefined,
                        })
                      }
                      aria-label="Relecteur"
                    >
                      <option value="">aucune</option>
                      {providers.map((x) => (
                        <option key={x}>{x}</option>
                      ))}
                    </select>
                  </td>
                  <td className="row">
                    <button className="btn btn-sm" onClick={() => set(i > 0 ? [...routes.slice(0, i - 1), r, routes[i - 1], ...routes.slice(i + 1)] : routes)} aria-label="Monter">
                      ↑
                    </button>
                    <button className="btn btn-sm btn-danger" onClick={() => set(routes.filter((_, k) => k !== i))} aria-label="Supprimer">
                      ✕
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {routes.length === 0 && <Empty kind="routes" go={go} />}
          {remaining > 0 && (
            <div className="row rules-more">
              <span className="hint">
                {shown.length} sur {routes.length} routes affichées
              </span>
              <span className="spacer" />
              <button type="button" className="btn btn-sm" onClick={() => setVisibleCount((n) => n + ROUTE_PAGE_SIZE)}>
                Afficher {Math.min(ROUTE_PAGE_SIZE, remaining)} de plus
              </button>
              <button type="button" className="btn btn-sm btn-ghost" onClick={() => setVisibleCount(routes.length)}>
                Tout afficher ({routes.length})
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}

import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import type { LintReport, LlmPolicy, ProfileJson, VaultCandidate, VaultCfg, VaultDetection, VaultHealth } from "../../ipc/api";
import type { ScreenProps } from "../../nav";
import { useVk } from "../../store";
import {
  LLM_POLICY_LABEL,
  POLICY_LABEL,
  ROLE_HELP,
  ROLE_LABEL,
  SENS_HELP,
  SENS_LABEL,
  TASKS,
  TASK_LABEL,
  candidatesOf,
  defaultVaultId,
  detectionTitle,
  idError,
  parseFields,
  patchVault,
  refsOf,
  rolesOf,
  setRole,
  summary,
  type Role,
} from "./model";
import "./vaults.css";

type Edit = (f: (p: ProfileJson) => ProfileJson) => void;

/**
 * Coffres : N coffres indépendants, une carte = une config. Chaque carte montre aussi
 * ce qui y mène (sources suivies, règles, capture des agents). Le mot « coffre »
 * n'apparaît qu'une fois, dans le bandeau.
 */
export function Vaults({ go }: ScreenProps) {
  const { b, toast, refresh } = useVk();
  const [p, setP] = useState<ProfileJson | null>(null);
  const [saved, setSaved] = useState("");
  const [health, setHealth] = useState<Record<string, VaultHealth>>({});
  const [adding, setAdding] = useState(false);

  const load = useCallback(async () => {
    if (!b) return;
    const [prof, h] = await Promise.all([b.profileJson(), b.vaultsHealth()]);
    setP(prof);
    setSaved(JSON.stringify(prof));
    setHealth(Object.fromEntries(h.map((x) => [x.id, x])));
  }, [b]);
  useEffect(() => {
    load().catch((e) => toast(String(e), "error"));
  }, [load, toast]);

  const dirty = useMemo(() => p !== null && JSON.stringify(p) !== saved, [p, saved]);
  if (!p || !b) return null;

  const edit: Edit = (f) => setP((cur) => (cur ? f(cur) : cur));
  const save = () =>
    b
      .saveProfileJson(p)
      .then(() => (toast("Enregistré", "ok"), load(), refresh()))
      .catch((e) => toast(String(e), "error"));
  // Ajout / renommage / retrait : opérations côté moteur sur le profil enregistré.
  const structural = (op: Promise<ProfileJson>, ok: string) =>
    op
      .then(() => (toast(ok, "ok"), load(), refresh()))
      .catch((e) => toast(String(e), "error"));

  const def = defaultVaultId(p);
  return (
    <div className="vk-vaults stack">
      <section className="vk-model" aria-label="Organisation">
        <div className="vk-model-flow" aria-hidden="true">
          <span>sources</span>
          <i>→</i>
          <span>aiguillage</span>
          <i>→</i>
          <span className="vk-model-ids">
            {p.vaults.map((v) => (
              <b key={v.id}>
                {v.id === def ? "★ " : ""}
                {v.id}
              </b>
            ))}
          </span>
        </div>
        <p>
          {p.vaults.length} coffre{p.vaults.length > 1 ? "s" : ""} indépendant{p.vaults.length > 1 ? "s" : ""}, chacun avec sa config. Chaque source mène à
          l'un d'eux, une règle peut rediriger ailleurs ; ★ reçoit ce qui n'a pas de destination.
        </p>
        <div className="row">
          <button className="btn btn-sm" onClick={() => setAdding((x) => !x)} aria-expanded={adding}>
            {adding ? "Fermer" : "+ Ajouter un coffre existant"}
          </button>
          {dirty && (
            <>
              <button className="btn btn-sm btn-ghost" onClick={() => setP(JSON.parse(saved))}>
                Annuler
              </button>
              <button className="btn btn-sm btn-primary" onClick={save}>
                Enregistrer
              </button>
            </>
          )}
        </div>
      </section>

      {adding && (
        <AddExisting
          taken={p.vaults.map((v) => v.id)}
          blocked={dirty}
          onAdd={(list) => structural(b.addVaults(list), `${list.length} ajouté(s)`).then(() => setAdding(false))}
        />
      )}

      {p.vaults.length === 0 && !adding && <p className="muted">Rien pour l'instant : ajoute un dossier Obsidian existant ci-dessus.</p>}

      <div className="vk-vault-grid stagger">
        {p.vaults.map((v) => (
          <VaultCard
            key={v.id}
            p={p}
            v={v}
            health={health[v.id]}
            edit={edit}
            blocked={dirty}
            go={go}
            onRename={(next) => structural(b.renameVault(v.id, next), `Renommé en « ${next} »`)}
            onRemove={() => structural(b.removeVault(v.id), `« ${v.id} » retiré de l'app (fichiers intacts)`)}
            onLint={() => b.lint(v.id)}
            onGarden={() => b.garden(v.id).then((n) => toast(`${n} fichier(s) mis à jour (annulable)`, "ok"))}
          />
        ))}
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ ajout

function AddExisting({ taken, blocked, onAdd }: { taken: string[]; blocked: boolean; onAdd: (l: { id: string; path: string; folders: string[] }[]) => void }) {
  const { b, toast } = useVk();
  const [path, setPath] = useState("~/Obsidian");
  const [det, setDet] = useState<VaultDetection | null>(null);
  const [pick, setPick] = useState<Record<string, { on: boolean; id: string }>>({});

  const detect = () =>
    b
      ?.detectVaults(path)
      .then((d) => {
        setDet(d);
        setPick(Object.fromEntries(candidatesOf(d).map((c) => [c.path, { on: !c.already, id: c.suggested_id }])));
      })
      .catch((e) => toast(String(e), "error"));

  const cands = det ? candidatesOf(det) : [];
  const chosen = cands.filter((c) => !c.already && pick[c.path]?.on);
  const ids = chosen.map((c) => pick[c.path].id);
  const errs = Object.fromEntries(chosen.map((c, i) => [c.path, idError(ids[i], [...taken, ...ids.filter((_, j) => j !== i)])]));
  const ok = chosen.length > 0 && Object.values(errs).every((e) => !e) && !blocked;

  return (
    <section className="panel vk-add" aria-label="Ajouter un coffre existant">
      <form
        className="vk-add-form"
        onSubmit={(e) => {
          e.preventDefault();
          detect();
        }}
      >
        <label className="vk-field">
          <span>Dossier</span>
          <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="~/Obsidian" spellCheck={false} />
        </label>
        <button className="btn btn-sm">Détecter</button>
        <p className="muted vk-hint">Un coffre, ou un dossier qui en contient plusieurs : l'app repère les `.obsidian/`. Rien n'est modifié sur le disque.</p>
      </form>
      {det && (
        <div className="vk-detect">
          <p className={det.kind === "none" ? "vk-warn" : ""}>{detectionTitle(det)}</p>
          {cands.length > 0 && (
            <ul className="vk-cands">
              {cands.map((c: VaultCandidate) => {
                const s = pick[c.path] ?? { on: false, id: c.suggested_id };
                return (
                  <li key={c.path} className={c.already ? "is-known" : ""}>
                    <label className="vk-check">
                      <input type="checkbox" checked={!c.already && s.on} disabled={!!c.already} onChange={(e) => setPick({ ...pick, [c.path]: { ...s, on: e.target.checked } })} />
                      <b>{c.name}</b>
                    </label>
                    <code>{c.path}</code>
                    <span className="muted">{c.folders.length} dossier(s)</span>
                    {c.already ? (
                      <span className="tag">déjà là · {c.already}</span>
                    ) : (
                      <label className="vk-id">
                        <span>id</span>
                        <input value={s.id} onChange={(e) => setPick({ ...pick, [c.path]: { ...s, id: e.target.value } })} aria-invalid={!!errs[c.path]} />
                        {s.on && errs[c.path] && <em>{errs[c.path]}</em>}
                      </label>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
          {cands.some((c) => !c.already) && (
            <div className="row">
              <button className="btn btn-sm btn-primary" disabled={!ok} onClick={() => onAdd(chosen.map((c) => ({ id: pick[c.path].id, path: c.path, folders: c.folders })))}>
                Ajouter {chosen.length || ""}
              </button>
              {blocked && <span className="muted">Enregistre d'abord les modifications en cours.</span>}
            </div>
          )}
        </div>
      )}
    </section>
  );
}

// ------------------------------------------------------------------ carte

const TABS = ["Réglages", "Dossiers", "Sources", "IA et modèles"] as const;
type Tab = (typeof TABS)[number];

interface CardProps {
  p: ProfileJson;
  v: VaultCfg;
  health?: VaultHealth;
  edit: Edit;
  blocked: boolean;
  go: ScreenProps["go"];
  onRename: (next: string) => void;
  onRemove: () => void;
  onLint: () => Promise<LintReport>;
  onGarden: () => void;
}

function VaultCard({ p, v, health, edit, blocked, go, onRename, onRemove, onLint, onGarden }: CardProps) {
  const [tab, setTab] = useState<Tab>("Réglages");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [lint, setLint] = useState<LintReport | null>(null);
  const refs = refsOf(p, v.id);
  const roles = rolesOf(refs);
  const set = (patch: Partial<VaultCfg>) => edit((cur) => patchVault(cur, v.id, patch));
  const renameErr = renaming !== null ? idError(renaming, p.vaults.filter((x) => x.id !== v.id).map((x) => x.id)) : null;
  const problem = health && !health.exists ? "dossier introuvable" : health && !health.obsidian ? "pas de `.obsidian/` : est-ce bien un coffre ?" : null;

  return (
    <article className="vk-card" aria-label={v.id}>
      <header className="vk-card-head">
        <div className="vk-card-title">
          {renaming === null ? (
            <h3>
              {refs.is_default && (
                <span className="vk-star" title="par défaut">
                  ★
                </span>
              )}
              {v.id}
            </h3>
          ) : (
            <form
              className="vk-rename"
              onSubmit={(e) => {
                e.preventDefault();
                if (!renameErr) onRename(renaming);
                setRenaming(null);
              }}
            >
              <input autoFocus value={renaming} onChange={(e) => setRenaming(e.target.value)} aria-invalid={!!renameErr} aria-label="Nouvel identifiant" />
              <button className="btn btn-sm" disabled={!!renameErr || renaming === v.id}>
                OK
              </button>
              <button type="button" className="btn btn-sm btn-ghost" onClick={() => setRenaming(null)}>
                ✕
              </button>
              {renameErr && <em>{renameErr}</em>}
            </form>
          )}
          <code className="vk-path">{v.path}</code>
          <p className="vk-sum">{summary(p, v)}</p>
          {(roles.length > 0 || problem) && (
            <div className="vk-tags">
              {roles.map((r) => (
                <span key={r} className="tag tag-accent" title={ROLE_HELP[r]}>
                  {ROLE_LABEL[r]}
                </span>
              ))}
              {problem && <span className="tag tag-warn">{problem}</span>}
            </div>
          )}
        </div>
        <div className="vk-card-actions">
          <button className="btn btn-sm btn-ghost" onClick={() => onLint().then(setLint)}>
            Rapport qualité
          </button>
          <button className="btn btn-sm btn-ghost" onClick={onGarden}>
            Jardiner
          </button>
          <button className="btn btn-sm btn-ghost" disabled={blocked} title={blocked ? "Enregistre d'abord" : "Change l'identifiant partout (sources, règles, historique)"} onClick={() => setRenaming(v.id)}>
            Renommer
          </button>
          <button
            className="btn btn-sm btn-ghost btn-danger"
            disabled={blocked}
            title="Retire de l'app ; aucun fichier n'est touché"
            onClick={() => {
              if (window.confirm(`Retirer « ${v.id} » de l'app ? Les fichiers du dossier restent intacts.`)) onRemove();
            }}
          >
            Retirer
          </button>
        </div>
      </header>

      <nav className="segmented vk-tabs" aria-label={`Sections de ${v.id}`}>
        {TABS.map((t) => (
          <button key={t} aria-pressed={tab === t} onClick={() => setTab(t)}>
            {t}
          </button>
        ))}
      </nav>

      <div className="vk-tab-body">
        {tab === "Réglages" && <Settings p={p} v={v} refs={roles} set={set} edit={edit} />}
        {tab === "Dossiers" && <Folders v={v} set={set} />}
        {tab === "Sources" && <Sources p={p} id={v.id} go={go} />}
        {tab === "IA et modèles" && <Ai p={p} v={v} set={set} />}
      </div>

      {lint && <Lint r={lint} onClose={() => setLint(null)} />}
    </article>
  );
}

// ------------------------------------------------------------------ onglets

function Settings({ p, v, refs, set, edit }: { p: ProfileJson; v: VaultCfg; refs: Role[]; set: (x: Partial<VaultCfg>) => void; edit: Edit }) {
  return (
    <div className="vk-form">
      <Field label="Sensibilité" help={SENS_HELP[v.sensitivity]}>
        <div className="segmented">
          {(["public", "private", "secret"] as const).map((s) => (
            <button key={s} aria-pressed={v.sensitivity === s} onClick={() => set({ sensitivity: s })}>
              {SENS_LABEL[s]}
            </button>
          ))}
        </div>
      </Field>
      <Field label="Revue" help={v.policy === "auto" ? "Appliqué seul si la confiance du modèle atteint le seuil ; tout reste annulable." : undefined}>
        <div className="row">
          <div className="segmented">
            {(["review", "auto", "never_llm"] as const).map((s) => (
              <button key={s} aria-pressed={v.policy === s} onClick={() => set({ policy: s })}>
                {POLICY_LABEL[s]}
              </button>
            ))}
          </div>
          {v.policy === "auto" && (
            <label className="vk-inline">
              seuil
              <input type="number" min={0} max={1} step={0.05} value={v.auto_threshold} onChange={(e) => set({ auto_threshold: Number(e.target.value) })} />
            </label>
          )}
        </div>
      </Field>
      <Field label="Rôles" help="Chaque rôle appartient à un seul coffre : le cocher ici le retire ailleurs.">
        <div className="vk-roles">
          {(["default", "agent_memory", "preferences"] as const).map((r) => (
            <label key={r} className="vk-check" title={ROLE_HELP[r]}>
              <input type="checkbox" checked={refs.includes(r)} disabled={r === "default" && refs.includes(r)} onChange={(e) => edit((cur) => setRole(cur, v.id, r, e.target.checked))} />
              {ROLE_LABEL[r]}
            </label>
          ))}
        </div>
      </Field>
      <Field label="Rangement">
        <div className="row">
          <label className="vk-inline">
            arrivées
            <input value={v.inbox_dir} onChange={(e) => set({ inbox_dir: e.target.value })} />
          </label>
          <label className="vk-inline">
            archives
            <input value={v.archive_dir} onChange={(e) => set({ archive_dir: e.target.value })} />
          </label>
        </div>
      </Field>
      <Field label="Entretien">
        <div className="vk-roles">
          <label className="vk-check">
            <input type="checkbox" checked={v.gardened ?? true} onChange={(e) => set({ gardened: e.target.checked })} />
            liens automatiques (jardinage)
          </label>
          <label className="vk-check">
            <input type="checkbox" checked={v.git_snapshot} onChange={(e) => set({ git_snapshot: e.target.checked })} />
            instantané git avant chaque lot
          </label>
        </div>
      </Field>
      <Field label="Description">
        <input className="vk-wide" value={v.desc ?? ""} placeholder={p.vaults.length > 1 ? "À quoi sert-il ? (aide l'aiguillage à choisir)" : ""} onChange={(e) => set({ desc: e.target.value || null })} />
      </Field>
    </div>
  );
}

function Field({ label, help, children }: { label: string; help?: string; children: ReactNode }) {
  return (
    <div className="vk-row">
      <span className="vk-label">{label}</span>
      <div>
        {children}
        {help && <p className="vk-hint muted">{help}</p>}
      </div>
    </div>
  );
}

function Folders({ v, set }: { v: VaultCfg; set: (x: Partial<VaultCfg>) => void }) {
  const [n, setN] = useState("");
  const setF = (name: string, k: string, val: string | undefined) => set({ folders: { ...v.folders, [name]: { ...v.folders[name], [k]: val || undefined } } });
  return (
    <>
      <table className="table vk-folders">
        <thead>
          <tr>
            <th>Dossier</th>
            <th>Couleur</th>
            <th>Type par défaut</th>
            <th>Sensibilité</th>
          </tr>
        </thead>
        <tbody>
          {Object.entries(v.folders).map(([name, f]) => (
            <tr key={name}>
              <td>
                <code>{name}</code>
              </td>
              <td>
                <input type="color" value={f.color ?? "#888888"} onChange={(e) => setF(name, "color", e.target.value)} aria-label={`Couleur ${name}`} />
              </td>
              <td>
                <input value={f.default_type ?? ""} placeholder="note" onChange={(e) => setF(name, "default_type", e.target.value)} />
              </td>
              <td>
                <select value={f.sensitivity ?? ""} onChange={(e) => setF(name, "sensitivity", e.target.value)}>
                  <option value="">comme l'ensemble</option>
                  <option value="public">publique</option>
                  <option value="private">privée</option>
                  <option value="secret">secrète</option>
                </select>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <form
        className="row vk-addfolder"
        onSubmit={(e) => {
          e.preventDefault();
          if (n.trim()) set({ folders: { ...v.folders, [n.trim()]: {} } });
          setN("");
        }}
      >
        <input value={n} onChange={(e) => setN(e.target.value)} placeholder="05-Projets" pattern="[^/\\.][^/\\\\]*" aria-label="Nouveau dossier" />
        <button className="btn btn-sm">+ Dossier</button>
      </form>
    </>
  );
}

function Sources({ p, id, go }: { p: ProfileJson; id: string; go: ScreenProps["go"] }) {
  const refs = refsOf(p, id);
  const watchers = p.watchers.filter((w) => w.vault === id);
  const rules = p.routing.rules.filter((r) => r.vault === id);
  return (
    <div className="vk-sources">
      <div>
        <h4>Dossiers suivis</h4>
        {watchers.length ? (
          <ul>
            {watchers.map((w) => (
              <li key={w.id}>
                <b>{w.id}</b> <code>{w.path}</code>
                {w.paused && <span className="tag tag-warn">en pause</span>}
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted">Aucun : rien n'arrive ici automatiquement.</p>
        )}
        <button className="btn btn-sm btn-ghost" onClick={() => go("watch")}>
          Gérer les dossiers suivis →
        </button>
      </div>
      <div>
        <h4>Règles qui y mènent</h4>
        {rules.length ? (
          <ul>
            {rules.map((r, i) => (
              <li key={i}>
                <code>{r.pattern}</code> → {r.folder ?? "arrivées"}
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted">Aucune règle dédiée.</p>
        )}
        <button className="btn btn-sm btn-ghost" onClick={() => go("routing")}>
          Ouvrir l'aiguillage →
        </button>
      </div>
      <div>
        <h4>Autres entrées</h4>
        <ul>
          <li>Dépôt « Automatique » : {refs.is_default ? "oui, par défaut" : "seulement via une règle"}</li>
          <li>Sessions d'agents : {refs.agent_memory ? "mémoire (récaps, runbooks)" : "non"}</li>
          <li>Préférences repérées : {refs.preferences ? "oui" : "non"}</li>
        </ul>
      </div>
    </div>
  );
}

function Ai({ p, v, set }: { p: ProfileJson; v: VaultCfg; set: (x: Partial<VaultCfg>) => void }) {
  const [ty, setTy] = useState("");
  const routing = v.llm_routing ?? {};
  const types = v.note_types ?? {};
  return (
    <div className="vk-form">
      <Field label="Politique IA" help={v.sensitivity === "secret" ? "Sensibilité secrète : seul un modèle local sera utilisé, quoi qu'il arrive." : undefined}>
        <select value={v.llm_policy ?? ""} onChange={(e) => set({ llm_policy: (e.target.value || undefined) as LlmPolicy | undefined })}>
          <option value="">comme le réglage global ({LLM_POLICY_LABEL[p.llm.policy]})</option>
          {(Object.keys(LLM_POLICY_LABEL) as LlmPolicy[]).map((k) => (
            <option key={k} value={k}>
              {LLM_POLICY_LABEL[k]}
            </option>
          ))}
        </select>
      </Field>
      <Field label="Fournisseur par tâche">
        <div className="vk-tasks">
          {TASKS.map((t) => (
            <label key={t} className="vk-inline">
              {TASK_LABEL[t]}
              <select
                value={routing[t] ?? ""}
                onChange={(e) => {
                  const next = { ...routing };
                  if (e.target.value) next[t] = e.target.value;
                  else delete next[t];
                  set({ llm_routing: next });
                }}
              >
                <option value="">global{p.llm.routing[t] ? ` (${p.llm.routing[t]})` : ""}</option>
                {p.providers.map((pr) => (
                  <option key={pr.id} value={pr.id}>
                    {pr.id}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
      </Field>
      <Field label="Modèles de notes" help="Champs d'en-tête exigés par type, propres à cet ensemble (prioritaires sur les types communs).">
        <div className="vk-types">
          {Object.entries(types).map(([name, t]) => (
            <div key={name} className="row">
              <code>{name}</code>
              <input
                className="vk-wide"
                value={t.required.join(", ")}
                onChange={(e) => set({ note_types: { ...types, [name]: { required: parseFields(e.target.value) } } })}
                aria-label={`Champs requis ${name}`}
              />
              <button
                className="btn btn-sm btn-ghost"
                aria-label={`Supprimer le type ${name}`}
                onClick={() => {
                  const next = { ...types };
                  delete next[name];
                  set({ note_types: next });
                }}
              >
                ✕
              </button>
            </div>
          ))}
          <form
            className="row"
            onSubmit={(e) => {
              e.preventDefault();
              const k = ty.trim();
              if (k && !types[k]) set({ note_types: { ...types, [k]: { required: ["title"] } } });
              setTy("");
            }}
          >
            <input value={ty} onChange={(e) => setTy(e.target.value)} placeholder="fiche, runbook…" aria-label="Nouveau type de note" />
            <button className="btn btn-sm">+ Type</button>
          </form>
        </div>
      </Field>
    </div>
  );
}

function Lint({ r, onClose }: { r: LintReport; onClose: () => void }) {
  const total = r.missing_fields.length + r.broken_links.length + r.orphans.length + r.outside_allowed.length;
  return (
    <div className="lint vk-lint">
      <div className="row">
        <b>
          {r.notes} notes — {total} problème(s)
        </b>
        <button className="btn btn-sm btn-ghost" onClick={onClose} aria-label="Fermer le rapport">
          ✕
        </button>
      </div>
      <ul>
        {r.missing_fields.map(([n, m]) => (
          <li key={n}>
            champs manquants · {n} : {m.join(", ")}
          </li>
        ))}
        {r.broken_links.map(([n, l]) => (
          <li key={n + l}>
            lien cassé · {n} → [[{l}]]
          </li>
        ))}
        {r.orphans.map((n) => (
          <li key={n}>orpheline · {n}</li>
        ))}
        {r.outside_allowed.map((n) => (
          <li key={n}>hors dossiers autorisés · {n}</li>
        ))}
      </ul>
    </div>
  );
}

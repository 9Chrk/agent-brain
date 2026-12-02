import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import type { LintReport, LlmPolicy, ProfileJson, VaultCandidate, VaultCfg, VaultDetection, VaultHealth } from "../../ipc/api";
import type { ScreenProps } from "../../nav";
import { useVk } from "../../store";
import { Icon, type IconName } from "../../components/Icon";
import { Help } from "../../components/Help";
import { LoadingBlock } from "../../components/ui";
import { readPref, writePref } from "../../components/collapse";
import { Decode } from "../../components/Decode";
import {
  LLM_POLICY_LABEL,
  POLICY_GLYPH,
  POLICY_HELP,
  POLICY_LABEL,
  ROLE_HELP,
  SENS_GLYPH,
  SENS_HELP,
  SENS_LABEL,
  TASKS,
  TASK_LABEL,
  backupFeedback,
  basename,
  candidatesOf,
  defaultVaultId,
  detectionTitle,
  healthOf,
  idError,
  parseFields,
  patchVault,
  pickSelected,
  refsOf,
  rolesOf,
  setRole,
  swatches,
  type Role,
} from "./model";
import "./vaults.css";

type Edit = (f: (p: ProfileJson) => ProfileJson) => void;
type SetV = (x: Partial<VaultCfg>) => void;

/** Pseudo-sélection : le volet de droite montre l'ajout d'un coffre. */
const ADD = "+";
const SEL_KEY = "vk.vaults.sel";

/**
 * Coffres : une liste à gauche, le coffre choisi à droite. Le détail se lit de haut en bas
 * dans l'ordre où l'on se pose les questions : ce qui y arrive, ce qui en sort (confidentialité,
 * revue), comment il se range ; le reste est replié dans « Avancé ».
 */
export function Vaults({ go }: ScreenProps) {
  const { b, toast, refresh, profile: cachedProfile, setCachedProfile } = useVk();
  const [p, setP] = useState<ProfileJson | null>(() => cachedProfile ?? null);
  const [saved, setSaved] = useState(() => (cachedProfile ? JSON.stringify(cachedProfile) : ""));
  const [health, setHealth] = useState<Record<string, VaultHealth>>({});
  const [wanted, setWanted] = useState<string | null>(() => readPref<string | null>(SEL_KEY, null));

  const load = useCallback(async () => {
    if (!b) return;
    const profPromise = b.profileJson().then((prof) => {
      setCachedProfile?.(prof);
      setP(prof);
      setSaved(JSON.stringify(prof));
    });
    const healthPromise = b
      .vaultsHealth()
      .then((h) => setHealth(Object.fromEntries(h.map((x) => [x.id, x]))))
      .catch((e) => toast(String(e), "error"));
    await profPromise;
    void healthPromise;
  }, [b, toast, setCachedProfile]);
  useEffect(() => {
    load().catch((e) => toast(String(e), "error"));
  }, [load, toast]);

  const dirty = useMemo(() => p !== null && JSON.stringify(p) !== saved, [p, saved]);
  const saveRef = useRef<() => void>(() => {});
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (dirty) saveRef.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dirty]);
  if (!p || !b) return <LoadingBlock label="Chargement des coffres…" rows={3} />;

  const edit: Edit = (f) => setP((cur) => (cur ? f(cur) : cur));
  const save = () =>
    b
      .saveProfileJson(p)
      .then(() => (setCachedProfile?.(p), toast("Enregistré", "ok"), load(), refresh()))
      .catch((e) => toast(String(e), "error"));
  saveRef.current = save;
  // Ajout / renommage / retrait : opérations côté moteur sur le profil enregistré.
  const structural = (op: Promise<ProfileJson>, ok: string): Promise<boolean> =>
    op
      .then(async () => {
        toast(ok, "ok");
        await load();
        refresh();
        return true;
      })
      .catch((e) => {
        toast(String(e), "error");
        return false;
      });
  const select = (id: string) => {
    setWanted(id);
    writePref(SEL_KEY, id);
  };

  const selId = wanted === ADD || p.vaults.length === 0 ? ADD : pickSelected(p, wanted);
  const v = p.vaults.find((x) => x.id === selId);
  const def = defaultVaultId(p);
  const onListKey = (e: ReactKeyboardEvent<HTMLOListElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const ids = p.vaults.map((x) => x.id);
    const at = Math.max(0, ids.indexOf(selId ?? ""));
    const next = ids[(at + (e.key === "ArrowDown" ? 1 : ids.length - 1)) % ids.length];
    if (!next) return;
    e.preventDefault();
    select(next);
    e.currentTarget.querySelectorAll<HTMLButtonElement>(".vx-item")[ids.indexOf(next)]?.focus();
  };

  return (
    <>
      <div className="vx">
        <aside className="vx-list" aria-label="Tes coffres" data-ascii-mask>
          <header className="vx-list-head">
            <span className="vx-kicker">
              {p.vaults.length} coffre{p.vaults.length > 1 ? "s" : ""} <Help term="coffre" />
            </span>
            <button className={`vx-add-btn${selId === ADD ? " on" : ""}`} onClick={() => setWanted(ADD)} title="Ajouter un coffre Obsidian existant">
              <Icon name="plus" size={14} /> Ajouter
            </button>
          </header>
          <ol className="vx-items" onKeyDown={onListKey} aria-label="Coffres (↑ ↓ pour passer de l'un à l'autre)">
            {p.vaults.map((x) => {
              const hl = healthOf(health[x.id]);
              const on = x.id === selId;
              return (
                <li key={x.id}>
                  <button className={`vx-item${on ? " on" : ""}`} aria-current={on ? "true" : undefined} onClick={() => select(x.id)}>
                    <span className="vx-item-top">
                      <b>{x.id}</b>
                      {x.id === def && (
                        <span className="vx-star" title="Reçoit ce qui n'a pas de destination">
                          ★
                        </span>
                      )}
                      <i className={`vx-health h-${hl.tone}`} title={hl.label} aria-label={hl.label} />
                    </span>
                    <span className="vx-item-path">{basename(x.path)}</span>
                    <span className="vx-item-foot">
                      <span className="vx-swatches" aria-hidden="true">
                        {swatches(x).map((c, i) => (
                          <i key={i} style={c ? { background: c } : undefined} />
                        ))}
                      </span>
                      <span className="vx-item-meta">
                        <span aria-hidden="true">{SENS_GLYPH[x.sensitivity]}</span> {SENS_LABEL[x.sensitivity]}
                      </span>
                    </span>
                  </button>
                </li>
              );
            })}
          </ol>
          <p className="vx-legend">
            Chaque source mène à un coffre ; une règle peut rediriger ailleurs. <b>★</b> reçoit ce qui n'a pas de destination.
          </p>
        </aside>

        <section className="vx-detail" key={selId ?? "none"} data-ascii-mask>
          {selId === ADD || !v ? (
            <AddExisting
              taken={p.vaults.map((x) => x.id)}
              blocked={dirty}
              onAdd={(list) =>
                structural(b.addVaults(list), `${list.length} ajouté(s)`).then((ok) => {
                  if (ok && list[0]) select(list[0].id);
                })
              }
              onCancel={p.vaults.length ? () => setWanted(readPref<string | null>(SEL_KEY, null)) : undefined}
            />
          ) : (
            <VaultDetail
              p={p}
              v={v}
              health={health[v.id]}
              edit={edit}
              blocked={dirty}
              go={go}
              onRename={(next) =>
                structural(b.renameVault(v.id, next), `Renommé en « ${next} »`).then((ok) => {
                  if (ok) select(next);
                })
              }
              onRemove={() => structural(b.removeVault(v.id), `« ${v.id} » retiré de l'app (fichiers intacts)`)}
              onLint={() =>
                b.lint(v.id).catch((e) => {
                  toast(String(e), "error");
                  return null;
                })
              }
              onGarden={() =>
                b
                  .garden(v.id)
                  .then((n) => toast(`${n} fichier(s) mis à jour (annulable)`, "ok"))
                  .catch((e) => toast(String(e), "error"))
              }
              onBackup={() =>
                b
                  .backupVaults(v.id)
                  .then((reports) => {
                    const fb = backupFeedback(reports);
                    toast(fb.text, fb.level);
                  })
                  .catch((e) => toast(String(e), "error"))
              }
            />
          )}
        </section>
      </div>

      {dirty && (
        <div className="vx-savebar" role="status">
          <span className="vx-savebar-text">
            <i aria-hidden="true" /> Modifications non enregistrées
          </span>
          <button className="btn btn-sm btn-ghost" onClick={() => setP(JSON.parse(saved))}>
            Annuler
          </button>
          <button className="btn btn-sm btn-primary" onClick={save}>
            Enregistrer <span className="kbd vx-kbd">⌘S</span>
          </button>
        </div>
      )}
    </>
  );
}

// ------------------------------------------------------------------ ajout

function AddExisting({
  taken,
  blocked,
  onAdd,
  onCancel,
}: {
  taken: string[];
  blocked: boolean;
  onAdd: (l: { id: string; path: string; folders: string[] }[]) => void;
  onCancel?: () => void;
}) {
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

  useEffect(() => {
    if (!onCancel) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [onCancel]);

  return (
    <div className="vx-card vx-add" aria-label="Ajouter un coffre existant">
      <header className="vx-head">
        <div className="vx-head-main">
          <span className="vx-kicker">Nouveau</span>
          <h2 className="vx-title">Ajouter un coffre existant</h2>
          <p className="vx-lede">
            Indique un coffre, ou un dossier qui en contient plusieurs : l'app repère les dossiers <code>.obsidian/</code>. Rien n'est modifié sur le disque.
          </p>
        </div>
        {onCancel && (
          <div className="vx-tools">
            <button className="btn btn-sm btn-ghost" onClick={onCancel}>
              Fermer
            </button>
          </div>
        )}
      </header>
      <form
        className="vx-add-form"
        onSubmit={(e) => {
          e.preventDefault();
          detect();
        }}
      >
        <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="~/Obsidian" spellCheck={false} aria-label="Dossier à analyser" autoFocus />
        <button className="btn btn-primary">Détecter</button>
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
                      <input
                        type="checkbox"
                        checked={!c.already && s.on}
                        disabled={!!c.already}
                        onChange={(e) =>
                          setPick({
                            ...pick,
                            [c.path]: { ...s, on: e.target.checked },
                          })
                        }
                      />
                      <b>{c.name}</b>
                    </label>
                    <code>{c.path}</code>
                    <span className="muted">{c.folders.length} dossier(s)</span>
                    {c.already ? (
                      <span className="tag">déjà là · {c.already}</span>
                    ) : (
                      <label className="vk-id">
                        <span>id</span>
                        <input
                          value={s.id}
                          onChange={(e) =>
                            setPick({
                              ...pick,
                              [c.path]: { ...s, id: e.target.value },
                            })
                          }
                          aria-invalid={!!errs[c.path]}
                        />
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
              <button
                className="btn btn-sm btn-primary"
                disabled={!ok}
                onClick={() =>
                  onAdd(
                    chosen.map((c) => ({
                      id: pick[c.path].id,
                      path: c.path,
                      folders: c.folders,
                    })),
                  )
                }
              >
                Ajouter {chosen.length || ""}
              </button>
              {blocked && <span className="muted">Enregistre d'abord les modifications en cours.</span>}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ détail

interface DetailProps {
  p: ProfileJson;
  v: VaultCfg;
  health?: VaultHealth;
  edit: Edit;
  blocked: boolean;
  go: ScreenProps["go"];
  onRename: (next: string) => void;
  onRemove: () => void;
  onLint: () => Promise<LintReport | null>;
  onGarden: () => void;
  onBackup: () => void;
}

function VaultDetail({ p, v, health, edit, blocked, go, onRename, onRemove, onLint, onGarden, onBackup }: DetailProps) {
  const [renaming, setRenaming] = useState<string | null>(null);
  const [lint, setLint] = useState<LintReport | null>(null);
  const refs = refsOf(p, v.id);
  const set: SetV = (patch) => edit((cur) => patchVault(cur, v.id, patch));
  const renameErr =
    renaming !== null
      ? idError(
          renaming,
          p.vaults.filter((x) => x.id !== v.id).map((x) => x.id),
        )
      : null;
  const hl = healthOf(health);

  return (
    <article className="vx-card" aria-label={v.id}>
      <header className="vx-head">
        <div className="vx-head-main">
          <span className="vx-kicker">Coffre{refs.is_default ? " · par défaut" : ""}</span>
          {renaming === null ? (
            <h2 className="vx-title">
              <Decode text={v.id} />
              <button
                className="vx-icon-btn"
                disabled={blocked}
                title={blocked ? "Enregistre d'abord" : "Renommer : change l'identifiant partout (sources, règles, historique)"}
                aria-label="Renommer"
                onClick={() => setRenaming(v.id)}
              >
                <Icon name="pencil" size={14} />
              </button>
            </h2>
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
                Annuler
              </button>
              {renameErr && <em>{renameErr}</em>}
            </form>
          )}
          <div className="vx-where">
            <code title={v.path}>{v.path}</code>
            <span className={`vx-state h-${hl.tone}`}>
              <i aria-hidden="true" />
              {hl.label}
            </span>
          </div>
          <input
            className="vx-desc"
            value={v.desc ?? ""}
            placeholder="Ajoute une phrase : à quoi sert ce coffre ? (aide l'aiguillage à choisir)"
            aria-label="Description du coffre"
            onChange={(e) => set({ desc: e.target.value || null })}
          />
        </div>
        <div className="vx-tools">
          <button
            className="btn btn-sm btn-ghost"
            onClick={() =>
              onLint().then((r) => {
                if (r) setLint(r);
              })
            }
          >
            <Icon name="report" size={14} /> Rapport qualité
          </button>
          <button className="btn btn-sm btn-ghost" onClick={onGarden} title="Relie les notes entre elles et colore le graphe (annulable)">
            <Icon name="leaf" size={14} /> Jardiner
          </button>
          <button className="btn btn-sm btn-ghost" onClick={onBackup} title="Crée un instantané Git local de ce coffre">
            <Icon name="history" size={14} /> Sauvegarder
          </button>
        </div>
      </header>

      {lint && <Lint r={lint} onClose={() => setLint(null)} />}

      <Block n="01" title="Ce qui y arrive" hint="Les entrées qui alimentent ce coffre, de la plus automatique à la plus ciblée.">
        <Feeds p={p} v={v} roles={rolesOf(refs)} edit={edit} go={go} />
      </Block>

      <Block n="02" title="Confidentialité et revue" hint="Ce qui peut quitter la machine, et ce qui t'attend avant d'être écrit.">
        <Choice
          legend="Sensibilité"
          value={v.sensitivity}
          onPick={(s) => set({ sensitivity: s })}
          options={(["public", "private", "secret"] as const).map((s) => ({
            id: s,
            glyph: SENS_GLYPH[s],
            title: SENS_LABEL[s],
            sub: SENS_HELP[s],
          }))}
        />
        <Choice
          legend="Revue"
          value={v.policy}
          onPick={(s) => set({ policy: s })}
          options={(["review", "auto", "never_llm"] as const).map((s) => ({
            id: s,
            glyph: POLICY_GLYPH[s],
            title: POLICY_LABEL[s],
            sub: POLICY_HELP[s],
          }))}
        />
        {v.policy === "auto" && (
          <label className="vx-threshold">
            <span>Seuil de confiance</span>
            <input
              type="range"
              min={0.5}
              max={1}
              step={0.05}
              value={v.auto_threshold}
              style={
                {
                  "--pct": `${Math.round(((v.auto_threshold - 0.5) / 0.5) * 100)}%`,
                } as CSSProperties
              }
              onChange={(e) => set({ auto_threshold: Number(e.target.value) })}
            />
            <b>{v.auto_threshold.toFixed(2).replace(".", ",")}</b>
          </label>
        )}
      </Block>

      <Block n="03" title="Rangement" hint="Les dossiers du coffre, leur couleur dans le graphe et le type de note qu'ils reçoivent.">
        <Folders v={v} set={set} />
      </Block>

      <details className="vx-more">
        <summary>
          <span className="vx-n">04</span>
          <b>Avancé</b>
          <span className="vx-more-sub">modèles par tâche, types de notes, entretien</span>
          <Icon name="chevron" size={14} className="chev" />
        </summary>
        <Advanced p={p} v={v} set={set} />
      </details>

      <footer className="vx-danger">
        <p>
          <b>Retirer de l'app</b>
          <span>Le dossier et ses notes restent intacts sur le disque.</span>
        </p>
        <button
          className="btn btn-sm btn-ghost btn-danger"
          disabled={blocked}
          title={blocked ? "Enregistre d'abord" : undefined}
          onClick={() => {
            if (window.confirm(`Retirer « ${v.id} » de l'app ? Les fichiers du dossier restent intacts.`)) onRemove();
          }}
        >
          Retirer « {v.id} »
        </button>
      </footer>
    </article>
  );
}

function Block({ n, title, hint, children }: { n: string; title: string; hint?: string; children: ReactNode }) {
  return (
    <section className="vx-block" aria-label={title}>
      <header className="vx-block-head">
        <span className="vx-n">{n}</span>
        <h3>{title}</h3>
        {hint && <p>{hint}</p>}
      </header>
      {children}
    </section>
  );
}

/** Cartes de choix (mêmes glyphes que la configuration guidée). */
function Choice<K extends string>({
  legend,
  value,
  options,
  onPick,
}: {
  legend: string;
  value: K;
  options: { id: K; glyph: string; title: string; sub: string }[];
  onPick: (k: K) => void;
}) {
  return (
    <fieldset className="vx-choice">
      <legend>{legend}</legend>
      <div className="vx-choice-row">
        {options.map((o) => (
          <button type="button" key={o.id} className={`vx-opt${value === o.id ? " on" : ""}`} aria-pressed={value === o.id} onClick={() => onPick(o.id)}>
            <span className="vx-opt-glyph" aria-hidden="true">
              {o.glyph}
            </span>
            <b>{o.title}</b>
            <span className="vx-opt-sub">{o.sub}</span>
          </button>
        ))}
      </div>
    </fieldset>
  );
}

// ------------------------------------------------------------------ 01 · ce qui y arrive

/**
 * Les entrées d'un coffre, dessinées comme le fil d'activité de l'accueil : un nœud par entrée,
 * reliés par une arête qui descend jusqu'au coffre (nœud violet, comme dans le cortex).
 */
function Feeds({ p, v, roles, edit, go }: { p: ProfileJson; v: VaultCfg; roles: Role[]; edit: Edit; go: ScreenProps["go"] }) {
  const watchers = p.watchers.filter((w) => w.vault === v.id);
  const rules = p.routing.rules.filter((r) => r.vault === v.id);
  const role = (r: Role, on: boolean) => edit((cur) => setRole(cur, v.id, r, on));
  const isDefault = roles.includes("default");

  return (
    <ol className="vx-feeds">
      <FeedRow
        icon="drop"
        on={isDefault}
        title="Dépôts sans destination"
        sub={isDefault ? "Dépôt « Automatique » sans règle, texte collé, CLI." : ROLE_HELP.default}
        action={
          isDefault ? (
            <span className="vx-lock" title="Il faut toujours un coffre par défaut : active-le sur un autre pour le déplacer.">
              par défaut
            </span>
          ) : (
            <button className="btn btn-sm btn-ghost" onClick={() => role("default", true)}>
              En faire le défaut
            </button>
          )
        }
      />
      <FeedRow
        icon="watch"
        on={watchers.length > 0}
        title="Dossiers suivis"
        sub={
          watchers.length ? (
            <span className="vx-chips">
              {watchers.map((w) => (
                <code key={w.id} title={w.path}>
                  {w.id}
                  {w.paused ? " · en pause" : ""}
                </code>
              ))}
            </span>
          ) : (
            "Aucun : rien n'arrive ici tout seul."
          )
        }
        action={<GoLink label="Sources" onClick={() => go("watch")} />}
      />
      <FeedRow
        icon="routing"
        on={rules.length > 0}
        title="Règles d'aiguillage"
        sub={
          rules.length ? (
            <span className="vx-chips">
              {rules.map((r, i) => (
                <code key={i}>
                  {r.pattern} → {r.folder ?? v.inbox_dir}
                </code>
              ))}
            </span>
          ) : (
            "Aucune règle ne mène ici."
          )
        }
        action={<GoLink label="Aiguillage" onClick={() => go("routing")} />}
      />
      <FeedRow
        icon="models"
        on={roles.includes("agent_memory")}
        title="Sessions d'agents"
        sub={ROLE_HELP.agent_memory}
        action={<Toggle on={roles.includes("agent_memory")} label="Mémoire des agents" onChange={(x) => role("agent_memory", x)} />}
      />
      <FeedRow
        icon="settings"
        on={roles.includes("preferences")}
        title="Préférences repérées"
        sub={ROLE_HELP.preferences}
        action={<Toggle on={roles.includes("preferences")} label="Préférences" onChange={(x) => role("preferences", x)} />}
      />
      <li className="vx-sink" aria-hidden="true">
        <i />
        <b>{v.id}</b>
        <span>
          arrive dans <code>{v.inbox_dir}</code>
        </span>
      </li>
    </ol>
  );
}

function FeedRow({ icon, on, title, sub, action }: { icon: IconName; on: boolean; title: string; sub: ReactNode; action: ReactNode }) {
  return (
    <li className={`vx-feed${on ? " on" : ""}`}>
      <i className="vx-node" aria-hidden="true" />
      <Icon name={icon} size={15} className="vx-feed-ico" />
      <div className="vx-feed-main">
        <b>{title}</b>
        <span>{sub}</span>
      </div>
      <div className="vx-feed-act">{action}</div>
    </li>
  );
}

function Toggle({ on, label, onChange }: { on: boolean; label: string; onChange: (on: boolean) => void }) {
  return <button className="switch" role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)} />;
}

function GoLink({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button className="vx-go" onClick={onClick}>
      {label} <Icon name="chevron" size={12} className="ico-next" />
    </button>
  );
}

// ------------------------------------------------------------------ 03 · rangement

function Folders({ v, set }: { v: VaultCfg; set: SetV }) {
  const [n, setN] = useState("");
  const names = Object.keys(v.folders);
  const setF = (name: string, k: string, val: string | undefined) =>
    set({
      folders: {
        ...v.folders,
        [name]: { ...v.folders[name], [k]: val || undefined },
      },
    });
  return (
    <div className="vx-folders">
      <p className="vx-sentence">
        Les nouvelles notes arrivent dans
        <input list={`vx-dirs-${v.id}`} value={v.inbox_dir} onChange={(e) => set({ inbox_dir: e.target.value })} aria-label="Dossier d'arrivée" />
        et les anciennes partent dans
        <input list={`vx-dirs-${v.id}`} value={v.archive_dir} onChange={(e) => set({ archive_dir: e.target.value })} aria-label="Dossier d'archives" />.
        <datalist id={`vx-dirs-${v.id}`}>
          {names.map((x) => (
            <option key={x} value={x} />
          ))}
        </datalist>
      </p>
      <ul className="vx-dirs">
        <li className="vx-dirs-head" aria-hidden="true">
          <span />
          <span>Dossier</span>
          <span>Type de note</span>
          <span>Sensibilité</span>
        </li>
        {Object.entries(v.folders).map(([name, f]) => (
          <li key={name} className="vx-dir">
            <label className="vx-color" style={{ background: f.color ?? "transparent" }} title="Couleur dans le graphe">
              <input type="color" value={f.color ?? "#888888"} onChange={(e) => setF(name, "color", e.target.value)} aria-label={`Couleur ${name}`} />
            </label>
            <code>
              {name}
              {name === v.inbox_dir && <em>arrivées</em>}
              {name === v.archive_dir && <em>archives</em>}
            </code>
            <input value={f.default_type ?? ""} placeholder="note" onChange={(e) => setF(name, "default_type", e.target.value)} aria-label={`Type par défaut ${name}`} />
            <select value={f.sensitivity ?? ""} onChange={(e) => setF(name, "sensitivity", e.target.value)} aria-label={`Sensibilité ${name}`}>
              <option value="">comme le coffre</option>
              <option value="public">publique</option>
              <option value="private">privée</option>
              <option value="secret">secrète</option>
            </select>
          </li>
        ))}
      </ul>
      <form
        className="vx-addfolder"
        onSubmit={(e) => {
          e.preventDefault();
          if (n.trim()) set({ folders: { ...v.folders, [n.trim()]: {} } });
          setN("");
        }}
      >
        <input value={n} onChange={(e) => setN(e.target.value)} placeholder="05-Projets" pattern="[^/\\.][^/\\\\]*" aria-label="Nouveau dossier" />
        <button className="btn btn-sm btn-ghost" disabled={!n.trim()}>
          <Icon name="plus" size={13} /> Dossier
        </button>
      </form>
    </div>
  );
}

// ------------------------------------------------------------------ 04 · avancé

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

function Advanced({ p, v, set }: { p: ProfileJson; v: VaultCfg; set: SetV }) {
  const [ty, setTy] = useState("");
  const routing = v.llm_routing ?? {};
  const types = v.note_types ?? {};
  return (
    <div className="vk-form">
      <Field label="Politique IA" help={v.sensitivity === "secret" ? "Sensibilité secrète : seul un modèle local sera utilisé, quoi qu'il arrive." : undefined}>
        <select
          value={v.llm_policy ?? ""}
          onChange={(e) =>
            set({
              llm_policy: (e.target.value || undefined) as LlmPolicy | undefined,
            })
          }
        >
          <option value="">comme le réglage global ({LLM_POLICY_LABEL[p.llm.policy]})</option>
          {(Object.keys(LLM_POLICY_LABEL) as LlmPolicy[]).map((k) => (
            <option key={k} value={k}>
              {LLM_POLICY_LABEL[k]}
            </option>
          ))}
        </select>
      </Field>
      <Field label="Modèle par tâche">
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
      <Field label="Types de notes" help="Champs d'en-tête exigés par type, propres à ce coffre (prioritaires sur les types communs).">
        <div className="vk-types">
          {Object.entries(types).map(([name, t]) => (
            <div key={name} className="row">
              <code>{name}</code>
              <input
                className="vk-wide"
                value={t.required.join(", ")}
                onChange={(e) =>
                  set({
                    note_types: {
                      ...types,
                      [name]: { required: parseFields(e.target.value) },
                    },
                  })
                }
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
            <button className="btn btn-sm btn-ghost">
              <Icon name="plus" size={13} /> Type
            </button>
          </form>
        </div>
      </Field>
      <Field label="Entretien">
        <div className="vx-maint">
          <label>
            <Toggle on={v.gardened ?? true} label="Liens automatiques" onChange={(x) => set({ gardened: x })} />
            <span>
              <b>Liens automatiques</b> le jardinage relie les notes (à couper pour un coffre synchronisé à ne pas retoucher)
            </span>
          </label>
          <label>
            <Toggle on={v.git_snapshot} label="Instantané git" onChange={(x) => set({ git_snapshot: x })} />
            <span>
              <b>Instantané git</b> avant chaque lot d'écritures
            </span>
          </label>
        </div>
      </Field>
    </div>
  );
}

function Lint({ r, onClose }: { r: LintReport; onClose: () => void }) {
  useEffect(() => {
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [onClose]);
  const total = r.missing_fields.length + r.broken_links.length + r.orphans.length + r.outside_allowed.length;
  return (
    <div className="vx-lint">
      <div className="vx-lint-head">
        <b>
          {r.notes} notes · {total ? `${total} point${total > 1 ? "s" : ""} à reprendre` : "rien à reprendre"}
        </b>
        <button className="btn btn-sm btn-ghost" onClick={onClose} aria-label="Fermer le rapport">
          Fermer
        </button>
      </div>
      {total > 0 && (
        <ul>
          {r.missing_fields.map(([n, m]) => (
            <li key={n}>
              <span>champs manquants</span> {n} : {m.join(", ")}
            </li>
          ))}
          {r.broken_links.map(([n, l]) => (
            <li key={n + l}>
              <span>lien cassé</span> {n} → [[{l}]]
            </li>
          ))}
          {r.orphans.map((n) => (
            <li key={n}>
              <span>orpheline</span> {n}
            </li>
          ))}
          {r.outside_allowed.map((n) => (
            <li key={n}>
              <span>hors dossiers</span> {n}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

import { useEffect, useRef, useState } from "react";
import type { LlmDetection, ProfileJson, ProviderCfg } from "../../ipc/api";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";
import { ADAPTERS, API_FLAVORS, KIND_LABEL, LMSTUDIO_URL, LOCAL_FLAVORS, OLLAMA_URL, agentCfg, cleanCfg, draftFor, validateCfg, withFlavor, type Kind } from "./model";
import { KeyInput } from "./KeyInput";

type Step = 1 | 2 | 3;
const STEPS = ["Type", "Détection", "Test & activation"] as const;

const TYPES: { kind: Kind; glyph: string; title: string; sub: string; ex: string }[] = [
  { kind: "local", glyph: "⣿", title: "Local", sub: "Gratuit, privé : rien ne quitte la machine.", ex: "Ollama · LM Studio" },
  { kind: "api", glyph: "⇄", title: "API", sub: "Modèles hébergés, clé rangée dans le trousseau de l'OS.", ex: "Anthropic · OpenAI · Mistral · Groq · OpenRouter" },
  { kind: "agent", glyph: "›_", title: "Agent CLI", sub: "Réutilise un agent déjà installé et connecté.", ex: "Claude Code · Codex · Gemini · Qwen Code" },
];

type TestState = { state: "idle" } | { state: "running" } | { state: "ok"; ms: number; model: string } | { state: "err"; msg: string };

/** Assistant « Ajouter un modèle » : 01 Type → 02 Détection (propose ce qui est installé) → 03 Test & activation. */
export function AddWizard({ profile, onClose }: { profile: ProfileJson; onClose: () => void }) {
  const { b, toast, refresh } = useVk();
  const [step, setStep] = useState<Step>(1);
  const [det, setDet] = useState<LlmDetection | null>(null);
  const [detecting, setDetecting] = useState(false);
  const [cfg, setCfg] = useState<ProviderCfg | null>(null);
  const [saving, setSaving] = useState(false);
  const [test, setTest] = useState<TestState>({ state: "idle" });
  const detectGen = useRef(0);
  const dirtyFields = useRef<Set<string>>(new Set());
  const taken = profile.providers.map((p) => p.id);

  useEffect(() => {
    return () => {
      detectGen.current += 1;
    };
  }, []);

  const patchUser: PatchUser = (p) => {
    for (const k of Object.keys(p)) dirtyFields.current.add(k);
    setCfg((c) => (c ? { ...c, ...p } : c));
  };

  const replaceUser: ReplaceUser = (f, fields) => {
    for (const k of fields) dirtyFields.current.add(k);
    setCfg((c) => (c ? f(c) : c));
  };

  const mergeDraft = (kind: Kind, suggested: ProviderCfg) => {
    setCfg((cur) => {
      if (!cur || cur.kind !== kind) return cur;
      if (kind === "local" && dirtyFields.current.has("flavor") && cur.flavor !== suggested.flavor) return cur;
      const next: ProviderCfg = { ...cur };
      const copyField = <K extends keyof ProviderCfg>(k: K) => {
        if (!dirtyFields.current.has(k)) next[k] = suggested[k];
      };
      for (const k of Object.keys(suggested) as (keyof ProviderCfg)[]) {
        copyField(k);
      }
      return next;
    });
  };

  const detect = async (kind: Kind, keepCfg = false) => {
    if (!b) return;
    const gen = ++detectGen.current;
    setDetecting(true);
    try {
      const d = await b.detectLlms();
      if (gen !== detectGen.current) return;
      setDet(d);
      if (!keepCfg) {
        mergeDraft(kind, draftFor(kind, d, taken));
      } else if (kind === "local" && d.ollama.reachable) {
        setCfg((cur) => {
          if (!cur || cur.kind !== "local" || cur.flavor !== "ollama") return cur;
          const next: ProviderCfg = { ...cur };
          if (!dirtyFields.current.has("base_url")) next.base_url = d.ollama.base_url;
          if (!dirtyFields.current.has("model_fast") && !cur.model_fast) next.model_fast = d.ollama.models[0];
          return next;
        });
      }
    } catch (e) {
      if (gen !== detectGen.current) return;
      toast(String(e), "error");
      if (!keepCfg) mergeDraft(kind, draftFor(kind, null, taken));
    } finally {
      if (gen === detectGen.current) setDetecting(false);
    }
  };

  const choose = (kind: Kind) => {
    detectGen.current += 1;
    dirtyFields.current = new Set();
    setDetecting(false);
    setCfg(draftFor(kind, null, taken));
    setDet(null);
    setStep(2);
    if (kind !== "api") void detect(kind);
  };

  const goBack = () => {
    detectGen.current += 1;
    setDetecting(false);
    setStep(1);
  };

  const save = async () => {
    if (!b || !cfg) return;
    const clean = cleanCfg(cfg);
    const err = validateCfg(clean, taken);
    if (err) return toast(err, "error");
    setSaving(true);
    try {
      await b.saveProfileJson({ ...profile, providers: [...profile.providers, clean] });
      setCfg(clean);
      toast(`Fournisseur ${clean.id} ajouté`, "ok");
      setStep(3);
      await refresh();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSaving(false);
    }
  };

  const runTest = async () => {
    if (!b || !cfg) return;
    setTest({ state: "running" });
    try {
      const u = await b.testProvider(cfg.id);
      setTest({ state: "ok", ms: u.latency_ms, model: u.model });
    } catch (e) {
      setTest({ state: "err", msg: String(e) });
    }
  };

  const validation = cfg ? validateCfg(cleanCfg(cfg), taken) : null;

  return (
    <Panel
      title="Ajouter un modèle"
      actions={
        step < 3 && (
          <button className="btn btn-sm btn-ghost" onClick={onClose}>
            Annuler
          </button>
        )
      }
    >
      <ol className="wiz-steps" aria-label="Étapes">
        {STEPS.map((label, i) => {
          const n = (i + 1) as Step;
          return (
            <li key={label} className={n < step ? "done" : n === step ? "cur" : ""} aria-current={n === step ? "step" : undefined}>
              <span>
                <span className="n">0{n}</span> {label}
              </span>
            </li>
          );
        })}
      </ol>

      {step === 1 && (
        <div className="wiz-types stagger">
          {TYPES.map((t) => (
            <button key={t.kind} type="button" className="wiz-type" onClick={() => choose(t.kind)}>
              <span className="glyph" aria-hidden="true">
                {t.glyph}
              </span>
              <b>{t.title}</b>
              <span className="sub">{t.sub}</span>
              <span className="ex">{t.ex}</span>
            </button>
          ))}
        </div>
      )}

      {step === 2 && cfg && (
        <form
          className="wiz-body"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          {cfg.kind === "local" && <LocalStep cfg={cfg} patchUser={patchUser} det={det} detecting={detecting} retry={() => detect("local", true)} />}
          {cfg.kind === "agent" && <AgentStep cfg={cfg} replaceUser={replaceUser} det={det} detecting={detecting} retry={() => detect("agent", true)} taken={taken} />}
          {cfg.kind === "api" && <ApiStep cfg={cfg} replaceUser={replaceUser} taken={taken} />}
          <ManualFields cfg={cfg} patchUser={patchUser} />
          {validation && <p className="wiz-err" role="alert">{validation}</p>}
          <div className="wiz-foot">
            <button type="button" className="btn" onClick={goBack}>
              ← Retour
            </button>
            <span className="grow" />
            <button className="btn btn-primary" disabled={!!validation || saving}>
              {saving ? "Enregistrement…" : "Enregistrer et continuer →"}
            </button>
          </div>
        </form>
      )}

      {step === 3 && cfg && (
        <div className="wiz-body">
          <div className="row">
            <span className="tag tag-ok">ajouté au profil</span>
            <b>{cfg.id}</b>
            <span className="tag">{KIND_LABEL[cfg.kind]}</span>
            {cfg.model_fast && <code className="muted">{cfg.model_fast}</code>}
          </div>
          {cfg.kind === "api" && (
            <div className="wiz-section">
              <span className="wiz-label">Clé API</span>
              <KeyInput provider={cfg.id} />
              <p className="hint">Écriture seule : la clé va directement dans le trousseau de l'OS et ne sera plus jamais affichée.</p>
            </div>
          )}
          {cfg.kind === "agent" && <p className="hint">L'app ne filtre pas le réseau de l'agent : c'est l'agent que tu as choisi qui contacte son fournisseur.</p>}
          <div className="wiz-section">
            <span className="wiz-label">Test</span>
            <div className="row">
              <button className="btn" onClick={runTest} disabled={test.state === "running"}>
                {test.state === "running" ? "Test…" : "Tester"}
              </button>
              <span aria-live="polite">
                {test.state === "running" && <span className="wiz-result wiz-busy">appel en cours…</span>}
                {test.state === "ok" && (
                  <span className="wiz-result ok">
                    ✓ répond en {test.ms} ms{test.model ? ` · ${test.model}` : ""}
                  </span>
                )}
                {test.state === "err" && <span className="wiz-result err">✕ {test.msg}</span>}
              </span>
            </div>
          </div>
          <div className="wiz-foot">
            <span className="hint">Le modèle est activé ; tu pourras le couper à tout moment depuis sa carte.</span>
            <span className="grow" />
            <button className="btn btn-primary" onClick={onClose}>
              Terminer
            </button>
          </div>
        </div>
      )}
    </Panel>
  );
}

type PatchUser = (p: Partial<ProviderCfg>) => void;
type ReplaceUser = (f: (c: ProviderCfg) => ProviderCfg, fields: (keyof ProviderCfg)[]) => void;

function LocalStep({ cfg, patchUser, det, detecting, retry }: { cfg: ProviderCfg; patchUser: PatchUser; det: LlmDetection | null; detecting: boolean; retry: () => void }) {
  const o = det?.ollama;
  return (
    <>
      <div className="wiz-section">
        <span className="wiz-label">Serveur</span>
        <div className="segmented" role="group" aria-label="Serveur local">
          {LOCAL_FLAVORS.map((f) => (
            <button
              key={f.id}
              type="button"
              aria-pressed={cfg.flavor === f.id}
              onClick={() => patchUser({ flavor: f.id, base_url: f.id === "ollama" ? o?.base_url || OLLAMA_URL : LMSTUDIO_URL })}
            >
              {f.label}
            </button>
          ))}
        </div>
      </div>
      {cfg.flavor === "ollama" && (
        <div className="wiz-section" aria-live="polite">
          <span className="wiz-label">Détection</span>
          {detecting ? (
            <span className="muted wiz-busy">Recherche d'Ollama sur la boucle locale…</span>
          ) : o?.reachable ? (
            <>
              <div className="row">
                <span className="tag tag-ok">Ollama répond</span>
                <code className="muted">{o.base_url}</code>
              </div>
              {o.models.length > 0 ? (
                <>
                  <span className="hint">Modèles installés : choisis le modèle rapide.</span>
                  <div className="row">
                    {o.models.map((m) => (
                      <button key={m} type="button" className={`chip${cfg.model_fast === m ? " on" : ""}`} aria-pressed={cfg.model_fast === m} onClick={() => patchUser({ model_fast: m })}>
                        {m}
                      </button>
                    ))}
                  </div>
                </>
              ) : (
                <span className="hint">
                  Aucun modèle installé. Télécharge-en un, par exemple <code className="wiz-cmd">ollama pull qwen3:4b</code>, puis réessaie.
                </span>
              )}
            </>
          ) : (
            <>
              <div className="row">
                <span className="tag tag-warn">Ollama injoignable</span>
                {o?.error && <span className="hint">{o.error}</span>}
              </div>
              <span className="hint">Démarre Ollama dans un terminal (ou ouvre l'app Ollama), puis réessaie :</span>
              <div className="row">
                <code className="wiz-cmd">ollama serve</code>
                <button type="button" className="btn btn-sm" onClick={retry}>
                  Réessayer
                </button>
              </div>
              <span className="hint">
                Pas encore installé ? <span className="mono">ollama.com</span> — ou choisis « OpenAI-compatible » pour LM Studio.
              </span>
            </>
          )}
        </div>
      )}
      {cfg.flavor !== "ollama" && <p className="hint">Démarre le serveur local de LM Studio (onglet Developer → Start server), puis renseigne le modèle chargé ci-dessous.</p>}
    </>
  );
}

function AgentStep({ cfg, replaceUser, det, detecting, retry, taken }: { cfg: ProviderCfg; replaceUser: ReplaceUser; det: LlmDetection | null; detecting: boolean; retry: () => void; taken: string[] }) {
  return (
    <div className="wiz-section" aria-live="polite">
      <span className="wiz-label">Agents trouvés dans le PATH</span>
      {detecting ? (
        <span className="muted wiz-busy">Recherche des agents CLI…</span>
      ) : det && det.agents.length > 0 ? (
        <div className="wiz-agents">
          {det.agents.map((a) => {
            const on = cfg.command === a.path;
            return (
              <button
                key={a.path}
                type="button"
                className="wiz-agent"
                aria-pressed={on}
                onClick={() => replaceUser(() => agentCfg(a.name, a.adapter, a.path, taken), ["id", "command", "adapter", "timeout_s"])}
              >
                <b>{a.name}</b>
                <code>{a.path}</code>
                <span className={`tag${on ? " tag-accent" : ""}`}>{ADAPTERS.find((x) => x.id === a.adapter)?.label ?? a.adapter}</span>
              </button>
            );
          })}
        </div>
      ) : (
        <div className="row">
          <span className="hint">Aucun agent connu (claude, codex, gemini, qwen) dans le PATH. Installe-le ou renseigne la commande ci-dessous.</span>
          <button type="button" className="btn btn-sm" onClick={retry}>
            Réessayer
          </button>
        </div>
      )}
    </div>
  );
}

function ApiStep({ cfg, replaceUser, taken }: { cfg: ProviderCfg; replaceUser: ReplaceUser; taken: string[] }) {
  return (
    <>
      <div className="wiz-section">
        <span className="wiz-label">Fournisseur</span>
        <div className="segmented" role="group" aria-label="Fournisseur API">
          {API_FLAVORS.map((f) => (
            <button key={f.id} type="button" aria-pressed={cfg.flavor === f.id} onClick={() => replaceUser((c) => withFlavor(c, f.id, taken), ["flavor", "id"])}>
              {f.label}
            </button>
          ))}
        </div>
      </div>
      <p className="hint">La clé se saisit à l'étape suivante, en écriture seule (trousseau de l'OS).</p>
    </>
  );
}

function ManualFields({ cfg, patchUser }: { cfg: ProviderCfg; patchUser: PatchUser }) {
  const set = (k: keyof ProviderCfg) => (e: { target: { value: string } }) => patchUser({ [k]: e.target.value });
  return (
    <fieldset className="form">
      <legend>Réglages</legend>
      <label>
        Identifiant
        <input value={cfg.id} onChange={set("id")} required pattern="[A-Za-z0-9_-]+" spellCheck={false} />
      </label>
      {cfg.kind !== "agent" && (
        <label>
          URL de base {cfg.kind === "api" && <span className="muted">(vide = officielle ; HTTPS obligatoire)</span>}
          <input value={cfg.base_url ?? ""} onChange={set("base_url")} placeholder={cfg.kind === "local" ? OLLAMA_URL : "https://…"} spellCheck={false} />
        </label>
      )}
      {cfg.kind === "agent" && (
        <>
          <label>
            Commande
            <input value={cfg.command ?? ""} onChange={set("command")} spellCheck={false} />
          </label>
          <label>
            Adaptateur
            <select value={cfg.adapter ?? "generic"} onChange={set("adapter")}>
              {ADAPTERS.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.label}
                </option>
              ))}
            </select>
          </label>
        </>
      )}
      <label>
        Modèle rapide
        <input value={cfg.model_fast ?? ""} onChange={set("model_fast")} placeholder={cfg.kind === "agent" ? "(défaut de l'agent)" : "identifiant du modèle"} spellCheck={false} />
      </label>
      <label>
        Modèle fort
        <input value={cfg.model_smart ?? ""} onChange={set("model_smart")} placeholder="(optionnel)" spellCheck={false} />
      </label>
    </fieldset>
  );
}

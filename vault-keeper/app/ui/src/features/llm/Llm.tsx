import { useEffect, useState } from "react";
import { fmtCost, fmtTokens, type ProfileJson, type ProviderCfg, type Usage } from "../../ipc/api";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";

const KIND_LABEL = { api: "API", local: "Local", agent: "Agent CLI" } as const;

/** Écran LLM : cartes fournisseurs (statut, tokens live, coût, budget, pause, test), ajout guidé. */
export function Llm() {
  const { b, status, toast, refresh } = useVk();
  const [usage, setUsage] = useState<Usage[]>([]);
  const [profile, setProfile] = useState<ProfileJson | null>(null);
  const [adding, setAdding] = useState<ProviderCfg["kind"] | null>(null);

  useEffect(() => {
    b?.recentUsage(200).then(setUsage);
    b?.profileJson().then(setProfile);
  }, [b, status]);

  const spark = (id: string) => {
    // tokens par minute sur les 30 dernières minutes
    const buckets = new Array(30).fill(0);
    const now = Date.now();
    for (const u of usage.filter((x) => x.provider === id)) {
      const age = Math.floor((now - new Date(u.at.replace(/([+-]\d{2})(\d{2})$/, "$1:$2")).getTime()) / 60000);
      if (age >= 0 && age < 30) buckets[29 - age] += u.input_tokens + u.output_tokens;
    }
    const max = Math.max(...buckets, 1);
    return buckets.map((v) => "▁▂▃▄▅▆▇█"[Math.min(7, Math.floor((v / max) * 7.99))]).join("");
  };

  return (
    <div className="stack">
      <Panel
        title="Fournisseurs"
        actions={
          <>
            <button className="btn btn-sm" onClick={() => setAdding("local")}>
              + Local
            </button>
            <button className="btn btn-sm" onClick={() => setAdding("api")}>
              + API
            </button>
            <button className="btn btn-sm" onClick={() => setAdding("agent")}>
              + Agent CLI
            </button>
          </>
        }
      >
        <div className="cards">
          {status?.providers.map((p) => {
            const cfg = profile?.providers.find((x) => x.id === p.id);
            return (
              <article key={p.id} className={`card ${p.paused ? "paused" : ""}`}>
                <header>
                  <b>{p.id}</b> <span className="tag">{KIND_LABEL[p.kind]}</span> {!p.has_key && <span className="tag tag-failed">clé manquante</span>}
                </header>
                <div className="muted">{p.model || "modèle non renseigné"}</div>
                <div className="spark" aria-label="tokens par minute (30 min)">
                  {spark(p.id)}
                </div>
                <dl className="kv">
                  <dt>Aujourd'hui</dt>
                  <dd>
                    {fmtTokens(p.tokens_today)} tok · {fmtCost(p.cost_today)} · {p.calls_today} appel(s)
                  </dd>
                  <dt>Ce mois</dt>
                  <dd>
                    {fmtTokens(p.tokens_month)} tok · {fmtCost(p.cost_month)}
                  </dd>
                  {cfg?.budget && (
                    <>
                      <dt>Budget</dt>
                      <dd>
                        {cfg.budget.daily_tokens ? `${fmtTokens(cfg.budget.daily_tokens)} tok/j ` : ""}
                        {cfg.budget.monthly_cost ? `${fmtCost(cfg.budget.monthly_cost)}/mois ` : ""}({cfg.budget.mode})
                      </dd>
                    </>
                  )}
                </dl>
                {p.kind === "agent" && <p className="hint">L'app ne filtre pas le réseau de l'agent : c'est l'agent que tu as choisi qui contacte son fournisseur.</p>}
                <footer className="row">
                  <button className="btn btn-sm" onClick={() => b!.setPause({ scope: "provider", id: p.id }, !p.paused)}>
                    {p.paused ? "▶ Reprendre" : "⏸ Pause"}
                  </button>
                  <button
                    className="btn btn-sm"
                    onClick={() =>
                      b!
                        .testProvider(p.id)
                        .then((u) => toast(`${p.id} répond en ${u.latency_ms} ms`, "ok"))
                        .catch((e) => toast(`${p.id} : ${e}`, "error"))
                    }
                  >
                    Tester
                  </button>
                  {p.kind === "api" && <KeyInput provider={p.id} />}
                </footer>
              </article>
            );
          })}
        </div>
      </Panel>
      {adding && profile && (
        <AddProvider
          kind={adding}
          onCancel={() => setAdding(null)}
          onSave={async (pc) => {
            try {
              await b!.saveProfileJson({ ...profile, providers: [...profile.providers, pc] });
              toast(`Fournisseur ${pc.id} ajouté`, "ok");
              setAdding(null);
              refresh();
            } catch (e) {
              toast(String(e), "error");
            }
          }}
        />
      )}
    </div>
  );
}

/** Champ ÉCRITURE SEULE : la clé part au trousseau et ne revient jamais à l'interface. */
function KeyInput({ provider }: { provider: string }) {
  const { b, toast, refresh } = useVk();
  const [v, setV] = useState("");
  return (
    <form
      className="row"
      onSubmit={(e) => {
        e.preventDefault();
        b!
          .setSecret(provider, v)
          .then(() => {
            setV("");
            toast("Clé enregistrée dans le trousseau de l'OS", "ok");
            refresh();
          })
          .catch((err) => toast(String(err), "error"));
      }}
    >
      <input type="password" autoComplete="off" spellCheck={false} placeholder="clé API" value={v} onChange={(e) => setV(e.target.value)} aria-label={`Clé API ${provider}`} />
      <button className="btn btn-sm" disabled={!v}>
        Enregistrer
      </button>
    </form>
  );
}

function AddProvider({ kind, onSave, onCancel }: { kind: ProviderCfg["kind"]; onSave: (p: ProviderCfg) => void; onCancel: () => void }) {
  const [p, setP] = useState<ProviderCfg>({
    id: kind === "local" ? "ollama" : kind === "api" ? "anthropic" : "claude-cli",
    kind,
    flavor: kind === "local" ? "ollama" : kind === "api" ? "anthropic" : undefined,
    base_url: kind === "local" ? "http://127.0.0.1:11434" : undefined,
    command: kind === "agent" ? "claude" : undefined,
    adapter: kind === "agent" ? "claude-code" : undefined,
    timeout_s: 120,
  });
  const set = (k: keyof ProviderCfg, v: string) => setP({ ...p, [k]: v || undefined });
  return (
    <Panel title={`Ajouter un fournisseur ${KIND_LABEL[kind]}`}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          onSave(p);
        }}
      >
        <label>
          Identifiant <input value={p.id} onChange={(e) => setP({ ...p, id: e.target.value })} required pattern="[A-Za-z0-9_-]+" />
        </label>
        {kind !== "agent" && (
          <label>
            Type d'API
            <select value={p.flavor} onChange={(e) => set("flavor", e.target.value)}>
              {kind === "local" ? (
                <>
                  <option value="ollama">Ollama</option>
                  <option value="openai">OpenAI-compatible (LM Studio, llama.cpp)</option>
                </>
              ) : (
                <>
                  <option value="anthropic">Anthropic</option>
                  <option value="openai">OpenAI</option>
                  <option value="mistral">Mistral</option>
                  <option value="groq">Groq</option>
                  <option value="openrouter">OpenRouter</option>
                </>
              )}
            </select>
          </label>
        )}
        {kind !== "agent" && (
          <label>
            URL de base {kind === "api" && <span className="muted">(vide = URL officielle ; HTTPS obligatoire)</span>}
            <input value={p.base_url ?? ""} onChange={(e) => set("base_url", e.target.value)} placeholder={kind === "local" ? "http://127.0.0.1:11434" : "https://…"} />
          </label>
        )}
        {kind === "agent" && (
          <>
            <label>
              Commande <input value={p.command ?? ""} onChange={(e) => set("command", e.target.value)} />
            </label>
            <label>
              Adaptateur
              <select value={p.adapter} onChange={(e) => set("adapter", e.target.value)}>
                <option value="claude-code">Claude Code</option>
                <option value="codex">Codex</option>
                <option value="gemini">Gemini CLI</option>
                <option value="generic">Générique (stdin → JSON)</option>
              </select>
            </label>
          </>
        )}
        <label>
          Modèle rapide <input value={p.model_fast ?? ""} onChange={(e) => set("model_fast", e.target.value)} placeholder="identifiant du modèle" />
        </label>
        <label>
          Modèle fort <input value={p.model_smart ?? ""} onChange={(e) => set("model_smart", e.target.value)} placeholder="(optionnel)" />
        </label>
        <div className="row">
          <button className="btn btn-primary">Ajouter</button>
          <button type="button" className="btn" onClick={onCancel}>
            Annuler
          </button>
        </div>
        {kind === "api" && <p className="hint">La clé se saisit ensuite sur la carte du fournisseur ; elle est rangée dans le trousseau de l'OS.</p>}
      </form>
    </Panel>
  );
}

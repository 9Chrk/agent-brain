import { useEffect, useState, type CSSProperties } from "react";
import { fmtCost, fmtTokens, type ProfileJson, type Usage } from "../../ipc/api";
import type { ProviderStatus } from "../../ipc/generated/ProviderStatus";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";
import { Help } from "../../components/Help";
import { KIND_LABEL, sortByPriority, summarize, toHeights, tokenBuckets } from "./model";
import { KeyInput } from "./KeyInput";
import { AddWizard } from "./AddWizard";
import "./llm.css";

/** Écran « Modèles » : compteurs du jour, fournisseurs par ordre de priorité, assistant d'ajout en 3 étapes. */
export function Llm() {
  const { b, status } = useVk();
  const [usage, setUsage] = useState<Usage[]>([]);
  const [profile, setProfile] = useState<ProfileJson | null>(null);
  const [adding, setAdding] = useState(false);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    if (!b) return;
    b.recentUsage(200).then(setUsage).catch(() => {});
    b.profileJson().then(setProfile).catch(() => {});
    setNow(Date.now());
  }, [b, status]);

  const providers = sortByPriority(status?.providers ?? []);
  const sum = summarize(providers);

  return (
    <div className="stack stagger">
      <div className="llm-stats" role="group" aria-label="Aujourd'hui">
        <div className="stat">
          <span className="l">Actifs</span>
          <span className="v">
            {sum.active}
            <span className="muted" style={{ fontSize: 16 }}>
              {" "}
              / {sum.total}
            </span>
          </span>
          <span className="d">fournisseurs prêts</span>
        </div>
        <div className="stat">
          <span className="l">Tokens <Help term="token" /></span>
          <span className="v">{fmtTokens(sum.tokens)}</span>
          <span className="d">aujourd'hui</span>
        </div>
        <div className="stat">
          <span className="l">Coût</span>
          <span className="v">{fmtCost(sum.cost)}</span>
          <span className="d">aujourd'hui (estimé)</span>
        </div>
        <div className="stat">
          <span className="l">Appels</span>
          <span className="v">{sum.calls}</span>
          <span className="d">aujourd'hui</span>
        </div>
      </div>

      {adding && profile && <AddWizard profile={profile} onClose={() => setAdding(false)} />}

      <Panel
        plain
        title="Fournisseurs"
        help="fournisseur"
        actions={
          !adding && (
            <button className="btn btn-sm btn-accent" onClick={() => setAdding(true)} disabled={!profile}>
              + Ajouter un modèle
            </button>
          )
        }
      >
        {providers.length === 0 ? (
          <div className="empty-state">
            <pre aria-hidden="true">{"⣿⣀⣿\n⠿⠀⠿"}</pre>
            <b>Aucun modèle configuré</b>
            <span>Ajoute un modèle local, une API ou un agent CLI : l'assistant détecte ce qui est déjà installé.</span>
            {!adding && (
              <button className="btn btn-primary" onClick={() => setAdding(true)} disabled={!profile}>
                Ajouter un modèle
              </button>
            )}
          </div>
        ) : (
          <div className="cards">
            {providers.map((p, i) => (
              <ProviderCard key={p.id} p={p} rank={i + 1} usage={usage} now={now} profile={profile} />
            ))}
          </div>
        )}
        <p className="hint" style={{ marginTop: 12 }}>
          Ordre = priorité (plus petit d'abord, à type égal). Un fournisseur désactivé est ignoré par la sélection et le routage.
        </p>
      </Panel>
    </div>
  );
}

function ProviderCard({ p, rank, usage, now, profile }: { p: ProviderStatus; rank: number; usage: Usage[]; now: number; profile: ProfileJson | null }) {
  const { b, toast, refresh } = useVk();
  const [confirmingKey, setConfirmingKey] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [removing, setRemoving] = useState(false);
  const cfg = profile?.providers.find((x) => x.id === p.id);
  const buckets = tokenBuckets(usage, p.id, now);
  const heights = toHeights(buckets);
  const lastHalfHour = buckets.reduce((s, x) => s + x, 0);

  const toggle = () =>
    b
      ?.toggleProvider(p.id, !p.enabled)
      .then(() => {
        toast(`${p.id} ${p.enabled ? "désactivé" : "activé"}`, "ok");
        return refresh();
      })
      .catch((e) => toast(String(e), "error"));

  const pause = () =>
    b
      ?.setPause({ scope: "provider", id: p.id }, !p.paused)
      .then(() => refresh())
      .catch((e) => toast(String(e), "error"));

  const test = () =>
    b
      ?.testProvider(p.id)
      .then((u) => toast(`${p.id} répond en ${u.latency_ms} ms`, "ok"))
      .catch((e) => toast(`${p.id} : ${e}`, "error"));

  const confirmBinding = () => {
    if (!b || confirmingKey) return;
    setConfirmingKey(true);
    b.confirmSecretBinding(p.id)
      .then(() => {
        toast(`Clé confirmée pour ${p.id}`, "ok");
        return refresh();
      })
      .catch((e) => toast(String(e), "error"))
      .finally(() => setConfirmingKey(false));
  };

  const doRemove = (deleteSecret: boolean) => {
    if (!b || removing) return;
    setRemoving(true);
    b.removeProvider(p.id, deleteSecret)
      .then(() => {
        setConfirmRemove(false);
        toast(
          deleteSecret
            ? `${p.id} retiré et clé API supprimée du trousseau`
            : `${p.id} retiré${p.kind === "api" ? " (clé conservée dans le trousseau)" : ""}`,
          "ok",
        );
        return refresh();
      })
      .catch((e) => toast(String(e), "error"))
      .finally(() => setRemoving(false));
  };

  const keyError = p.kind === "api" ? p.key_error : null;
  const missingKey = p.kind === "api" && !p.has_key && !keyError;
  const showPause = p.enabled || p.paused;
  return (
    <article className={`card llm-card${p.enabled ? "" : " off"}${p.paused ? " paused" : ""}`}>
      <header className="llm-head">
        <span className="llm-idx" title={`priorité ${p.priority}`}>
          #{rank}
        </span>
        <b className="llm-id">{p.id}</b>
        <span className="tag">{KIND_LABEL[p.kind]}</span>
        <button
          type="button"
          className="switch"
          role="switch"
          aria-checked={p.enabled}
          aria-label={`${p.enabled ? "Désactiver" : "Activer"} ${p.id}`}
          title={p.enabled ? "Activé" : "Désactivé"}
          onClick={toggle}
        />
      </header>
      <div className="llm-meta-row">
        <div className="llm-model">{p.model || "modèle non renseigné"}</div>
        {(keyError || missingKey || p.key_needs_confirm || (p.paused && p.enabled)) && (
          <div className="llm-badges">
            {keyError && (
              <span className="tag tag-warn" title={keyError}>
                trousseau indisponible
              </span>
            )}
            {missingKey && <span className="tag tag-danger">clé manquante</span>}
            {p.key_needs_confirm && <span className="tag tag-warn">clé à confirmer</span>}
            {p.paused && p.enabled && <span className="tag tag-warn">en pause</span>}
          </div>
        )}
      </div>
      {keyError && (
        <div className="callout warn" role="alert">
          Trousseau indisponible : {keyError}
        </div>
      )}
      {p.key_needs_confirm && (
        <div className="callout warn" role="alert">
          <p>
            L'origine ou le protocole de <b>{p.id}</b> a changé depuis l'enregistrement de sa clé API. Vérifie la configuration avant de confirmer.
          </p>
          <button type="button" className="btn btn-sm" disabled={confirmingKey} onClick={confirmBinding}>
            {confirmingKey ? "Confirmation…" : "Confirmer la clé"}
          </button>
        </div>
      )}
      <div className="llm-spark">
        <span className="dots" role="img" aria-label={`${fmtTokens(lastHalfHour)} tokens sur les 30 dernières minutes`}>
          {heights.map((h, i) => (
            <i key={i} className={h === 0 ? "cold" : undefined} style={{ "--h": h } as CSSProperties} />
          ))}
        </span>
        <span className="l">
          tok/min
          <br />
          30 min
        </span>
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
            <dt>
              Budget <Help term="budget" />
            </dt>
            <dd>
              {cfg.budget.daily_tokens ? `${fmtTokens(cfg.budget.daily_tokens)} tok/j ` : ""}
              {cfg.budget.monthly_cost ? `${fmtCost(cfg.budget.monthly_cost)}/mois ` : ""}({cfg.budget.mode === "hard" ? "strict" : "souple"})
            </dd>
          </>
        )}
      </dl>
      {p.kind === "agent" && <p className="hint">L'app ne filtre pas le réseau de l'agent : c'est l'agent que tu as choisi qui contacte son fournisseur.</p>}
      <footer className="row" style={{ flexWrap: "wrap", gap: 6 }}>
        {showPause && (
          <button className="btn btn-sm" onClick={pause} disabled={!p.enabled && !p.paused}>
            {p.paused ? "▶ Reprendre" : "⏸ Pause"}
          </button>
        )}
        <button className="btn btn-sm" onClick={test} disabled={!p.enabled || missingKey || !!keyError || p.key_needs_confirm}>
          Tester
        </button>
        {p.kind === "api" && <KeyInput provider={p.id} />}
        {confirmRemove ? (
          <span className="row" role="alertdialog" aria-label={`Supprimer ${p.id}`} style={{ flexWrap: "wrap", gap: 6 }}>
            <span className="muted">Retirer {p.id} ?</span>
            {p.kind === "api" ? (
              <>
                <button type="button" className="btn btn-sm" disabled={removing} onClick={() => doRemove(false)}>
                  Retirer (garder la clé)
                </button>
                <button type="button" className="btn btn-sm btn-danger" disabled={removing} onClick={() => doRemove(true)}>
                  Retirer et supprimer la clé
                </button>
              </>
            ) : (
              <button type="button" className="btn btn-sm btn-danger" disabled={removing} onClick={() => doRemove(false)}>
                Confirmer
              </button>
            )}
            <button type="button" className="btn btn-sm btn-ghost" disabled={removing} onClick={() => setConfirmRemove(false)}>
              Annuler
            </button>
          </span>
        ) : (
          <button type="button" className="btn btn-sm btn-ghost danger-text" onClick={() => setConfirmRemove(true)}>
            Supprimer
          </button>
        )}
      </footer>
    </article>
  );
}

// Écran Machine (lot E1) : état thermique, charge CPU, profil de régulation et bridage appliqué.
import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import type { ScreenProps } from "../../nav";
import type { ThermalMode, ThermalStatus } from "../../ipc/api";
import { Panel } from "../../components/ui";
import { Icon } from "../../components/Icon";
import { useVk } from "../../store";
import {
  arcDash,
  arcPath,
  barHeight,
  clampPct,
  formatCooldown,
  gaugeTicks,
  HISTORY_CAP,
  LEVEL,
  loadTone,
  MODES,
  modeLabel,
  POLL_MS,
  powerLabel,
  powerTone,
  pushCapped,
  REGIME,
  type Tone,
} from "./model";
import "./machine.css";

interface Point {
  id: number;
  pct: number | null;
}

const GAUGE = { cx: 120, cy: 122, r: 90 };
const TICKS = gaugeTicks(GAUGE, 20, 5);
const ARC = arcPath(GAUGE);

const tone = (t: Tone) => `mc-tone-${t}`;
/** Pastille d'état assortie à la tonalité (le texte du libellé porte l'état : jamais la couleur seule). */
const TAG: Record<Tone, string> = { ok: "tag-ok", warn: "tag-warn", danger: "tag-danger", accent: "tag-accent", muted: "" };
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function Machine(_: ScreenProps) {
  const { b, toast } = useVk();
  const [st, setSt] = useState<ThermalStatus | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [hist, setHist] = useState<Point[]>([]);
  const [busy, setBusy] = useState<ThermalMode | null>(null);
  const seq = useRef(0);

  const record = useCallback((s: ThermalStatus) => {
    setSt(s);
    setErr(null);
    const pct = clampPct(s.sample?.cpu_load ?? s.cpu_load_smoothed);
    setHist((h) => pushCapped(h, { id: seq.current++, pct }, HISTORY_CAP));
  }, []);

  useEffect(() => {
    if (!b) return;
    let alive = true;
    let inflight = false;
    const tick = async () => {
      if (inflight) return;
      inflight = true;
      try {
        const s = await b.thermalStatus();
        if (alive) record(s);
      } catch (e) {
        if (alive) setErr(String(e));
      } finally {
        inflight = false;
      }
    };
    void tick();
    const id = window.setInterval(tick, POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [b, record]);

  const choose = async (mode: ThermalMode) => {
    if (!b || busy || st?.mode === mode) return;
    setBusy(mode);
    try {
      const s = await b.setThermalMode(mode);
      setSt(s);
      toast(`Profil ${modeLabel(mode)} — ${REGIME[s.regime].label.toLowerCase()} (${s.reason})`, "ok");
    } catch (e) {
      toast(`Changement de profil impossible : ${String(e)}`, "error");
    } finally {
      setBusy(null);
    }
  };

  const load = clampPct(st?.cpu_load_smoothed ?? st?.sample?.cpu_load ?? null);
  const dash = arcDash(GAUGE, load);
  const lt = loadTone(load);
  const sample = st?.sample ?? null;
  const level = LEVEL[sample?.thermal ?? "unknown"];
  const regime = st ? REGIME[st.regime] : null;
  const th = st?.throttle;
  const pad = Math.max(0, HISTORY_CAP - hist.length);

  return (
    <div className="stack stagger mc">
      {err && !st && <p className="hint mc-tone-danger" role="alert">Sonde indisponible : {err}</p>}

      <Panel title="Instrument" actions={<span className="mc-live" aria-hidden="true">● {POLL_MS / 1000} s</span>}>
        <div className="mc-hero">
          <figure className="mc-gauge" aria-label={load == null ? "Charge CPU inconnue" : `Charge CPU lissée : ${Math.round(load)} %`}>
            <svg viewBox="0 0 240 136" role="img" aria-hidden="true">
              {TICKS.map((t) => (
                <line key={t.pct} x1={t.x1} y1={t.y1} x2={t.x2} y2={t.y2} className={t.major ? "mc-tick major" : "mc-tick"} />
              ))}
              <path d={ARC} className="mc-track" />
              <path
                d={ARC}
                className={`mc-fill ${tone(lt)}`}
                style={{ strokeDasharray: dash.dasharray, strokeDashoffset: dash.dashoffset }}
              />
            </svg>
            <figcaption className="stat mc-readout">
              <span className={`v ${load != null && lt !== "accent" ? tone(lt) : ""}`}>
                {load == null ? "—" : Math.round(load)}
                <small>%</small>
              </span>
              <span className="l">Charge CPU</span>
              <span className="d">lissée · brute {sample?.cpu_load == null ? "—" : `${Math.round(sample.cpu_load)} %`}</span>
            </figcaption>
          </figure>

          <div className="mc-tiles">
            <div className="stat">
              <span className="l">État thermique</span>
              <span className={`v ${tone(level.tone)}`}>{level.label}</span>
              <span className="d">{level.note}</span>
            </div>
            <div className="stat">
              <span className="l">Alimentation</span>
              <span className={`v ${tone(sample ? powerTone(sample.power, sample.battery_percent) : "muted")}`}>
                {sample ? powerLabel(sample.power, sample.battery_percent) : "—"}
              </span>
              <span className="d">{sample?.power === "battery" ? "échantillon toutes les 15 s" : "échantillon toutes les 5 s"}</span>
            </div>
            <div className="stat">
              <span className="l">Cœurs logiques</span>
              <span className="v">{sample?.logical_cores ?? "—"}</span>
              <span className="d">vus par l'OS</span>
            </div>
            <div className="stat">
              <span className="l">Régime</span>
              <span className={`v ${regime ? tone(regime.tone) : ""}`}>{regime?.label ?? "—"}</span>
              <span className="d">{regime?.note ?? "en attente de la sonde"}</span>
            </div>
          </div>
        </div>

        <div className="mc-history">
          <div className="row mc-history-head">
            <span className="mc-label">Historique CPU</span>
            <span className="hint">{hist.length} × {POLL_MS / 1000} s · récent à droite</span>
          </div>
          <span className="dots mc-dots" aria-label={`Historique de la charge CPU, ${hist.length} échantillons`} role="img">
            {Array.from({ length: pad }, (_, i) => (
              <i key={`p${i}`} className="cold mc-pad" style={{ "--h": 0 } as CSSProperties} />
            ))}
            {hist.map((p) => (
              <i
                key={p.id}
                className={p.pct == null ? "cold" : p.pct >= 85 ? "mc-hot" : undefined}
                style={{ "--h": barHeight(p.pct) } as CSSProperties}
                title={p.pct == null ? "inconnu" : `${Math.round(p.pct)} %`}
              />
            ))}
          </span>
        </div>
      </Panel>

      <Panel title="Profil de régulation" help="thermique" tour="machine-modes" actions={busy ? <span className="hint">Application…</span> : undefined}>
        <div className="mc-modes" role="radiogroup" aria-label="Profil de régulation" aria-busy={busy != null}>
          {MODES.map((m) => {
            const on = st?.mode === m.id;
            return (
              <label key={m.id} className={`mc-mode${on ? " on" : ""}${st ? "" : " off"}`}>
                <input
                  type="radio"
                  name="mc-mode"
                  value={m.id}
                  checked={on}
                  disabled={!st}
                  onChange={() => void choose(m.id)}
                />
                <span className="mc-mode-head">
                  <span className="mc-radio" aria-hidden="true" />
                  <span className="mc-mode-name">{m.label}</span>
                </span>
                <span className="mc-mode-desc">{m.explain}</span>
              </label>
            );
          })}
        </div>
        <p className="hint mc-modes-foot">Un changement de profil s'applique tout de suite ; le retour au calme attend 60 s.</p>
      </Panel>

      <Panel
        title="Bridage appliqué"
        actions={regime ? <span className={`tag ${TAG[regime.tone]}`}>{regime.label}</span> : undefined}
      >
        <p className="mc-cause">
          <span className="mc-cause-k">Cause</span>
          <span>{st?.reason ?? "en attente de la sonde…"}</span>
        </p>
        <dl className="mc-limits">
          <div className={th?.max_concurrent_jobs === 0 ? "mc-limit-alert" : undefined}>
            <dt>Jobs simultanés</dt>
            <dd className="mc-limit-v">{th ? th.max_concurrent_jobs : "—"}</dd>
            <dd className="mc-limit-d">{th?.max_concurrent_jobs === 0 ? "aucun ne démarre" : "en parallèle, au plus"}</dd>
          </div>
          <div>
            <dt>LLM local</dt>
            <dd className="mc-limit-v">
              {th ? (
                <span className={`tag ${th.local_llm_paused ? "tag-danger" : "tag-ok"}`}>{th.local_llm_paused ? "En pause" : "Actif"}</span>
              ) : (
                "—"
              )}
            </dd>
            <dd className="mc-limit-d">{th?.local_llm_paused ? "reprend au calme" : "via Ollama"}</dd>
          </div>
          <div>
            <dt>Pause entre jobs</dt>
            <dd className="mc-limit-v">{th ? cap(formatCooldown(th.cooldown_ms)) : "—"}</dd>
            <dd className="mc-limit-d">temps de refroidissement</dd>
          </div>
          <div>
            <dt>Threads Ollama</dt>
            <dd className="mc-limit-v">{th ? (th.local.num_thread ?? "Par défaut") : "—"}</dd>
            <dd className="mc-limit-d mono">num_thread</dd>
          </div>
          <div>
            <dt>Contexte Ollama</dt>
            <dd className="mc-limit-v">{th ? (th.local.num_ctx?.toLocaleString("fr-FR") ?? "Par défaut") : "—"}</dd>
            <dd className="mc-limit-d mono">num_ctx</dd>
          </div>
        </dl>
      </Panel>

      <p className="mc-note">
        <Icon name="info" size={15} />
        <span>
          {st && !st.fan_speed_readable
            ? "La vitesse des ventilateurs n'est pas lisible sans droits administrateur sur Apple Silicon (ni de façon portable ailleurs). Vault Keeper se fonde sur l'état thermique rapporté par l'OS, la charge CPU et l'alimentation."
            : "Vault Keeper se fonde sur l'état thermique rapporté par l'OS, la charge CPU et l'alimentation."}
        </span>
      </p>
    </div>
  );
}

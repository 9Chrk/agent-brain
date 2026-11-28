import { useEffect, useState } from "react";
import { useVk, type FeedItem } from "../store";
import { Icon, type IconName } from "./Icon";
import { useNotifications } from "../features/notifications/NotificationsProvider";
import { MAX_TOASTS, toastDetail, toastTitle } from "../features/notifications/burst";

const ICON: Record<FeedItem["level"], IconName> = { ok: "ok", error: "error", warn: "warn", info: "info" };
const hhmm = (at: number) => new Date(at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

/** Durée d'un tour du ticker (s) : lent et lisible, ~14 s par entrée, jamais moins de 90 s. */
export const tickerDuration = (n: number) => Math.max(90, n * 14);

/** Libellé du segment fixe de la barre d'état : « 208 échecs · voir » (null si 0). */
export const failSegment = (n: number): string | null => (n > 0 ? `${n} ${n > 1 ? "échecs" : "échec"} · voir` : null);

/**
 * Barre d'état : un segment fixe « N échecs · voir » (ouvre le tiroir), puis le journal
 * (info / ok uniquement) qui défile. Monochrome et atténué : aucune erreur brute ici.
 */
export function Ticker() {
  const { feed, status } = useVk();
  const { failures, openCenter } = useNotifications();
  const items = feed.filter((f) => f.level === "info" || f.level === "ok").slice(0, 14);
  const idle = items.length === 0;
  const seg = failSegment(failures);
  return (
    <footer className={`ticker${idle ? " is-idle" : ""}`} aria-label="Journal en direct">
      {seg && (
        <button className="ticker-fail" onClick={() => openCenter(undefined, "error")}>
          <span aria-hidden="true">⨯</span> {seg}
        </button>
      )}
      <div className="ticker-roll">
        <div className="ticker-track" style={{ ["--ticker-dur" as string]: `${tickerDuration(items.length)}s` }}>
          {idle ? (
            <span>
              <b>·</b>
              {status ? `veille · ${status.vaults.length} coffre(s) · ${status.providers.length} modèle(s) · rien en cours` : "connexion au cœur…"}
            </span>
          ) : (
            items.map((f) => (
              <span key={f.at + f.text}>
                <b>·</b>
                {hhmm(f.at)} {f.text}
              </span>
            ))
          )}
        </div>
      </div>
    </footer>
  );
}

/** Notifications éphémères : message d'action annulable, toasts d'échec groupés, puis le journal hors échecs (3 au plus). */
export function Toasts() {
  const { feed } = useVk();
  const { toasts, flash, dismissToast, dismissFlash, openCenter, holdToasts } = useNotifications();
  const [, setTick] = useState(0);
  const now = Date.now();
  const live = feed.filter((f) => f.level !== "info" && now - f.at < (f.action ? 7000 : 4500));
  useEffect(() => {
    if (live.length === 0) return;
    const nextExpiry = Math.min(...live.map((f) => f.at + (f.action ? 7000 : 4500) - Date.now()));
    const id = window.setTimeout(() => setTick((n) => n + 1), Math.max(50, nextExpiry + 20));
    return () => window.clearTimeout(id);
  }, [live.length, feed]);
  const room = Math.max(0, MAX_TOASTS - toasts.length - (flash ? 1 : 0));
  return (
    <div
      className="toasts"
      role="status"
      aria-live="polite"
      onMouseEnter={() => holdToasts(true)}
      onMouseLeave={() => holdToasts(false)}
      onFocus={() => holdToasts(true)}
      onBlur={() => holdToasts(false)}
    >
      {flash && (
        <div className={`toast toast-${flash.level}`}>
          <Icon name={flash.level === "error" ? "error" : "ok"} size={16} className="glyph" />
          <span className="toast-body">{flash.text}</span>
          {flash.undo && (
            <button className="toast-act" onClick={flash.undo}>
              Annuler
            </button>
          )}
          <button className="toast-close" aria-label="Fermer" onClick={dismissFlash}>
            ×
          </button>
        </div>
      )}
      {toasts.map((t) => (
        <div key={t.id} className="toast toast-fail">
          <Icon name="error" size={16} className="glyph" />
          <span className="toast-body">
            <span>{toastTitle(t)}</span>
            {toastDetail(t) && <span className="toast-detail">{toastDetail(t)}</span>}
          </span>
          <button className="toast-act" onClick={() => openCenter(t.key || undefined)}>
            Voir
          </button>
          <button className="toast-close" aria-label="Fermer" onClick={() => dismissToast(t.id)}>
            ×
          </button>
        </div>
      ))}
      {live.slice(0, room).map((f) => (
        <div key={f.at + f.text} className={`toast toast-${f.level}`}>
          <Icon name={ICON[f.level]} size={16} className="glyph" />
          <span className="toast-body">{f.text}</span>
          {f.action && (
            <button className="toast-act" onClick={f.action.run}>
              {f.action.label}
            </button>
          )}
        </div>
      ))}
    </div>
  );
}

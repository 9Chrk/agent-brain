import { useEffect, useState } from "react";
import { useVk, type FeedItem } from "../store";
import { Icon, type IconName } from "./Icon";

const ICON: Record<FeedItem["level"], IconName> = { ok: "ok", error: "error", warn: "warn", info: "info" };
const hhmm = (at: number) => new Date(at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

/** Durée d'un tour du ticker (s) : lent et lisible, ~14 s par entrée, jamais moins de 90 s. */
export const tickerDuration = (n: number) => Math.max(90, n * 14);

/**
 * Ticker du journal en pied d'écran : l'app « respire » même quand on ne la regarde pas.
 * Monochrome et atténué (lot B2) : aucune couleur de niveau, les toasts portent les alertes.
 */
export function Ticker() {
  const { feed, status } = useVk();
  const items = feed.slice(0, 14);
  const idle = items.length === 0;
  return (
    <footer className="ticker" aria-label="Journal en direct">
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
    </footer>
  );
}

/** Notifications éphémères (4 s) : les 3 derniers événements importants. */
export function Toasts() {
  const { feed } = useVk();
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  const live = feed.filter((f) => f.level !== "info" && now - f.at < 4500).slice(0, 3);
  return (
    <div className="toasts" role="status" aria-live="polite">
      {live.map((f) => (
        <div key={f.at + f.text} className={`toast toast-${f.level}`}>
          <Icon name={ICON[f.level]} size={16} className="glyph" />
          <span>{f.text}</span>
        </div>
      ))}
    </div>
  );
}

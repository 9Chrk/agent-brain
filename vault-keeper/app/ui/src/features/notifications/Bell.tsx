// Cloche de la barre du haut : compteur, aria-label, annonce `polite` limitée à une par 5 s (§3.9).
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { useNotifications } from "./NotificationsProvider";

export const ANNOUNCE_MS = 5000;

export function Bell() {
  const { open, unseen, centerOpen, openCenter, closeCenter } = useNotifications();
  const label = `Notifications : ${open} à traiter, ${unseen} ${unseen > 1 ? "nouvelles" : "nouvelle"}`;
  const [said, setSaid] = useState(label);
  const last = useRef(0);
  useEffect(() => {
    const wait = Math.max(0, last.current + ANNOUNCE_MS - Date.now());
    const id = window.setTimeout(() => {
      last.current = Date.now();
      setSaid(label);
    }, wait);
    return () => window.clearTimeout(id);
  }, [label]);
  return (
    <>
      <button
        className={`btn btn-ghost nbell${unseen ? " hot" : ""}`}
        aria-label={label}
        title="Notifications (⌘⇧N)"
        aria-haspopup="dialog"
        aria-expanded={centerOpen}
        onClick={() => (centerOpen ? closeCenter() : openCenter())}
      >
        <Icon name="bell" size={15} />
        {open > 0 && <span className="nbell-n">{open}</span>}
      </button>
      <span className="sr-only" role="status" aria-live="polite">{said}</span>
    </>
  );
}

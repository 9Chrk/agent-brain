// Tiroir « Notifications » (docs/design/notifications.md §3.3, §3.4, §3.9, §3.10).
import { useEffect, useMemo, useRef, useState, type KeyboardEvent as RKeyboardEvent } from "react";
import type { ScreenId } from "../../nav";
import { useNotifications } from "./NotificationsProvider";
import {
  counterLabel, filterGroups, groupSubtitle, levelCounts, type LevelFilter, type Notice, type NoticeGroup,
} from "./group";
import type { ActionId } from "./signature";

const PAGE = 50;
const FILTERS: Array<{ id: LevelFilter; label: string }> = [
  { id: "all", label: "Tout" },
  { id: "error", label: "Erreurs" },
  { id: "info", label: "Infos" },
];
const LINKS: Partial<Record<ActionId, { label: string; screen: ScreenId }>> = {
  open_models: { label: "Ouvrir Modèles", screen: "models" },
  open_vaults: { label: "Ouvrir Coffres", screen: "vaults" },
  open_routing: { label: "Ouvrir Aiguillage", screen: "routing" },
};

const hhmm = (at: number) => new Date(at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
/** « il y a 2 min » sous une heure, sinon l'heure. */
export function whenLabel(at: number, now = Date.now()): string {
  const m = Math.floor((now - at) / 60000);
  if (m < 1) return "à l'instant";
  return m < 60 ? `il y a ${m} min` : hhmm(at);
}

const FOCUSABLE = 'button:not([disabled]), [href], [tabindex]:not([tabindex="-1"])';

export function NotificationCenter({ go }: { go?: (s: ScreenId) => void }) {
  const ctx = useNotifications();
  if (!ctx.centerOpen) return null;
  return <Drawer go={go} />;
}

function Drawer({ go }: { go?: (s: ScreenId) => void }) {
  const { notices, groups, open, unseen, seenAt, failures, truncated, focusKey, openFilter, closeCenter, dismiss, retry, markAllSeen } =
    useNotifications();
  const [filter, setFilter] = useState<LevelFilter>(openFilter);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set(focusKey ? [focusKey] : []));
  const [shown, setShown] = useState<Record<string, number>>({});
  const [details, setDetails] = useState<ReadonlySet<string>>(new Set());
  const [copied, setCopied] = useState<string | null>(null);
  const [active, setActive] = useState<string | null>(focusKey);
  const root = useRef<HTMLDivElement>(null);

  const visible = useMemo(() => filterGroups(groups, filter, seenAt), [groups, filter, seenAt]);
  const counts = useMemo(() => levelCounts(notices), [notices]);
  const headKey = visible.some((g) => g.key === active) ? active : (visible[0]?.key ?? null);

  // focus initial : premier filtre ; Échap ferme (même si le focus est ailleurs)
  useEffect(() => {
    root.current?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus();
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeCenter();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeCenter]);
  useEffect(() => {
    setFilter(openFilter);
  }, [openFilter]);
  useEffect(() => {
    if (!focusKey) return;
    setExpanded((s) => (s.has(focusKey) ? s : new Set([...s, focusKey])));
    [...(root.current?.querySelectorAll<HTMLElement>("[data-nc-head]") ?? [])].find((h) => h.dataset.ncHead === focusKey)?.scrollIntoView?.({ block: "nearest" });
  }, [focusKey]);

  const toggle = (key: string) =>
    setExpanded((s) => {
      const n = new Set(s);
      if (!n.delete(key)) n.add(key);
      return n;
    });
  const setOpen = (key: string, on: boolean) =>
    setExpanded((s) => {
      const n = new Set(s);
      if (on) n.add(key);
      else n.delete(key);
      return n;
    });

  const onKeyDown = (e: RKeyboardEvent<HTMLDivElement>) => {
    const el = e.target as HTMLElement;
    if (e.key === "Tab") {
      const f = [...(root.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])];
      if (!f.length) return;
      const first = f[0], last = f[f.length - 1];
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
      return;
    }
    const head = el.closest<HTMLElement>("[data-nc-head]");
    if (head && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      const heads = [...(root.current?.querySelectorAll<HTMLElement>("[data-nc-head]") ?? [])];
      const t = heads[heads.indexOf(head) + (e.key === "ArrowDown" ? 1 : -1)];
      if (t) { t.focus(); setActive(t.dataset.ncHead ?? null); }
    } else if (head && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
      e.preventDefault();
      setOpen(head.dataset.ncHead ?? "", e.key === "ArrowRight");
    } else if (e.key === "Delete" || e.key === "Backspace") {
      const row = el.closest<HTMLElement>("[data-nc-row]");
      if (row?.dataset.ncRow) { e.preventDefault(); void dismiss([row.dataset.ncRow]); }
      else if (head) {
        e.preventDefault();
        const g = visible.find((x) => x.key === head.dataset.ncHead);
        if (g) void dismiss(g.items.map((i) => i.id));
      }
    }
  };

  const onTabKey = (e: RKeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const i = FILTERS.findIndex((f) => f.id === filter);
    const n = FILTERS[(i + (e.key === "ArrowRight" ? 1 : FILTERS.length - 1)) % FILTERS.length];
    setFilter(n.id);
    requestAnimationFrame(() => root.current?.querySelector<HTMLElement>(`#nc-tab-${n.id}`)?.focus());
  };

  const copy = async (id: string, text: string) => {
    try {
      await navigator.clipboard?.writeText(text);
      setCopied(id);
      window.setTimeout(() => setCopied((c) => (c === id ? null : c)), 1500);
    } catch {
      /* presse-papiers indisponible */
    }
  };
  const goTo = (s: ScreenId) => {
    closeCenter();
    go?.(s);
  };
  const allIds = visible.flatMap((g) => g.items.map((i) => i.id));
  const tabCount = (id: LevelFilter) => (id === "all" ? counts.all : id === "error" ? counts.error : counts.info);

  return (
    <>
      <div className="nc-scrim" onClick={closeCenter} aria-hidden="true" />
      <div ref={root} className="nc" role="dialog" aria-modal="false" aria-labelledby="nc-title" onKeyDown={onKeyDown}>
        <header className="nc-head">
          <h2 id="nc-title">Notifications</h2>
          <span className="nc-count">{counterLabel(open, unseen)}</span>
          <button className="nc-x" onClick={closeCenter} aria-label="Fermer" title="Fermer (Échap)">×</button>
        </header>
        <div className="nc-tabs" role="tablist" aria-label="Filtrer par niveau" onKeyDown={onTabKey}>
          {FILTERS.map((f) => (
            <button
              key={f.id} id={`nc-tab-${f.id}`} role="tab" aria-selected={filter === f.id}
              tabIndex={filter === f.id ? 0 : -1} className={`nc-tab${filter === f.id ? " on" : ""}`}
              onClick={() => setFilter(f.id)}
            >
              {f.label} <span className="nc-n">{tabCount(f.id)}</span>
            </button>
          ))}
        </div>
        <div className="nc-bulk">
          <button className="nc-link" onClick={() => void markAllSeen()} disabled={unseen === 0}>Tout marquer comme lu</button>
          <span aria-hidden="true">·</span>
          <button className="nc-link" onClick={() => void dismiss(allIds)} disabled={allIds.length === 0}>Tout effacer</button>
        </div>
        <div className="nc-list">
          {visible.length === 0 && (
            <p className="nc-empty"><span aria-hidden="true">• • •</span> Rien à signaler. Les échecs effacés restent dans l'Historique.</p>
          )}
          {visible.map((g) => (
            <GroupView
              key={g.key} g={g} seenAt={seenAt} isOpen={expanded.has(g.key)} tab={g.key === headKey}
              limit={shown[g.key] ?? PAGE} details={details} copied={copied}
              onToggle={() => { setActive(g.key); toggle(g.key); }}
              onMore={() => setShown((s) => ({ ...s, [g.key]: (s[g.key] ?? PAGE) + PAGE }))}
              onDetail={(id) => setDetails((s) => { const n = new Set(s); if (!n.delete(id)) n.add(id); return n; })}
              onCopy={copy}
              onRetry={(ids) => void retry(ids)}
              onDismiss={(ids) => void dismiss(ids)}
              onGo={goTo}
            />
          ))}
          {truncated && <p className="nc-note">{truncated}</p>}
        </div>
        {failures > 0 && (
          <footer className="nc-foot"><span aria-hidden="true">• • •</span> {failures} {failures > 1 ? "échecs conservés" : "échec conservé"} dans l'Historique après effacement</footer>
        )}
      </div>
    </>
  );
}

interface GroupProps {
  g: NoticeGroup;
  seenAt: number;
  isOpen: boolean;
  tab: boolean;
  limit: number;
  details: ReadonlySet<string>;
  copied: string | null;
  onToggle(): void;
  onMore(): void;
  onDetail(id: string): void;
  onCopy(id: string, text: string): void;
  onRetry(ids: string[]): void;
  onDismiss(ids: string[]): void;
  onGo(s: ScreenId): void;
}

function GroupView({ g, seenAt, isOpen, tab, limit, details, copied, onToggle, onMore, onDetail, onCopy, onRetry, onDismiss, onGo }: GroupProps) {
  const n = g.items.length;
  const ids = g.items.map((i) => i.id);
  const jobIds = g.items.filter((i) => i.jobId).map((i) => i.id);
  const canRetry = g.actions.includes("retry") && jobIds.length > 0;
  const label = `${g.title}, ${n} ${n > 1 ? "notifications" : "notification"}${g.unseen ? `, ${g.unseen} ${g.unseen > 1 ? "nouvelles" : "nouvelle"}` : ""}`;
  const subtitle = g.key.startsWith("session:") ? "" : groupSubtitle(g);
  return (
    <section className={`nc-group nc-lv-${g.level}`}>
      <button className="nc-ghead" data-nc-head={g.key} aria-expanded={isOpen} aria-label={label} tabIndex={tab ? 0 : -1} onClick={onToggle}>
        <span className="nc-chev" aria-hidden="true">{isOpen ? "▾" : "▸"}</span>
        <span className={`nc-dot${g.unseen ? " new" : ""}`} aria-hidden="true">{g.unseen ? "●" : g.level === "error" ? "⨯" : " "}</span>
        <span className="nc-title">{g.title}</span>
        <span className="nc-x-n">×{n}</span>
        <time>{whenLabel(g.latest)}</time>
      </button>
      {subtitle && <p className="nc-sub">{subtitle}</p>}
      {isOpen && g.cause && <p className="nc-cause">{g.cause}</p>}
      <div className="nc-acts">
        {canRetry && <button className="nc-btn" onClick={() => onRetry(jobIds)}>{jobIds.length > 1 ? `Relancer les ${jobIds.length}` : "Relancer"}</button>}
        {g.actions.map((a) => LINKS[a] && <button key={a} className="nc-btn" onClick={() => onGo(LINKS[a]!.screen)}>{LINKS[a]!.label}</button>)}
        <button className="nc-btn nc-btn-subtle" onClick={() => onDismiss(ids)}>{n > 1 || g.key.startsWith("session:") ? "Effacer le groupe" : "Effacer"}</button>
      </div>
      {isOpen && (
        <ul className="nc-rows">
          {g.items.slice(0, limit).map((it) => (
            <Row key={it.id} it={it} isNew={it.at > seenAt} open={details.has(it.id)} copied={copied === it.id}
              onDetail={() => onDetail(it.id)} onCopy={onCopy} onRetry={onRetry} onDismiss={onDismiss} onGo={onGo} />
          ))}
          {n > limit && (
            <li className="nc-more">
              <button className="nc-btn" onClick={onMore}>Afficher {PAGE} de plus</button> <span>({limit} sur {n})</span>
            </li>
          )}
        </ul>
      )}
    </section>
  );
}

interface RowProps {
  it: Notice;
  isNew: boolean;
  open: boolean;
  copied: boolean;
  onDetail(): void;
  onCopy(id: string, text: string): void;
  onRetry(ids: string[]): void;
  onDismiss(ids: string[]): void;
  onGo(s: ScreenId): void;
}

function Row({ it, isNew, open, copied, onDetail, onCopy, onRetry, onDismiss, onGo }: RowProps) {
  const name = it.file ?? it.raw;
  const tech = [it.path, it.raw].filter(Boolean).join("\n");
  return (
    <li className="nc-row" data-nc-row={it.id}>
      <div className="nc-rowmain">
        {isNew && <span className="nc-dot new" role="img" aria-label="nouvelle">●</span>}
        <span className="nc-file">{name}</span>
        <time>{hhmm(it.at)}</time>
        {it.jobId && it.actions.includes("retry") && (
          <button className="nc-ic" aria-label={`Relancer ${it.fileName ?? ""}`.trim()} title="Relancer" onClick={() => onRetry([it.id])}>↻</button>
        )}
        <button className="nc-ic" aria-label={`Effacer ${it.fileName ?? ""}`.trim()} title="Effacer" onClick={() => onDismiss([it.id])}>×</button>
      </div>
      {it.jobId && (
        <>
          <button className="nc-detailbtn" aria-expanded={open} onClick={onDetail}>
            <span aria-hidden="true">{open ? "▾" : "▸"}</span> Détail technique
          </button>
          {open && (
            <div className="nc-detail">
              <button className="nc-btn nc-copy" onClick={() => onCopy(it.id, tech)}>{copied ? "Copié" : "Copier"}</button>
              <pre>{tech}</pre>
              <button className="nc-link" onClick={() => onGo("history")}>Voir dans l'Historique</button>
            </div>
          )}
        </>
      )}
    </li>
  );
}

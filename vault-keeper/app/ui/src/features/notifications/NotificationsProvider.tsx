// État et actions du centre de notifications (docs/design/notifications.md §5.3, §5.4).
// Échecs ouverts chargés via `listOpenFailures`, tenus à jour par `job_updated`, réconciliés
// avec `status.failed_open` ; notices de session issues du `feed` ; toasts en rafale.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useVk, type FeedItem } from "../../store";
import type { Event } from "../../ipc/api";
import {
  coalesce, dropToast, isNewFailure, pruneToasts, type Toast,
} from "./burst";
import {
  applyDismiss, dismissMessage, ipcErrorMessage, mapLimit, needsReload, retryMessage, undoDismiss,
  LOAD_CAP, RETRY_CONCURRENCY, UNDO_MS,
} from "./dismissal";
import {
  isOpenFailure, memoGroupNotices, toNotice, truncationNote,
  type LevelFilter, type MaybeAcked, type Notice, type NoticeGroup,
} from "./group";
import "./notifications.css";

/** Message éphémère d'action (effacement annulable, relance, erreur IPC). */
export interface Flash {
  id: number;
  text: string;
  level: "info" | "error";
  /** Présent pour un effacement : « Annuler ». */
  undo?: () => void;
}

export interface NotificationsCtx {
  notices: Notice[];
  groups: NoticeGroup[];
  /** Groupes d'échecs de jobs uniquement (Accueil, barre d'état). */
  failureGroups: NoticeGroup[];
  /** Notifications à traiter (échecs + session). */
  open: number;
  /** Échecs de jobs à traiter. */
  failures: number;
  unseen: number;
  /** Horizon « lu » (ms epoch). */
  seenAt: number;
  /** « Les 2000 plus récents sur N. » ou null. */
  truncated: string | null;
  centerOpen: boolean;
  focusKey: string | null;
  openFilter: LevelFilter;
  openCenter(focusKey?: string, filter?: LevelFilter): void;
  closeCenter(): void;
  dismiss(ids: string[]): Promise<void>;
  retry(ids: string[]): Promise<void>;
  markAllSeen(): Promise<void>;
  toasts: Toast[];
  flash: Flash | null;
  dismissToast(id: string): void;
  dismissFlash(): void;
  /** Suspend l'expiration tant que la souris ou le focus est sur les toasts. */
  holdToasts(held: boolean): void;
}

const Ctx = createContext<NotificationsCtx | null>(null);

const SESSION_TITLE: Record<Notice["level"], string> = {
  error: "Alertes de la session",
  warn: "À surveiller",
  info: "Informations",
};

/** Notice de session (non liée à un job) depuis une entrée du journal. */
function sessionNotice(f: FeedItem): Notice | null {
  if (f.level === "ok") return null;
  const level = f.level;
  return {
    id: `s:${f.at}:${f.text}`,
    at: f.at,
    level,
    key: `session:${level}`,
    rule: "generic",
    title: SESSION_TITLE[level],
    cause: "",
    actions: ["dismiss"],
    raw: f.text,
  };
}

const parseDate = (iso: string | null | undefined): number => {
  const t = iso ? Date.parse(iso) : NaN;
  return Number.isNaN(t) ? 0 : t;
};

export function NotificationsProvider({ children }: { children: ReactNode }) {
  const { b, status, jobs, feed } = useVk();
  const [jobNotices, setJobNotices] = useState<Notice[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [dismissedSession, setDismissedSession] = useState<ReadonlySet<string>>(new Set());
  const [seenLocal, setSeenLocal] = useState<number | null>(null);
  const [centerOpen, setCenterOpen] = useState(false);
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const [openFilter, setOpenFilter] = useState<LevelFilter>("all");
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [flash, setFlash] = useState<Flash | null>(null);

  const noticesRef = useRef<Notice[]>([]);
  const lastJobs = useRef(new Map<string, MaybeAcked>());
  const pending = useRef(0);
  const openedAt = useRef(0);
  const trigger = useRef<HTMLElement | null>(null);
  const centerRef = useRef(false);
  const held = useRef(false);
  const flashSeq = useRef(0);
  const flashTimer = useRef<number | undefined>(undefined);
  const group = useMemo(() => memoGroupNotices(), []);

  const commit = useCallback((next: Notice[]) => {
    noticesRef.current = next;
    setJobNotices(next);
  }, []);

  const say = useCallback((text: string, level: Flash["level"] = "info", undo?: () => void) => {
    const id = ++flashSeq.current;
    window.clearTimeout(flashTimer.current);
    setFlash({ id, text, level, undo });
    flashTimer.current = window.setTimeout(() => setFlash((f) => (f?.id === id ? null : f)), undo ? UNDO_MS : 5000);
  }, []);
  const dismissFlash = useCallback(() => {
    window.clearTimeout(flashTimer.current);
    setFlash(null);
  }, []);
  useEffect(() => () => window.clearTimeout(flashTimer.current), []);

  // --- chargement des échecs ouverts
  const load = useCallback(async () => {
    if (!b) return;
    try {
      const js = await b.listOpenFailures(LOAD_CAP);
      if (pending.current > 0) return; // une action est en vol : son résultat prévaut
      for (const j of js) lastJobs.current.set(j.id, j);
      commit(js.filter(isOpenFailure).map(toNotice));
      setLoaded(true);
    } catch {
      /* chargement manqué : la réconciliation suivante réessaie */
    }
  }, [b, commit]);

  useEffect(() => {
    void load();
  }, [load]);

  // --- état précédent des jobs (pour distinguer « vient d'échouer » de « déjà en échec »)
  useEffect(() => {
    for (const j of jobs) if (!lastJobs.current.has(j.id)) lastJobs.current.set(j.id, j);
  }, [jobs]);

  // --- fusion des événements
  useEffect(() => {
    if (!b) return;
    let un: (() => void) | undefined;
    let dead = false;
    void b
      .onEvent((e: Event) => {
        if (e.type !== "job_updated") return;
        const next = e.job as MaybeAcked;
        const prev = lastJobs.current.get(next.id);
        lastJobs.current.set(next.id, next);
        const cur = noticesRef.current;
        if (isOpenFailure(next)) {
          const n = toNotice(next);
          const i = cur.findIndex((x) => x.id === n.id);
          commit(i < 0 ? [n, ...cur].sort((a, c) => c.at - a.at) : cur.map((x, k) => (k === i ? n : x)));
          if (isNewFailure(prev, next) && !centerRef.current) {
            setToasts((t) => coalesce(t, [n], Date.now()));
          }
        } else if (cur.some((x) => x.id === next.id)) {
          commit(cur.filter((x) => x.id !== next.id));
        }
      })
      .then((u) => {
        if (dead) u();
        else un = u;
      });
    return () => {
      dead = true;
      un?.();
    };
  }, [b, commit]);

  // --- réconciliation avec le compteur serveur
  useEffect(() => {
    if (!status || !loaded || pending.current > 0) return;
    const errors = noticesRef.current.filter((n) => n.jobId).length;
    if (needsReload(status.failed_open, errors)) void load();
  }, [status, loaded, load]);

  // --- toasts : expiration (suspendue au survol / focus)
  useEffect(() => {
    if (toasts.length === 0) return;
    const id = window.setInterval(() => {
      if (!held.current) setToasts((t) => pruneToasts(t, Date.now()));
    }, 500);
    return () => window.clearInterval(id);
  }, [toasts.length > 0]); // eslint-disable-line react-hooks/exhaustive-deps

  const holdToasts = useCallback((h: boolean) => {
    held.current = h;
    if (!h) setToasts((t) => t.map((x) => ({ ...x, at: Date.now() })));
  }, []);
  const dismissToast = useCallback((id: string) => setToasts((t) => dropToast(t, id)), []);

  // --- notices de session
  const sessionNotices = useMemo(
    () => feed.map(sessionNotice).filter((n): n is Notice => n !== null && !dismissedSession.has(n.id)),
    [feed, dismissedSession],
  );
  const notices = useMemo(() => [...jobNotices, ...sessionNotices], [jobNotices, sessionNotices]);

  // --- lu / non lu
  const seenAt = seenLocal ?? parseDate(status?.notif_seen_at);
  const groups = useMemo(() => group(notices, seenAt), [group, notices, seenAt]);
  const failureGroups = useMemo(() => groups.filter((g) => !g.key.startsWith("session:")), [groups]);
  const unseen = useMemo(() => groups.reduce((a, g) => a + g.unseen, 0), [groups]);
  const loadedFailures = jobNotices.length;
  const failures = loaded && loadedFailures < LOAD_CAP ? loadedFailures : Math.max(status?.failed_open ?? 0, loadedFailures);
  const truncated = loadedFailures >= LOAD_CAP ? truncationNote(status?.failed_open ?? 0, loadedFailures) : null;

  const markSeenAt = useCallback(
    async (at: number) => {
      setSeenLocal(at);
      try {
        await b?.markNotificationsSeen(new Date(at).toISOString());
      } catch (e) {
        say(ipcErrorMessage("effacer", e), "error");
      }
    },
    [b, say],
  );
  const markAllSeen = useCallback(() => markSeenAt(Date.now()), [markSeenAt]);

  // --- tiroir
  const openCenter = useCallback(
    (key?: string, filter: LevelFilter = "all") => {
      if (!centerRef.current) {
        const a = document.activeElement;
        trigger.current = a instanceof HTMLElement && a !== document.body ? a : null;
        openedAt.current = Date.now();
        void load();
      }
      centerRef.current = true;
      setFocusKey(key ?? null);
      setOpenFilter(filter);
      setCenterOpen(true);
      setToasts([]);
    },
    [load],
  );
  const closeCenter = useCallback(() => {
    if (!centerRef.current) return;
    centerRef.current = false;
    setCenterOpen(false);
    void markSeenAt(openedAt.current);
    const t = trigger.current;
    trigger.current = null;
    if (t && t.isConnected) window.setTimeout(() => t.focus(), 0);
  }, [markSeenAt]);

  // --- effacer (optimiste, annulable)
  const dismiss = useCallback(
    async (ids: string[]) => {
      if (!ids.length) return;
      const { kept, removed } = applyDismiss(noticesRef.current, ids);
      const sessionIds = ids.filter((id) => id.startsWith("s:"));
      const jobIds = removed.filter((n) => n.jobId).map((n) => n.id);
      const nRemoved = jobIds.length + sessionIds.length;
      if (!nRemoved) return;
      commit(kept);
      if (sessionIds.length) setDismissedSession((s) => new Set([...s, ...sessionIds]));
      const restore = () => {
        commit(undoDismiss(noticesRef.current, removed));
        if (sessionIds.length) setDismissedSession((s) => new Set([...s].filter((x) => !sessionIds.includes(x))));
      };
      if (jobIds.length) {
        pending.current++;
        try {
          await b?.ackJobs(jobIds, true);
        } catch (e) {
          restore();
          say(ipcErrorMessage("effacer", e), "error");
          return;
        } finally {
          pending.current--;
        }
      }
      say(dismissMessage(nRemoved), "info", () => {
        dismissFlash();
        void (async () => {
          if (jobIds.length) {
            pending.current++;
            try {
              await b?.ackJobs(jobIds, false);
            } catch (e) {
              say(ipcErrorMessage("effacer", e), "error");
              return;
            } finally {
              pending.current--;
            }
          }
          restore();
        })();
      });
    },
    [b, commit, say, dismissFlash],
  );

  // --- relancer (retrait optimiste, 8 appels concurrents)
  const retry = useCallback(
    async (ids: string[]) => {
      if (!b || !ids.length) return;
      const { kept, removed } = applyDismiss(noticesRef.current, ids);
      const todo = removed.filter((n) => n.jobId).map((n) => n.id);
      if (!todo.length) return;
      commit(kept);
      pending.current++;
      let results;
      try {
        results = await mapLimit(todo, RETRY_CONCURRENCY, (id) => b.retry(id));
      } finally {
        pending.current--;
      }
      const failedIds = new Set(results.filter((r) => !r.ok).map((r) => r.item));
      if (failedIds.size) commit(undoDismiss(noticesRef.current, removed.filter((n) => failedIds.has(n.id))));
      const firstErr = results.find((r) => !r.ok);
      if (firstErr && !firstErr.ok && failedIds.size === todo.length) say(ipcErrorMessage("relancer", firstErr.error), "error");
      else say(retryMessage(todo.length - failedIds.size, failedIds.size), "info");
    },
    [b, commit, say],
  );

  // ⌘Z tant que le toast d'annulation est visible
  const flashRef = useRef<Flash | null>(null);
  flashRef.current = flash;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.key.toLowerCase() !== "z") return;
      const t = e.target as HTMLElement | null;
      if (t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName))) return;
      const f = flashRef.current;
      if (f?.undo) {
        e.preventDefault();
        f.undo();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const value = useMemo<NotificationsCtx>(
    () => ({
      notices,
      groups,
      failureGroups,
      open: notices.length,
      failures,
      unseen,
      seenAt,
      truncated,
      centerOpen,
      focusKey,
      openFilter,
      openCenter,
      closeCenter,
      dismiss,
      retry,
      markAllSeen,
      toasts,
      flash,
      dismissToast,
      dismissFlash,
      holdToasts,
    }),
    [
      notices,
      groups,
      failureGroups,
      failures,
      unseen,
      seenAt,
      truncated,
      centerOpen,
      focusKey,
      openFilter,
      openCenter,
      closeCenter,
      dismiss,
      retry,
      markAllSeen,
      toasts,
      flash,
      dismissToast,
      dismissFlash,
      holdToasts,
    ],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useNotifications(): NotificationsCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("NotificationsProvider manquant");
  return c;
}

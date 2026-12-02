import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, type Backend, type Event, type Job, type PresetInfo, type ProfileJson, type StartupRecovery, type Status, type ThermalStatus } from "./ipc/api";
import { subscribeWithRetry } from "./ipc/eventChannel";
import type { SceneState } from "./ascii/engine";
import { fxRipple } from "./ascii/bus";

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface FeedItem {
  at: number;
  text: string;
  level: "info" | "warn" | "error" | "ok";
  action?: ToastAction;
}

interface Ctx {
  b: Backend | null;
  status: Status | null;
  thermal: ThermalStatus | null;
  jobs: Job[];
  feed: FeedItem[];
  scene: Partial<SceneState>;
  /** Cache stale-while-revalidate du profil et des presets pour éviter les attentes au changement d'écran. */
  profile?: ProfileJson | null;
  setCachedProfile?: (p: ProfileJson) => void;
  presets?: PresetInfo[] | null;
  setCachedPresets?: (list: PresetInfo[]) => void;
  refresh: () => Promise<void>;
  toast: (text: string, level?: FeedItem["level"], action?: ToastAction) => void;
  setHover: (h: boolean) => void;
  globalPaused: boolean;
  /** Premier chargement (statut + file) terminé : pilote le splash. */
  ready: boolean;
  startupError: string | null;
  retryStartup: () => void;
  /** Horodatage (ms) de la dernière synchronisation réussie (statut ou file). */
  lastSyncedAt: number | null;
  /** Dernière erreur de synchronisation (y compris échec partiel statut/file). */
  syncError: string | null;
  /** Mode récupération au démarrage (VK-40) si profil ou file invalide. */
  recovery: StartupRecovery | null;
  /** Demande (Réglages, palette) de relancer la visite guidée : compteur incrémenté à chaque demande. */
  tourRequest: number;
  startTour: () => void;
}

const C = createContext<Ctx | null>(null);

export function VkProvider({ children }: { children: ReactNode }) {
  const [b, setB] = useState<Backend | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [thermal, setThermal] = useState<ThermalStatus | null>(null);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [feed, setFeed] = useState<FeedItem[]>([]);
  const [profile, setProfile] = useState<ProfileJson | null>(null);
  const [presets, setPresets] = useState<PresetInfo[] | null>(null);
  const [hover, setHover] = useState(false);
  const [pulseAt, setPulseAt] = useState(-1e9);
  const [tps, setTps] = useState(0);
  const [errorAt, setErrorAt] = useState(0);
  const [ready, setReady] = useState(false);
  const [startupError, setStartupError] = useState<string | null>(null);
  const [lastSyncedAt, setLastSyncedAt] = useState<number | null>(null);
  const [syncError, setSyncError] = useState<string | null>(null);
  const [recovery, setRecovery] = useState<StartupRecovery | null>(null);
  const [startupAttempt, setStartupAttempt] = useState(0);
  const retryStartup = useCallback(() => setStartupAttempt((n) => n + 1), []);
  const setCachedProfile = useCallback((p: ProfileJson) => setProfile(p), []);
  const setCachedPresets = useCallback((list: PresetInfo[]) => setPresets(list), []);
  const mountGeneration = useRef(0);
  const inFlight = useRef(false);
  const pendingRefresh = useRef(false);
  const jobsDuringRefresh = useRef(new Map<string, Job>());
  const [tourRequest, setTourRequest] = useState(0);
  const startTour = useCallback(() => setTourRequest((n) => n + 1), []);
  const t0 = useRef(performance.now());
  const tpsTimer = useRef<number | undefined>(undefined);
  const statusSig = useRef<string>("");
  const jobsSig = useRef<string>("");

  const toast = useCallback((text: string, level: FeedItem["level"] = "info", action?: ToastAction) => {
    setFeed((f) => [{ at: Date.now(), text, level, action }, ...f].slice(0, 200));
  }, []);

  const refresh = useCallback(async () => {
    if (!b) return;
    if (inFlight.current) {
      pendingRefresh.current = true;
      return;
    }
    inFlight.current = true;
    const gen = mountGeneration.current;
    try {
      do {
        pendingRefresh.current = false;
        jobsDuringRefresh.current.clear();

        const [statusRes, jobsRes, thermalRes, recoveryRes] = await Promise.allSettled([
          b.status(),
          b.listJobs(undefined, 300),
          typeof b.thermalStatus === "function" ? b.thermalStatus() : Promise.resolve(null),
          typeof b.recoveryStatus === "function" ? b.recoveryStatus() : Promise.resolve(null),
        ]);

        if (gen !== mountGeneration.current) return;

        let anyOk = false;
        const errors: string[] = [];

        if (recoveryRes.status === "fulfilled") {
          setRecovery(recoveryRes.value);
        }

        if (thermalRes.status === "fulfilled" && thermalRes.value !== null) {
          setThermal(thermalRes.value);
        }

        if (statusRes.status === "fulfilled") {
          anyOk = true;
          const s = statusRes.value;
          const nextStatusSig = JSON.stringify(s);
          if (nextStatusSig !== statusSig.current) {
            statusSig.current = nextStatusSig;
            setStatus(s);
          }
        } else {
          errors.push(String(statusRes.reason));
        }

        if (jobsRes.status === "fulfilled") {
          anyOk = true;
          const j = jobsRes.value;
          // Keep live job_updated events delivered while this refresh was in flight.
          const liveJobs = jobsDuringRefresh.current;
          const nextJobs = liveJobs.size > 0
            ? [...Array.from(liveJobs.values()).reverse(), ...j.filter((job) => !liveJobs.has(job.id))].slice(0, 300)
            : j;
          const nextJobsSig = JSON.stringify(nextJobs);
          if (nextJobsSig !== jobsSig.current) {
            jobsSig.current = nextJobsSig;
            setJobs(nextJobs);
          }
          liveJobs.clear();
        } else {
          errors.push(String(jobsRes.reason));
        }

        if (anyOk) {
          setLastSyncedAt(Date.now());
          setReady(true);
        }
        if (errors.length === 0) {
          setSyncError(null);
          setStartupError(null);
        } else {
          const msg = errors.join(" ; ");
          setSyncError(msg);
          if (!anyOk) setStartupError(msg);
          else setStartupError(null);
        }
      } while (pendingRefresh.current && gen === mountGeneration.current);
    } finally {
      if (gen === mountGeneration.current) {
        inFlight.current = false;
      }
    }
  }, [b]);

  useEffect(() => {
    let cancelled = false;
    setStartupError(null);
    if (b) {
      void refresh();
    } else {
      api().then(
        (backend) => { if (!cancelled) setB(backend); },
        (error) => { if (!cancelled) setStartupError(String(error)); },
      );
    }
    return () => { cancelled = true; };
  }, [b, refresh, startupAttempt]);

  useEffect(() => {
    if (!b) return;
    let warned = false;
    let stopped = false;
    let pollTimer: ReturnType<typeof setTimeout> | undefined;

    const unsubscribe = subscribeWithRetry(b.onEvent, (e: Event) => {
      switch (e.type) {
        case "job_updated":
          jobsDuringRefresh.current.delete(e.job.id);
          jobsDuringRefresh.current.set(e.job.id, e.job);
          if (jobsDuringRefresh.current.size > 300) {
            const oldest = jobsDuringRefresh.current.keys().next().value;
            if (oldest !== undefined) jobsDuringRefresh.current.delete(oldest);
          }
          jobsSig.current = "";
          setJobs((js) => [e.job, ...js.filter((x) => x.id !== e.job.id)].slice(0, 300));
          if (e.job.state === "queued" && e.job.stage === "detect") setPulseAt(performance.now() - t0.current);
          if (e.job.state === "failed") {
            setErrorAt(Date.now());
            fxRipple("error"); // l'échec lui-même est présenté par le centre de notifications
          }
          if (e.job.state === "applied") {
            fxRipple("bloom"); // éclosion en losange : la signature « diamant »
            toast(`Appliqué : ${e.job.source.name}`, "ok");
          }
          if (e.job.state === "needs_review") toast(`À revoir : ${e.job.source.name}`, "warn");
          break;
        case "usage_recorded":
          setTps(Math.round((e.usage.output_tokens * 1000) / Math.max(e.usage.latency_ms, 1)));
          window.clearTimeout(tpsTimer.current);
          tpsTimer.current = window.setTimeout(() => setTps(0), 4000);
          break;
        case "pause_changed":
          toast(e.paused ? "Pause activée" : "Reprise", "info");
          void refresh();
          break;
        case "egress":
          if (!e.record.allowed) toast(`Réseau refusé : ${e.record.host} (${e.record.reason})`, "error");
          break;
        case "log":
          toast(e.message, e.level === "error" ? "error" : e.level === "warn" ? "warn" : "info");
          break;
        case "system_changed":
          setThermal(e.status);
          break;
      }
    }, () => {
      warned = false;
      void refresh();
    }, () => {
      if (warned) return;
      warned = true;
      toast("Événements en direct momentanément indisponibles. Reconnexion en cours.", "warn");
    });

    const schedulePoll = () => {
      if (stopped) return;
      pollTimer = setTimeout(() => {
        if (stopped) return;
        const run = typeof document === "undefined" || !document.hidden ? refresh() : Promise.resolve();
        void run.finally(schedulePoll);
      }, 5000);
    };
    schedulePoll();

    const onVis = () => {
      if (!document.hidden) void refresh();
    };
    document.addEventListener("visibilitychange", onVis);
    return () => {
      stopped = true;
      mountGeneration.current++;
      inFlight.current = false;
      pendingRefresh.current = false;
      jobsDuringRefresh.current.clear();
      unsubscribe();
      clearTimeout(pollTimer);
      document.removeEventListener("visibilitychange", onVis);
      window.clearTimeout(tpsTimer.current);
    };
  }, [b, refresh, toast]);

  const globalPaused = !!status?.paused.some((p) => p.scope === "global");
  const active = useMemo(() => jobs.filter((j) => j.state === "running" || j.state === "queued").length, [jobs]);

  const scene = useMemo<Partial<SceneState>>(() => {
    const mode: SceneState["mode"] = globalPaused
      ? "pause"
      : Date.now() - errorAt < 1500
        ? "error"
        : hover
          ? "hover"
          : tps > 0
            ? "llm"
            : active > 0
              ? "ingest"
              : "idle";
    return { mode, activeJobs: active, tokensPerSec: tps, pulseAt, focusX: 0.42, focusY: 0.5 };
  }, [globalPaused, errorAt, hover, tps, active, pulseAt]);

  useEffect(() => {
    if (!b || !ready) return;
    let cancelled = false;
    if (typeof b.profileJson === "function") {
      b.profileJson()
        .then((p) => { if (!cancelled) setProfile(p); })
        .catch(() => {});
    }
    if (typeof b.listPresets === "function") {
      b.listPresets()
        .then((ps) => { if (!cancelled) setPresets(ps); })
        .catch(() => {});
    }
    return () => { cancelled = true; };
  }, [b, ready]);

  const ctxValue = useMemo<Ctx>(
    () => ({
      b,
      status,
      thermal,
      jobs,
      feed,
      scene,
      profile,
      setCachedProfile,
      presets,
      setCachedPresets,
      refresh,
      toast,
      setHover,
      globalPaused,
      ready,
      startupError,
      retryStartup,
      lastSyncedAt,
      syncError,
      recovery,
      tourRequest,
      startTour,
    }),
    [b, status, thermal, jobs, feed, scene, profile, setCachedProfile, presets, setCachedPresets, refresh, toast, globalPaused, ready, startupError, retryStartup, lastSyncedAt, syncError, recovery, tourRequest, startTour],
  );

  return <C.Provider value={ctxValue}>{children}</C.Provider>;
}

export function useVk(): Ctx {
  const c = useContext(C);
  if (!c) throw new Error("VkProvider manquant");
  return c;
}

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, type Backend, type Event, type Job, type Status } from "./ipc/api";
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
  jobs: Job[];
  feed: FeedItem[];
  scene: Partial<SceneState>;
  refresh: () => Promise<void>;
  toast: (text: string, level?: FeedItem["level"], action?: ToastAction) => void;
  setHover: (h: boolean) => void;
  globalPaused: boolean;
  /** Premier chargement (statut + file) terminé : pilote le splash. */
  ready: boolean;
  /** Demande (Réglages, palette) de relancer la visite guidée : compteur incrémenté à chaque demande. */
  tourRequest: number;
  startTour: () => void;
}

const C = createContext<Ctx | null>(null);

export function VkProvider({ children }: { children: ReactNode }) {
  const [b, setB] = useState<Backend | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [feed, setFeed] = useState<FeedItem[]>([]);
  const [hover, setHover] = useState(false);
  const [pulseAt, setPulseAt] = useState(-1e9);
  const [tps, setTps] = useState(0);
  const [errorAt, setErrorAt] = useState(0);
  const [ready, setReady] = useState(false);
  const [tourRequest, setTourRequest] = useState(0);
  const startTour = useCallback(() => setTourRequest((n) => n + 1), []);
  const t0 = useRef(performance.now());
  const tpsTimer = useRef<number | undefined>(undefined);
  const statusSig = useRef<string>("");
  const jobsSig = useRef<string>("");

  const toast = useCallback((text: string, level: FeedItem["level"] = "info", action?: ToastAction) => {
    setFeed((f) => [{ at: Date.now(), text, level, action }, ...f].slice(0, 200));
  }, []);

  const jobsStamp = (list: Job[]) =>
    list.map((x) => `${x.id}:${x.state}:${x.stage}:${x.updated_at}:${x.acked_at ?? ""}:${x.last_error ?? ""}`).join("|");

  const refresh = useCallback(async () => {
    if (!b) return;
    const [s, j] = await Promise.all([b.status(), b.listJobs(undefined, 300)]);
    const nextStatusSig = JSON.stringify(s);
    if (nextStatusSig !== statusSig.current) {
      statusSig.current = nextStatusSig;
      setStatus(s);
    }
    const nextJobsSig = jobsStamp(j);
    if (nextJobsSig !== jobsSig.current) {
      jobsSig.current = nextJobsSig;
      setJobs(j);
    }
    setReady(true);
  }, [b]);

  useEffect(() => {
    api().then(setB);
  }, []);

  useEffect(() => {
    if (!b) return;
    refresh();
    let un: (() => void) | undefined;
    b.onEvent((e: Event) => {
      switch (e.type) {
        case "job_updated":
          setJobs((js) => {
            const next = [e.job, ...js.filter((x) => x.id !== e.job.id)].slice(0, 300);
            jobsSig.current = jobsStamp(next);
            return next;
          });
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
          refresh();
          break;
        case "egress":
          if (!e.record.allowed) toast(`Réseau refusé : ${e.record.host} (${e.record.reason})`, "error");
          break;
        case "log":
          toast(e.message, e.level === "error" ? "error" : e.level === "warn" ? "warn" : "info");
          break;
      }
    }).then((u) => (un = u));
    const id = setInterval(() => {
      if (typeof document === "undefined" || !document.hidden) void refresh();
    }, 5000);
    const onVis = () => {
      if (!document.hidden) void refresh();
    };
    document.addEventListener("visibilitychange", onVis);
    return () => {
      un?.();
      clearInterval(id);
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

  const ctxValue = useMemo<Ctx>(
    () => ({ b, status, jobs, feed, scene, refresh, toast, setHover, globalPaused, ready, tourRequest, startTour }),
    [b, status, jobs, feed, scene, refresh, toast, globalPaused, ready, tourRequest, startTour],
  );

  return <C.Provider value={ctxValue}>{children}</C.Provider>;
}

export function useVk(): Ctx {
  const c = useContext(C);
  if (!c) throw new Error("VkProvider manquant");
  return c;
}

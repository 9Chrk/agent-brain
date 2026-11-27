// Regroupement des notifications par signature (§3.1, §3.3, §3.10). Pur, O(n).
import type { Job } from "../../ipc/generated/Job";
import { classify, jobFileName, shortPath, type ActionId, type RuleId } from "./signature";

/** Lecture tolérante du champ `acked_at` (ajouté au type `Job` par ailleurs). */
export type MaybeAcked = Job & { acked_at?: string | null };

export type Level = "error" | "warn" | "info";
export type LevelFilter = "all" | "error" | "info";

export interface Notice {
  id: string;
  jobId?: string;
  /** Date (ms epoch) du dernier changement. */
  at: number;
  level: Level;
  key: string;
  rule: RuleId;
  title: string;
  cause: string;
  actions: ActionId[];
  /** « Cours12.pdf · etude » */
  file?: string;
  /** Nom du fichier seul (extension, résumés). */
  fileName?: string;
  vault?: string | null;
  /** Chemin complet (détail technique uniquement). */
  path?: string;
  raw: string;
}

export interface NoticeGroup {
  key: string;
  rule: RuleId;
  title: string;
  cause: string;
  actions: ActionId[];
  level: Level;
  /** Triés par date décroissante. */
  items: Notice[];
  latest: number;
  unseen: number;
  /** « PDF » (extension commune) ou « fichiers ». */
  family: string;
}

const LEVEL_RANK: Record<Level, number> = { info: 0, warn: 1, error: 2 };

/** Un job `failed` → notification d'erreur. */
export function toNotice(job: MaybeAcked): Notice {
  const c = classify(job.last_error);
  const t = Date.parse(job.updated_at);
  return {
    id: job.id,
    jobId: job.id,
    at: Number.isNaN(t) ? 0 : t,
    level: "error",
    key: c.key,
    rule: c.rule,
    title: c.title,
    cause: c.cause,
    actions: c.actions,
    file: shortPath(job),
    fileName: jobFileName(job),
    vault: job.vault,
    path: job.source.path ?? undefined,
    raw: job.last_error ?? "",
  };
}

/** Un job est-il une notification ouverte (échec non acquitté) ? */
export function isOpenFailure(job: MaybeAcked): boolean {
  return job.state === "failed" && (job.acked_at ?? null) === null;
}

/** Extension commune des fichiers → « PDF », sinon « fichiers ». */
export function family(items: readonly Pick<Notice, "fileName">[]): string {
  let ext: string | undefined;
  for (const it of items) {
    const m = it.fileName ? /\.([a-z0-9]{1,5})$/i.exec(it.fileName) : null;
    if (!m) return "fichiers";
    const e = m[1].toLowerCase();
    if (ext === undefined) ext = e;
    else if (ext !== e) return "fichiers";
  }
  return ext ? ext.toUpperCase() : "fichiers";
}

function sortedDesc(a: readonly Notice[]): boolean {
  for (let i = 1; i < a.length; i++) if (a[i - 1].at < a[i].at) return false;
  return true;
}

/**
 * Regroupe par signature. Ordre : groupes avec nouvelles (at > seenAt) d'abord,
 * puis date la plus récente ; dans un groupe, date décroissante.
 */
export function groupNotices(notices: readonly Notice[], seenAt: number): NoticeGroup[] {
  const map = new Map<string, NoticeGroup>();
  for (const n of notices) {
    let g = map.get(n.key);
    if (!g) {
      g = { key: n.key, rule: n.rule, title: n.title, cause: n.cause, actions: n.actions, level: n.level,
        items: [], latest: 0, unseen: 0, family: "" };
      map.set(n.key, g);
    }
    g.items.push(n);
    if (n.at > g.latest) g.latest = n.at;
    if (n.at > seenAt) g.unseen++;
    if (LEVEL_RANK[n.level] > LEVEL_RANK[g.level]) g.level = n.level;
  }
  const groups = [...map.values()];
  for (const g of groups) {
    if (!sortedDesc(g.items)) g.items.sort((a, b) => b.at - a.at);
    g.family = family(g.items);
  }
  groups.sort((a, b) =>
    (b.unseen > 0 ? 1 : 0) - (a.unseen > 0 ? 1 : 0) || b.latest - a.latest || a.key.localeCompare(b.key));
  return groups;
}

/** Variante mémoïsée (une entrée) sur `(notices, seenAt)` par identité. */
export function memoGroupNotices(): (notices: readonly Notice[], seenAt: number) => NoticeGroup[] {
  let lastN: readonly Notice[] | null = null;
  let lastS = NaN;
  let lastOut: NoticeGroup[] = [];
  return (notices, seenAt) => {
    if (notices !== lastN || seenAt !== lastS) {
      lastOut = groupNotices(notices, seenAt);
      lastN = notices;
      lastS = seenAt;
    }
    return lastOut;
  };
}

/** « OCR impossible ×204 · PDF illisible ×4 [· +2 autres] » */
export function summarize(groups: readonly NoticeGroup[], max = 3): string {
  const head = groups.slice(0, max).map((g) => `${g.title} ×${g.items.length}`).join(" · ");
  const rest = groups.length - max;
  return rest > 0 ? `${head} · +${rest} autres` : head;
}

/** « 208 échecs à traiter » / « 1 échec à traiter ». */
export function headline(total: number): string {
  return `${total} ${total > 1 ? "échecs" : "échec"} à traiter`;
}

/** « 208 · 12 nouvelles » / « 208 » si aucune nouvelle. */
export function counterLabel(total: number, unseen: number): string {
  if (unseen <= 0) return `${total}`;
  return `${total} · ${unseen} ${unseen > 1 ? "nouvelles" : "nouvelle"}`;
}

/** Sous-titre d'un groupe : « PDF · etude · Cours12.pdf, Cours3 (6).pdf, +202 ». */
export function groupSubtitle(g: Pick<NoticeGroup, "items" | "family">): string {
  const vaults: string[] = [];
  const names: string[] = [];
  const seenV = new Set<string>();
  const seenN = new Set<string>();
  for (const it of g.items) {
    if (it.vault && !seenV.has(it.vault)) { seenV.add(it.vault); vaults.push(it.vault); }
    if (it.fileName && !seenN.has(it.fileName) && names.length < 2) { seenN.add(it.fileName); names.push(it.fileName); }
  }
  const parts: string[] = [g.family];
  if (vaults.length) {
    parts.push(vaults.length > 2 ? `${vaults.slice(0, 2).join(", ")}, +${vaults.length - 2}` : vaults.join(", "));
  }
  if (names.length) {
    const more = g.items.length - names.length;
    parts.push(more > 0 ? `${names.join(", ")}, +${more}` : names.join(", "));
  }
  return parts.join(" · ");
}

/** Filtre Tout / Erreurs (error + warn) / Infos ; recalcule `unseen`, retire les groupes vides. */
export function filterGroups(groups: readonly NoticeGroup[], filter: LevelFilter, seenAt: number): NoticeGroup[] {
  if (filter === "all") return groups.slice();
  const keep = (l: Level) => (filter === "info" ? l === "info" : l !== "info");
  const out: NoticeGroup[] = [];
  for (const g of groups) {
    if (g.items.every((i) => keep(i.level))) { out.push(g); continue; }
    const items = g.items.filter((i) => keep(i.level));
    if (!items.length) continue;
    out.push({ ...g, items, unseen: items.filter((i) => i.at > seenAt).length, latest: items[0].at, family: family(items) });
  }
  return out;
}

/** Compteurs des filtres : tout / erreurs / infos. */
export function levelCounts(notices: readonly Notice[]): { all: number; error: number; info: number } {
  let info = 0;
  for (const n of notices) if (n.level === "info") info++;
  return { all: notices.length, error: notices.length - info, info };
}

/** « Les 2000 plus récents sur {n}. » si la liste est tronquée, sinon null. */
export function truncationNote(total: number, loaded: number): string | null {
  return total > loaded ? `Les ${loaded} plus récents sur ${total}.` : null;
}

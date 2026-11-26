// Aides PURES de l'écran d'onboarding (glyphes, progression, résumé du profil). Testées dans view.test.ts.
import type { Answer, Question } from "../../ipc/api";
import { nextQuestion } from "./flow";

/** Minuscules sans accents, pour comparer des mots-clés. */
export function fold(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase();
}

// Ordre = priorité. Testé d'abord sur l'id exact, puis sur les mots-clés de l'id + libellé.
const BY_ID: Record<string, string> = {
  none: "∅",
  all: "✱",
  keep: "↺",
  para: "▦",
  zettel: "⁂",
  johnny: "#",
  public: "░",
  private: "▒",
  secret: "▓",
  review: "✓",
  auto: "↻",
  full: "»",
  fr: "fr",
  en: "en",
  pdf: "▧",
  office: "▤",
  web: "⌗",
};

const BY_KEYWORD: [RegExp, string][] = [
  [/etudi|cours|etude|ecole|univ/, "∑"],
  [/\bdev\b|code|techni|program/, "</>"],
  [/recherche|chercheur|science/, "◎"],
  [/perso|admin|maison/, "◇"],
  [/\bpro\b|travail|boulot|entreprise/, "▣"],
  [/lecture|livre|lire/, "≡"],
  [/journal|ecrit|note/, "✎"],
  [/recette|cuisine/, "◌"],
  [/local|ollama|hors ligne/, "⌂"],
  [/agent|cli|claude|codex|gemini/, ">_"],
  [/\bapi\b|cloud|anthropic|openai|mistral|openrouter/, "⇅"],
];

/** Petite illustration mono d'une option, choisie par mots-clés (repli : ◆). */
export function optionGlyph(id: string, label = ""): string {
  const fid = fold(id);
  if (BY_ID[fid]) return BY_ID[fid];
  const hay = `${fid} ${fold(label)}`;
  for (const [re, g] of BY_KEYWORD) if (re.test(hay)) return g;
  return "◆";
}

const SHORT: Record<string, string> = {
  vault_path: "Coffre",
  usage: "Usage",
  structure: "Structure",
  llm_mode: "Moteur IA",
  api_provider: "Fournisseur",
  agent_choice: "Agent",
  local_model: "Modèle local",
  sensitivity: "Sensibilité",
  automation: "Automatisation",
  file_types: "Fichiers",
  watch_dir: "Dossier suivi",
  language: "Langue",
  budget: "Budget",
  custom_needs: "Besoin",
};

/** Libellé court d'une question pour l'aperçu du profil. */
export function shortLabel(q: Pick<Question, "id" | "question">): string {
  if (SHORT[q.id]) return SHORT[q.id];
  const t = q.question.replace(/\s*\?\s*$/, "").trim();
  return t.length > 22 ? `${t.slice(0, 21).trimEnd()}…` : t;
}

/** Libellé d'option raccourci : coupe avant « ( » ou « — ». */
export function shortOption(label: string): string {
  return label.split(/\s+\(|\s+—\s+|\s+:\s+/)[0].trim();
}

/** Valeur initiale d'un brouillon pour une question (réponse précédente, sinon défaut). */
export function initialDraft(q: Question, prev?: Answer): Answer {
  if (prev !== undefined) return prev;
  if (q.kind === "single" || q.kind === "multi") return q.default ? [q.default] : [];
  return q.default ?? "";
}

export function isEmpty(a: Answer | undefined): boolean {
  if (a === undefined) return true;
  return Array.isArray(a) ? a.length === 0 : !a.trim();
}

/** Bascule d'une option (single : remplace ; multi : ajoute/retire). */
export function toggleOption(q: Question, draft: Answer, id: string): string[] {
  const sel = Array.isArray(draft) ? draft : [];
  if (q.kind !== "multi") return [id];
  return sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id];
}

/**
 * Nombre de questions restantes en partant de `cur` (incluse), en suivant le branchement
 * avec les réponses connues, sinon les défauts.
 */
export function remainingCount(qs: Question[], cur: Question | null, answers: Record<string, Answer>): number {
  const a = { ...answers };
  const seen = new Set<string>();
  let q = cur;
  let n = 0;
  while (q && !seen.has(q.id)) {
    seen.add(q.id);
    n++;
    if (a[q.id] === undefined && q.default && (q.kind === "single" || q.kind === "multi")) a[q.id] = [q.default];
    q = nextQuestion(qs, q.id, a);
  }
  return n;
}

/** Total estimé = déjà répondues + chemin restant (≥ 1). */
export function estimateTotal(qs: Question[], answered: number, cur: Question | null, answers: Record<string, Answer>): number {
  return Math.max(1, answered + remainingCount(qs, cur, answers));
}

/** Progression 0..1 (bornée). */
export function progressRatio(answered: number, total: number): number {
  if (total <= 0) return 0;
  return Math.min(1, Math.max(0, answered / total));
}

export interface SummaryLine {
  id: string;
  key: string;
  value: string;
}

/** Lignes lisibles du profil, dans l'ordre `order` ; les réponses vides sont omises. */
export function summaryLines(qs: Question[], answers: Record<string, Answer>, order: string[]): SummaryLine[] {
  const out: SummaryLine[] = [];
  const done = new Set<string>();
  for (const id of order) {
    if (done.has(id)) continue;
    done.add(id);
    const q = qs.find((x) => x.id === id);
    const a = answers[id];
    if (!q || isEmpty(a)) continue;
    let value: string;
    if (Array.isArray(a)) value = a.map((o) => shortOption(q.options.find((x) => x.id === o)?.label ?? o)).join(", ");
    else value = a.trim().replace(/\s+/g, " ");
    if (value.length > 48) value = `${value.slice(0, 47).trimEnd()}…`;
    out.push({ id, key: shortLabel(q), value });
  }
  return out;
}

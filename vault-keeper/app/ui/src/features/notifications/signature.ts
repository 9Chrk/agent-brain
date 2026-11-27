// Normalisation des messages d'erreur et classement par règles connues
// (docs/design/notifications.md §3.2). Pur : aucune dépendance React.
import type { Job } from "../../ipc/generated/Job";

export type RuleId =
  | "ocr_pdf" | "pdf_broken" | "pdf_locked" | "tag_invalid" | "budget" | "rate_limit"
  | "provider_down" | "llm_output" | "too_long" | "vault_missing" | "file_missing"
  | "permission" | "conflict" | "security" | "disk_full" | "generic";

export type ActionId = "retry" | "dismiss" | "open_models" | "open_vaults" | "open_routing";

export interface Rule {
  id: Exclude<RuleId, "generic">;
  test: RegExp;
  title: string;
  cause: string;
  actions: ActionId[];
}

export interface Classified {
  rule: RuleId;
  /** Signature stable : `rule:<id>` ou `raw:<message normalisé>`. */
  key: string;
  title: string;
  cause: string;
  actions: ActionId[];
}

const RD: ActionId[] = ["retry", "dismiss"];

/** Table ordonnée : la première règle qui correspond au message brut gagne. */
export const RULES: readonly Rule[] = [
  { id: "ocr_pdf", test: /pixReadStream|Pdf reading is not supported|Leptonica/i, title: "OCR impossible",
    cause: "L'OCR ne sait pas lire un PDF directement ; les pages doivent d'abord être converties en images. Corrigé dans une prochaine version.", actions: RD },
  { id: "pdf_broken", test: /cross reference|xref|invalid start value|PDF illisible/i, title: "PDF illisible",
    cause: "Le fichier est endommagé ou mal exporté. Ré-exporte-le puis redépose-le.", actions: ["dismiss"] },
  { id: "pdf_locked", test: /chiffré|mot de passe requis|encrypted/i, title: "PDF protégé",
    cause: "Le PDF demande un mot de passe. Retire la protection puis redépose-le.", actions: ["dismiss"] },
  { id: "tag_invalid", test: /tag avec caractères interdits|tag trop long|trop de tags|tag non autorisé/i, title: "Tag refusé",
    cause: "Le modèle a proposé un tag invalide pour le coffre. Une relance suffit souvent.", actions: RD },
  { id: "budget", test: /budget épuisé|quota mensuel|budget/i, title: "Budget atteint",
    cause: "Le plafond de dépense du fournisseur est atteint.", actions: ["open_models", "retry", "dismiss"] },
  { id: "rate_limit", test: /\b429\b|rate.?limit|too many requests/i, title: "Fournisseur saturé",
    cause: "Trop de requêtes en peu de temps ; réessaie dans quelques minutes.", actions: RD },
  { id: "provider_down", test: /connexion refusée|connection refused|injoignable|timeout|délai dépassé|os error 61/i, title: "Fournisseur injoignable",
    cause: "Le modèle (Ollama ou API) n'a pas répondu. Vérifie qu'il est lancé ou en ligne.", actions: ["open_models", "retry", "dismiss"] },
  { id: "llm_output", test: /sortie LLM invalide|réponse du modèle invalide|JSON attendu/i, title: "Réponse du modèle inexploitable",
    cause: "Le modèle a répondu dans un format inattendu.", actions: RD },
  { id: "too_long", test: /contexte trop long/i, title: "Document trop long",
    cause: "Le document dépasse la fenêtre du modèle. Choisis un modèle plus large dans Modèles.", actions: ["open_models", "dismiss"] },
  { id: "vault_missing", test: /coffre .*introuvable|coffre inconnu/i, title: "Coffre introuvable",
    cause: "Le dossier du coffre a été déplacé, renommé ou n'est pas monté.", actions: ["open_vaults", "retry", "dismiss"] },
  { id: "file_missing", test: /no such file|os error 2\b|fichier introuvable/i, title: "Fichier introuvable",
    cause: "Le fichier a été déplacé ou supprimé après le dépôt.", actions: ["dismiss"] },
  { id: "permission", test: /permission refusée|os error 13|operation not permitted/i, title: "Lecture refusée par macOS",
    cause: "Accorde l'accès complet au disque à Vault Keeper (Réglages Système › Confidentialité et sécurité), puis relance.", actions: RD },
  { id: "conflict", test: /modifiée? depuis la planification|a changé depuis la planification/i, title: "Note modifiée entre-temps",
    cause: "La note cible a changé depuis la préparation.", actions: RD },
  { id: "security", test: /jail|dossier non autorisé|sensibilité|réseau refusé|politique/i, title: "Bloqué par une règle",
    cause: "Une règle de sécurité a refusé l'opération (jamais relancée automatiquement).", actions: ["open_routing", "dismiss"] },
  { id: "disk_full", test: /no space left|disque plein|os error 28/i, title: "Disque plein",
    cause: "Libère de l'espace puis relance.", actions: RD },
];

export const GENERIC_TITLE = "Erreur inattendue";
const NORMALIZED_MAX = 120;
const CAUSE_MAX = 80;
const CACHE_MAX = 5000;

// Chemin absolu (peut contenir des espaces) : s'arrête avant `:`, guillemet, parenthèse fermante, fin de ligne.
const RE_PATH = /(?:~\/|\/|[a-z]:\\)[^\n:;"«»<>|]*?(?=[:;)\]"'»,]|\s—|\s*$)/gim;
const RE_URL = /\b[a-z][a-z0-9+.-]*:\/\/\S+/gi;
const RE_QUOTED = /«[^»]*»|"[^"\n]*"|“[^”]*”/g;
const NAME_CHARS = `[^\\s/\\\\:"'«»<>|]`;
const RE_FILENAME = new RegExp(`${NAME_CHARS}+(?: ${NAME_CHARS}*\\(\\d+\\))?\\.[a-z0-9]{1,5}(?![\\w])`, "gi");
const RE_HEX = /\b[0-9a-f]{8,}\b/gi;
const RE_NUM = /\d+(?:[.,]\d+)?/g;

/** Message normalisé : sans chemins, fichiers, nombres, URLs ni guillemets (→ `#`). */
export function normalize(msg: string): string {
  return msg
    .toLowerCase()
    .replace(RE_URL, "#")
    .replace(RE_QUOTED, "#")
    .replace(RE_PATH, "#")
    .replace(RE_FILENAME, "#")
    .replace(RE_HEX, "#")
    .replace(RE_NUM, "#")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, NORMALIZED_MAX);
}

/** Premier segment du message, sans chemin, coupé au mot (≤ 80 car.). */
function genericCause(msg: string): string {
  const first = msg.split("\n").find((l) => l.trim() !== "") ?? "";
  const seg = first.replace(RE_PATH, "").replace(/\s+/g, " ").replace(/[\s:;,—-]+$/, "").trim();
  if (seg === "") return "Aucun détail n'a été fourni par le moteur.";
  if (seg.length <= CAUSE_MAX) return seg;
  const cut = seg.slice(0, CAUSE_MAX - 1);
  const sp = cut.lastIndexOf(" ");
  return `${(sp > CAUSE_MAX / 2 ? cut.slice(0, sp) : cut).replace(/[\s:;,—-]+$/, "")}…`;
}

const cache = new Map<string, Classified>();

/** Classe un message d'erreur (mémoïsé, ≤ 5 000 entrées). */
export function classify(msg: string | null | undefined): Classified {
  const raw = msg ?? "";
  const hit = cache.get(raw);
  if (hit) return hit;
  let out: Classified | undefined;
  for (const r of RULES) {
    if (r.test.test(raw)) {
      out = { rule: r.id, key: `rule:${r.id}`, title: r.title, cause: r.cause, actions: r.actions };
      break;
    }
  }
  out ??= { rule: "generic", key: `raw:${normalize(raw)}`, title: GENERIC_TITLE, cause: genericCause(raw), actions: RD };
  if (cache.size >= CACHE_MAX) cache.clear();
  cache.set(raw, out);
  return out;
}

/** Nom de fichier d'un job : `source.name`, à défaut le dernier segment du chemin. */
export function jobFileName(job: Pick<Job, "source" | "id">): string {
  if (job.source.name) return job.source.name;
  const p = job.source.path ?? "";
  return p.split(/[\\/]/).filter(Boolean).pop() ?? job.id;
}

/** Libellé court d'un job : « Cours12.pdf · etude » (sans chemin). */
export function shortPath(job: Pick<Job, "source" | "vault" | "id">): string {
  const name = jobFileName(job);
  return job.vault ? `${name} · ${job.vault}` : name;
}

// Présentation PURE du scan du dossier de coffre (verdict, schéma ASCII, liste). Testée dans vaultScan.test.ts.
import type { VaultScan } from "../../ipc/api";

export type Tone = "ok" | "info" | "warn" | "error";
export interface Verdict {
  tone: Tone;
  title: string;
  detail: string;
}

/** Dernier segment d'un chemin (sépareurs `/` ou `\`). */
export function baseName(p: string): string {
  const parts = p.split(/[\\/]+/).filter(Boolean);
  return parts[parts.length - 1] ?? p;
}

/** Chemin de `child` relatif à `root` (sinon son nom seul). */
function relTo(root: string, child: string): string {
  const r = root.replace(/[\\/]+$/, "");
  return child.startsWith(r) && child.length > r.length ? child.slice(r.length).replace(/^[\\/]+/, "") : baseName(child);
}

/** Verdict en français simple. */
export function verdict(s: VaultScan): Verdict {
  const first = s.vaults[0];
  switch (s.kind) {
    case "vault":
      return { tone: "ok", title: "C'est un coffre Obsidian.", detail: `On l'utilisera tel quel${notes(first?.notes_estimate)}.` };
    case "parent":
      return {
        tone: "info",
        title: `Ce dossier contient ${s.vaults.length} coffre${s.vaults.length > 1 ? "s" : ""}${s.truncated ? " ou plus" : ""}.`,
        detail: "Choisis celui à utiliser comme coffre principal.",
      };
    case "empty":
      return { tone: "info", title: "Aucun coffre ici.", detail: "Ce dossier deviendra ton coffre (il sera préparé à la fin du questionnaire)." };
    case "missing":
      return { tone: "info", title: "Ce dossier n'existe pas encore.", detail: "Il sera créé et deviendra ton coffre." };
    case "inside_vault":
      return {
        tone: "warn",
        title: `Ce dossier est dans le coffre « ${first?.name ?? "?"} ».`,
        detail: "Mieux vaut choisir le coffre lui-même plutôt qu'un de ses sous-dossiers.",
      };
    default:
      return { tone: "error", title: "Dossier inutilisable.", detail: s.message ?? "Ce chemin ne peut pas être lu." };
  }
}

function notes(n: number | null | undefined): string {
  return n == null ? "" : ` (${n} note${n > 1 ? "s" : ""} à la racine)`;
}

/** Petit schéma d'arborescence (texte brut, une ligne par entrée). */
export function schemaLines(s: VaultScan): string[] {
  if (s.kind === "invalid") return [];
  const root = `${baseName(s.path) || s.path}/`;
  switch (s.kind) {
    case "vault":
      return [root, "└─ .obsidian/   ✓ coffre"];
    case "empty":
      return [root, "└─ (pas de .obsidian)   → deviendra le coffre"];
    case "missing":
      return [`${root}   (n'existe pas encore)`, "└─ .obsidian/   → créé au besoin"];
    case "inside_vault": {
      const v = s.vaults[0];
      return [`${v?.name ?? "?"}/   .obsidian ✓ coffre`, `└─ …/${root}   ← ton choix`];
    }
    default: {
      const rels = s.vaults.map((v) => relTo(s.path, v.path).replace(/\\/g, "/"));
      const width = Math.max(0, ...rels.map((r) => r.length)) + 2;
      const rows = rels.map((r, i) => `${i === rels.length - 1 ? "└─" : "├─"} ${`${r}/`.padEnd(width)}.obsidian ✓ coffre`);
      return [root, ...rows, ...(s.truncated ? ["└─ …"] : [])];
    }
  }
}

/** La liste de coffres reste affichée tant que la saisie est le dossier parent ou l'un de ses coffres. */
export function showVaultList(parent: { typed: string; scan: VaultScan } | null, value: string): boolean {
  if (!parent) return false;
  const v = value.trim();
  return v === parent.typed || parent.scan.vaults.some((f) => f.path === v);
}

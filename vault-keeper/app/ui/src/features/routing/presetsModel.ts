// Libellés purs du panneau « Règles préfaites » (testés).
import type { PresetDiff, PresetInfo, PresetRuleBrief } from "../../ipc/api";

const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

/** « 5 dossiers · 3 règles ». */
export function countLabel(p: Pick<PresetInfo, "folders" | "rules">): string {
  return `${plural(p.folders, "dossier", "dossiers")} · ${plural(p.rules, "règle", "règles")}`;
}

const ACTION_LABEL: Record<string, string> = {
  create: "crée une note",
  enrich: "enrichit une note",
  split: "découpe en fiches",
  merge: "fusionne",
  tag_link: "étiquette et relie",
  journal: "ajoute au journal du jour",
  tasks: "extrait les tâches",
};

/** « (cours|chapitre) → 01-Cours · découpe en fiches ». */
export function ruleLine(r: PresetRuleBrief): string {
  const to = r.folder ? ` → ${r.folder}` : "";
  const act = r.write_action ? ` · ${ACTION_LABEL[r.write_action] ?? r.write_action}` : "";
  return `${r.pattern}${to}${act}`;
}

/** Rien à ajouter : tout est déjà en place. */
export const isEmptyDiff = (d: PresetDiff): boolean => d.added_folders.length === 0 && d.added_rules.length === 0;

/** Phrase de l'aperçu (avant ajout). */
export function previewHeadline(d: PresetDiff): string {
  if (isEmptyDiff(d)) return "Tout est déjà dans ton profil : rien à ajouter.";
  const parts = [d.added_folders.length ? plural(d.added_folders.length, "dossier", "dossiers") : "", d.added_rules.length ? plural(d.added_rules.length, "règle", "règles") : ""].filter(Boolean);
  return `Va ajouter ${parts.join(" et ")}. Tes réglages actuels ne changent pas.`;
}

/** Phrase après ajout. */
export function resultHeadline(d: PresetDiff): string {
  if (isEmptyDiff(d)) return "Déjà en place : rien n'a changé.";
  const parts = [d.added_folders.length ? plural(d.added_folders.length, "dossier ajouté", "dossiers ajoutés") : "", d.added_rules.length ? plural(d.added_rules.length, "règle ajoutée", "règles ajoutées") : ""].filter(Boolean);
  return parts.join(" · ");
}

/** Ce qui est gardé tel quel (dossiers et règles déjà là). */
export function keptLabel(d: PresetDiff): string {
  const parts = [d.kept_folders.length ? plural(d.kept_folders.length, "dossier déjà là", "dossiers déjà là") : "", d.skipped_rules ? plural(d.skipped_rules, "règle déjà là", "règles déjà là") : ""].filter(Boolean);
  return parts.join(" · ");
}

/** L'ajout écrit dans le profil enregistré : on refuse s'il reste des changements non enregistrés. */
export const canAdd = (info: PresetInfo, dirty: boolean): boolean => !info.applied && !dirty;

// Catalogue simulé des presets d'usage (backend de démo). Reflet réduit de `presets/profiles/*.toml`.
import type { PresetDiff, PresetInfo, ProfileJson } from "./api";

interface MockRule {
  pattern: string;
  folder: string;
  write_action?: string;
}
interface MockPreset {
  id: string;
  name: string;
  summary: string;
  audience: string;
  folders: Record<string, string>;
  rules: MockRule[];
}

export const MOCK_PRESETS: MockPreset[] = [
  {
    id: "etudiant", name: "Cours / études", summary: "Range tes cours, exercices et examens, et découpe chaque cours en petites fiches.", audience: "Étudiant·e",
    folders: { "01-Cours": "#38bdf8", "02-Exercices": "#a3e635", "03-Examens": "#f43f5e" },
    rules: [{ pattern: "(examen|partiel)", folder: "03-Examens" }, { pattern: "(exercices?|corrig)", folder: "02-Exercices" }, { pattern: "(cours|chapitre)", folder: "01-Cours", write_action: "split" }],
  },
  {
    id: "dev", name: "Mémoire de dev", summary: "Garde tes décisions d'architecture, tes runbooks de bugs et tes notes d'API.", audience: "Développeur·se",
    folders: { "01-Projets": "#1f56f9", "02-Architecture": "#a752e0", "03-Debug-Runbooks": "#f58e2e", "04-APIs": "#71e052" },
    rules: [{ pattern: "(runbook|incident)", folder: "03-Debug-Runbooks" }, { pattern: "(openapi|endpoint)", folder: "04-APIs", write_action: "tag_link" }],
  },
  {
    id: "chercheur", name: "Recherche / lectures", summary: "Une fiche par lecture, une note par concept, et des synthèses pour relier le tout.", audience: "Chercheur·se, doctorant·e",
    folders: { "10-Lectures": "#22d3ee", "11-Concepts": "#e879f9", "12-Syntheses": "#fbbf24" },
    rules: [{ pattern: "(arxiv|publication)", folder: "10-Lectures" }, { pattern: "(définition|théorème)", folder: "11-Concepts" }],
  },
  {
    id: "perso", name: "Vie perso / admin", summary: "Classe tes papiers, ta santé et tes finances. Rien de tout ça ne quitte ton ordinateur.", audience: "Tout le monde",
    folders: { "21-Administratif": "#f87171", "22-Sante": "#4ade80", "23-Finances": "#fcd34d" },
    rules: [{ pattern: "facture", folder: "21-Administratif" }, { pattern: "(ordonnance|mutuelle)", folder: "22-Sante" }],
  },
  {
    id: "pro", name: "Travail / réunions", summary: "Range tes comptes rendus de réunion, tes clients et tes tâches.", audience: "Salarié·e, indépendant·e",
    folders: { "60-Reunions": "#60a5fa", "61-Clients": "#fb923c", "Tâches": "#f472b6" },
    rules: [{ pattern: "(réunion|meeting)", folder: "60-Reunions" }, { pattern: "(todo|tâches)", folder: "Tâches", write_action: "tasks" }],
  },
  {
    id: "veille", name: "Lecture / veille", summary: "Trie les articles, les newsletters et ta pile « à lire plus tard ».", audience: "Curieux·se, veilleur·se",
    folders: { "30-Articles": "#38bdf8", "31-Newsletters": "#c084fc", "32-A-lire": "#fbbf24" },
    rules: [{ pattern: "(newsletter|digest)", folder: "31-Newsletters" }, { pattern: "(article|blog)", folder: "30-Articles" }],
  },
  {
    id: "journal", name: "Journal", summary: "Une page par jour pour ton journal. Il reste sur ton ordinateur, jamais dans le cloud.", audience: "Tout le monde",
    folders: { Journal: "#a78bfa", Bilans: "#2dd4bf" },
    rules: [{ pattern: "(journal|diary)", folder: "Journal", write_action: "journal" }, { pattern: "(bilan|rétrospective)", folder: "Bilans" }],
  },
  {
    id: "recettes", name: "Recettes", summary: "Garde tes recettes, tes menus de la semaine et tes listes de courses.", audience: "Cuisinier·ère",
    folders: { "50-Recettes": "#fb7185", "51-Menus": "#facc15", "52-Courses": "#4ade80" },
    rules: [{ pattern: "(menu|meal.plan)", folder: "51-Menus" }, { pattern: "(recette|recipe)", folder: "50-Recettes" }],
  },
];

export function presetOf(id: string): MockPreset {
  const p = MOCK_PRESETS.find((x) => x.id === id);
  if (!p) throw new Error(`preset inconnu : ${id}`);
  return p;
}

function targetVaultOf(profile: ProfileJson) {
  return (profile.default_vault ? profile.vaults.find((v) => v.id === profile.default_vault) : undefined) ?? profile.vaults[0];
}

export function presetDiff(p: MockPreset, profile: ProfileJson): PresetDiff {
  const have = targetVaultOf(profile)?.folders ?? {};
  const names = Object.keys(p.folders);
  const fresh = p.rules.filter((r) => !profile.routing.rules.some((x) => x.pattern === r.pattern));
  return {
    id: p.id,
    name: p.name,
    added_folders: names.filter((n) => !(n in have)),
    kept_folders: names.filter((n) => n in have),
    added_rules: fresh.map((r) => ({ pattern: r.pattern, folder: r.folder, write_action: r.write_action ?? null })),
    skipped_rules: p.rules.length - fresh.length,
  };
}

export function presetInfo(p: MockPreset, profile: ProfileJson): PresetInfo {
  const d = presetDiff(p, profile);
  return { id: p.id, name: p.name, summary: p.summary, audience: p.audience, folders: Object.keys(p.folders).length, rules: p.rules.length, applied: d.added_folders.length + d.added_rules.length === 0 };
}

/** Ajout idempotent : ne touche ni aux dossiers ni aux règles existants. */
export function applyMockPreset(p: MockPreset, profile: ProfileJson): [ProfileJson, PresetDiff] {
  const diff = presetDiff(p, profile);
  const vault = targetVaultOf(profile);
  const vaults = profile.vaults.map((v) => (v === vault ? { ...v, folders: { ...v.folders, ...Object.fromEntries(diff.added_folders.map((n) => [n, { color: p.folders[n], default_type: "note" }])) } } : v));
  const rules = [...profile.routing.rules, ...diff.added_rules.map((r) => ({ pattern: r.pattern, on: "name" as const, action: "route" as const, vault: vault?.id, folder: r.folder ?? undefined, write_action: r.write_action ?? undefined }))];
  return [{ ...profile, vaults, routing: { rules } }, diff];
}

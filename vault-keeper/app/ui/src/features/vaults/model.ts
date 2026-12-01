// Logique pure de l'écran Coffres (testée sans DOM). Modèle affiché :
// « N coffres indépendants ; un coffre = une config ; chaque source mène à un coffre ;
//   le coffre ★ reçoit ce qui n'a pas de destination ».
import type { LlmPolicy, ProfileJson, VaultBackup, VaultCandidate, VaultCfg, VaultDetection, VaultRefs } from "../../ipc/api";

export type Role = "default" | "agent_memory" | "preferences";

export const ROLE_LABEL: Record<Role, string> = {
  default: "par défaut",
  agent_memory: "mémoire des agents",
  preferences: "préférences",
};

export const ROLE_HELP: Record<Role, string> = {
  default: "Reçoit les dépôts « Automatique » sans règle, le texte collé et la CLI.",
  agent_memory: "Reçoit les récaps et faits des sessions d'agents (projets, runbooks).",
  preferences: "Reçoit tes préférences et habitudes repérées pendant les sessions.",
};

export const SENS_LABEL = { public: "publique", private: "privée", secret: "secrète" } as const;
export const SENS_HELP = {
  public: "Rien de sensible : tout fournisseur autorisé.",
  private: "Cloud autorisé après masquage des secrets.",
  secret: "100 % local : rien ne quitte la machine.",
} as const;

export const POLICY_LABEL = { review: "je valide tout", auto: "auto si confiance haute", never_llm: "sans IA" } as const;

export const LLM_POLICY_LABEL: Record<LlmPolicy, string> = {
  local_only: "local uniquement",
  local_first: "local d'abord",
  cloud_first: "cloud d'abord",
  off: "IA coupée",
};

export const TASKS = ["classify", "distill", "recap"] as const;
export const TASK_LABEL: Record<(typeof TASKS)[number], string> = { classify: "classer", distill: "rédiger", recap: "récap" };

/** Coffre par défaut effectif : `default_vault` s'il existe, sinon le premier (comme le moteur). */
export function defaultVaultId(p: ProfileJson): string | undefined {
  const d = p.default_vault ?? undefined;
  return d && p.vaults.some((v) => v.id === d) ? d : p.vaults[0]?.id;
}

/** Ce qui mène à un coffre (calculé sur le profil en cours d'édition). */
export function refsOf(p: ProfileJson, id: string): VaultRefs {
  return {
    is_default: defaultVaultId(p) === id,
    watchers: p.watchers.filter((w) => w.vault === id).map((w) => w.id),
    rules: p.routing.rules.filter((r) => r.vault === id).map((r) => r.pattern),
    agent_memory: p.capture?.vault === id,
    preferences: p.capture?.prefs_vault === id,
  };
}

export function rolesOf(refs: VaultRefs): Role[] {
  const out: Role[] = [];
  if (refs.is_default) out.push("default");
  if (refs.agent_memory) out.push("agent_memory");
  if (refs.preferences) out.push("preferences");
  return out;
}

/** Donne (ou retire) un rôle à un coffre. Un rôle n'appartient qu'à un seul coffre : il se déplace. */
export function setRole(p: ProfileJson, id: string, role: Role, on: boolean): ProfileJson {
  if (role === "default") {
    // Le rôle « par défaut » ne se retire pas : il passe à un autre coffre.
    return on ? { ...p, default_vault: id } : p;
  }
  const capture = { enabled: true, ...p.capture };
  const key = role === "agent_memory" ? "vault" : "prefs_vault";
  if (on) capture[key] = id;
  else if (capture[key] === id) capture[key] = null;
  return { ...p, capture };
}

/** Remplace un coffre par une version modifiée (immuable). */
export function patchVault(p: ProfileJson, id: string, patch: Partial<VaultCfg>): ProfileJson {
  return { ...p, vaults: p.vaults.map((v) => (v.id === id ? { ...v, ...patch } : v)) };
}

/** Une ligne de résumé, affichée sous le nom (sans répéter le mot « coffre »). */
export function summary(p: ProfileJson, v: VaultCfg): string {
  const refs = refsOf(p, v.id);
  const nFolders = Object.keys(v.folders).length;
  const parts = [
    SENS_LABEL[v.sensitivity],
    v.policy === "auto" ? `auto ≥ ${v.auto_threshold}` : POLICY_LABEL[v.policy],
    `${nFolders} dossier${nFolders > 1 ? "s" : ""}`,
    refs.watchers.length ? `${refs.watchers.length} source${refs.watchers.length > 1 ? "s" : ""} suivie${refs.watchers.length > 1 ? "s" : ""}` : "aucune source suivie",
  ];
  if (v.llm_policy) parts.push(`IA : ${LLM_POLICY_LABEL[v.llm_policy]}`);
  return parts.join(" · ");
}

const ID_RE = /^[A-Za-z0-9_-]{1,64}$/;

/** Message d'erreur d'un identifiant, ou null s'il est valable. */
export function idError(id: string, taken: string[]): string | null {
  if (!ID_RE.test(id)) return "lettres, chiffres, - et _ uniquement";
  if (taken.includes(id)) return "déjà pris";
  return null;
}

/** Candidats proposés à l'ajout (ceux déjà enregistrés sont signalés, pas recochés). */
export function candidatesOf(d: VaultDetection): VaultCandidate[] {
  if (d.kind === "vault") return [d.vault];
  if (d.kind === "parent") return d.vaults;
  return [];
}

/** Phrase de détection : « c'est un coffre » / « ce dossier contient 3 coffres : lesquels ? ». */
export function detectionTitle(d: VaultDetection): string {
  if (d.kind === "vault") return d.vault.already ? `Déjà enregistré sous « ${d.vault.already} ».` : "C'est un coffre Obsidian.";
  if (d.kind === "none") return d.reason;
  const n = d.vaults.length;
  return n === 1 ? "Ce dossier contient 1 coffre." : `Ce dossier contient ${n} coffres : lesquels ajouter ?`;
}

/** Types de notes : texte « title, date » ⇄ liste. */
export const parseFields = (s: string): string[] =>
  s
    .split(",")
    .map((x) => x.trim())
    .filter(Boolean);

// ------------------------------------------------------------------ vue liste + détail

/** Glyphes partagés avec la configuration guidée (mêmes choix, même dessin). */
export const SENS_GLYPH = { public: "░", private: "▒", secret: "▓" } as const;
export const POLICY_GLYPH = { review: "✓", auto: "↻", never_llm: "∅" } as const;
export const POLICY_HELP = {
  review: "Chaque écriture t'attend dans « À réviser ».",
  auto: "Appliqué seul au-dessus du seuil, le reste t'attend. Tout reste annulable.",
  never_llm: "Classement par règles seulement, aucun modèle appelé.",
} as const;

/** Dernier segment d'un chemin (« ~/Obsidian/ULBVault » → « ULBVault »). */
export function basename(path: string): string {
  const parts = path.replace(/[\\/]+$/, "").split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** Couleurs des dossiers dans l'ordre (null = dossier sans couleur), pour la mini-bande de la liste. */
export function swatches(v: VaultCfg, max = 12): (string | null)[] {
  return Object.values(v.folders)
    .slice(0, max)
    .map((f) => f.color ?? null);
}

export type HealthTone = "ok" | "warn" | "unknown";

/** État du dossier : trouvé et reconnu comme coffre, ou à vérifier. */
export function healthOf(h: { exists: boolean; obsidian: boolean } | undefined): { tone: HealthTone; label: string } {
  if (!h) return { tone: "unknown", label: "vérification…" };
  if (!h.exists) return { tone: "warn", label: "dossier introuvable" };
  if (!h.obsidian) return { tone: "warn", label: "pas de .obsidian/ : est-ce bien un coffre ?" };
  return { tone: "ok", label: "coffre trouvé" };
}

/** Coffre à afficher : la sélection mémorisée si elle existe encore, sinon le coffre par défaut. */
export function pickSelected(p: ProfileJson, wanted: string | null): string | null {
  if (wanted && p.vaults.some((v) => v.id === wanted)) return wanted;
  return defaultVaultId(p) ?? null;
}

/** Nombre d'entrées qui alimentent un coffre (sources suivies + règles + rôles). */
export function feedCount(p: ProfileJson, id: string): number {
  const r = refsOf(p, id);
  return r.watchers.length + r.rules.length + rolesOf(r).length;
}

/** Résumé et tonalité de toast pour `backupVaults()` (VK-13). */
export function backupFeedback(reports: VaultBackup[]): { text: string; level: "ok" | "info" | "warn" | "error" } {
  if (reports.length === 0) {
    return { text: "Aucun coffre sauvegardé", level: "info" };
  }
  const parts = reports.map((r) => {
    if (r.error) return `${r.vault} : échec — ${r.error}`;
    if (r.skipped_no_repo) return `${r.vault} : ignoré (aucun dépôt Git)`;
    if (r.committed) {
      const pushNote = r.pushed === true ? " (poussé)" : r.pushed === false ? " (sans remote origin)" : "";
      return `${r.vault} : ${r.files} fichier(s) sauvegardé(s)${pushNote}`;
    }
    return `${r.vault} : déjà à jour (aucun changement)`;
  });
  const level: "ok" | "info" | "warn" | "error" = reports.some((r) => !!r.error)
    ? "error"
    : reports.some((r) => r.skipped_no_repo)
      ? "warn"
      : reports.some((r) => r.committed)
        ? "ok"
        : "info";
  return { text: parts.join(" · "), level };
}

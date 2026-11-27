// Corpus français du backend de démo : cours ULB, notes perso/travail, erreurs réalistes, markdown de revue.
import type { DocKind } from "../generated/DocKind";
import { chance, int, pick, type Rng } from "./rng";

export interface Course {
  /** Matière (sous-dossier de BA1). */
  subject: "MATH" | "INFO" | "PHYS";
  /** Dossier du cours, relatif au coffre « etude ». */
  dir: string;
  name: string;
  kind: DocKind;
  tags: string[];
  chapters: string[];
  /** Phrases modèles (`{t}` = chapitre). */
  sentences: string[];
}

const mk = (subject: Course["subject"], folder: string, name: string, tags: string[], chapters: string[], sentences: string[]): Course => ({
  subject,
  dir: `BA1/${subject}/${folder}`,
  name,
  kind: "cours",
  tags,
  chapters,
  sentences,
});

export const COURSES: Course[] = [
  mk("MATH", "F114 Mathématiques Q2", "Mathématiques Q2", ["maths", "analyse"], [
    "Suites numériques", "Limites de suites", "Séries numériques", "Critères de convergence", "Fonctions continues", "Dérivabilité", "Théorème des accroissements finis", "Développements limités", "Formule de Taylor", "Intégrale de Riemann", "Primitives", "Techniques d'intégration", "Intégrales généralisées", "Équations différentielles linéaires", "Nombres complexes",
  ], [
    "Le chapitre « {t} » rassemble les définitions et les résultats à connaître pour l'examen de juin.",
    "Avant d'appliquer un théorème sur {t}, vérifier systématiquement ses hypothèses (continuité, dérivabilité, monotonie).",
    "Exemple type d'examen sur {t} : calculer une limite, puis justifier chaque étape par un résultat du cours.",
    "Erreur fréquente en {t} : oublier le cas limite et conclure trop vite sans contre-exemple.",
    "Lien avec les TP : les exercices 3 à 7 portent directement sur {t}.",
  ]),
  mk("INFO", "F101 Programmation Q1", "Programmation Q1", ["info", "python"], [
    "Variables et types", "Instructions conditionnelles", "Boucles", "Fonctions", "Récursivité", "Listes et tuples", "Dictionnaires et ensembles", "Chaînes de caractères", "Fichiers et exceptions", "Modules et paquets", "Classes et objets", "Héritage", "Tests unitaires", "Complexité intuitive", "Débogage",
  ], [
    "En Python, {t} se résume à quelques idées simples : lire le code à voix haute aide à repérer les erreurs.",
    "À retenir sur {t} : toujours tester avec un cas vide, un cas minimal et un cas limite.",
    "Dans le projet de Q1, {t} intervient dès la deuxième étape ; prévoir des fonctions courtes et nommées clairement.",
    "Piège classique autour de {t} : modifier une liste pendant qu'on la parcourt.",
    "Voir le TP correspondant pour une série d'exercices corrigés sur {t}.",
  ]),
  mk("INFO", "F102 Fonctionnement des ordinateurs Q1", "Fonctionnement des ordinateurs Q1", ["info", "architecture"], [
    "Représentation binaire", "Complément à deux", "Virgule flottante", "Algèbre de Boole", "Portes logiques", "Circuits combinatoires", "Bascules et registres", "Mémoire cache", "Architecture du processeur", "Jeu d'instructions", "Assembleur", "Pile et appels de fonctions", "Systèmes d'exploitation", "Processus et ordonnancement", "Entrées-sorties",
  ], [
    "Sur {t}, le cours insiste sur le lien entre le schéma logique et le comportement observé en simulation.",
    "Pour l'examen, savoir refaire à la main un exemple complet sur {t}, avec les valeurs intermédiaires.",
    "{t} : attention aux conventions (octets de poids fort en premier ou non) rappelées en séance.",
    "Les ordres de grandeur utiles pour {t} : latence du cache de l'ordre de la nanoseconde, mémoire vive quelques dizaines de ns, disque de l'ordre de la ms.",
    "Résumé en une phrase de {t} : une abstraction matérielle qui cache la complexité au niveau supérieur.",
  ]),
  mk("MATH", "F111 Algèbre linéaire Q1", "Algèbre linéaire Q1", ["maths", "algebre"], [
    "Systèmes linéaires", "Matrices", "Élimination de Gauss", "Espaces vectoriels", "Sous-espaces", "Bases et dimension", "Applications linéaires", "Noyau et image", "Déterminants", "Valeurs propres", "Diagonalisation", "Produit scalaire", "Orthogonalité", "Groupes (introduction)", "Anneaux et corps",
  ], [
    "{t} : la définition est courte, mais la démonstration du résultat principal demande de bien maîtriser les chapitres précédents.",
    "Méthode pour {t} : poser le système, réduire par Gauss, interpréter les pivots.",
    "Un sous-groupe distingué est stable par conjugaison ; ce réflexe sert aussi pour {t}.",
    "Exercice classique sur {t} : montrer qu'une famille est libre puis qu'elle engendre l'espace.",
    "Attention en {t} : une matrice carrée n'est pas toujours diagonalisable, même si son déterminant est non nul.",
  ]),
  mk("INFO", "F103 Algorithmique Q2", "Algorithmique Q2", ["info", "algo"], [
    "Complexité asymptotique", "Tris élémentaires", "Tri fusion", "Tri rapide", "Piles et files", "Listes chaînées", "Arbres binaires", "Arbres de recherche", "Tas et files de priorité", "Tables de hachage", "Graphes", "Parcours en largeur", "Parcours en profondeur", "Plus courts chemins", "Programmation dynamique",
  ], [
    "Pour {t}, noter la complexité dans le meilleur cas, le pire cas et en moyenne ; l'examen demande de justifier chacune.",
    "Pseudo-code de {t} : invariant de boucle, cas de base, terminaison.",
    "Comparer {t} avec l'approche naïve : le gain asymptotique devient visible dès quelques milliers d'éléments.",
    "Dans le projet d'algorithmique, {t} sert de brique pour la recherche du plus court chemin sur un graphe pondéré.",
    "À savoir refaire au tableau : une exécution pas à pas de {t} sur un petit exemple.",
  ]),
  mk("PHYS", "F105 Physique Q1", "Physique Q1", ["physique"], [
    "Cinématique", "Vecteurs et repères", "Lois de Newton", "Frottements", "Travail et énergie", "Conservation de l'énergie", "Quantité de mouvement", "Chocs", "Rotation", "Moment cinétique", "Oscillateurs", "Ondes", "Gravitation", "Statique des fluides", "Thermodynamique (introduction)",
  ], [
    "En {t}, commencer par un schéma annoté et choisir le repère avant d'écrire la moindre équation.",
    "Vérifier l'homogénéité des unités dans chaque résultat de {t} : c'est le test le plus rapide.",
    "Sur {t}, l'examen mélange souvent un calcul littéral et une application numérique avec trois chiffres significatifs.",
    "Ordre de grandeur pour {t} : toujours confronter le résultat à une situation du quotidien.",
    "TP associé à {t} : mesures, incertitudes et rapport de deux pages.",
  ]),
];

/** Documents de cours : Cours1..15, TP, séances (noms réalistes, comme sur le disque de l'étudiant). */
export function courseDocs(c: Course): { name: string; chapter: string; path: string }[] {
  const base = `/Users/Jawad/Documents/ULB - Sciences Informatiques/${c.dir}`;
  const out: { name: string; chapter: string; path: string }[] = [];
  c.chapters.forEach((ch, i) => out.push({ name: `Cours${i + 1}.pdf`, chapter: ch, path: `${base}/Cours${i + 1}.pdf` }));
  for (let i = 1; i <= 10; i++) out.push({ name: `TP${i}.pdf`, chapter: c.chapters[(i * 3) % 15], path: `${base}/TP${i}.pdf` });
  for (let i = 1; i <= 5; i++) out.push({ name: `Séance_${i}_tp_${(i % 4) + 1}.pdf`, chapter: c.chapters[(i * 4) % 15], path: `${base}/Séances/Séance_${i}_tp_${(i % 4) + 1}.pdf` });
  return out;
}

/* ------------------------------ perso / travail ------------------------------ */

export interface Seed {
  folder: string;
  title: string;
  tags: string[];
  text: string;
}

const MONTH = "2026-11";
const journalThemes = ["révisions de Q2", "séance de sport et courses", "avancement du projet Vault Keeper", "appel avec la famille", "soirée cuisine", "séance à la bibliothèque", "réflexion sur les cours de crypto", "ménage du coffre Obsidian"];

export function persoSeeds(r: Rng): Seed[] {
  const out: Seed[] = [];
  for (let d = 26; d >= 1; d--) {
    out.push({ folder: "01-Journal", title: `Journal ${MONTH}-${String(d).padStart(2, "0")}`, tags: ["journal"], text: `Journée consacrée à ${pick(r, journalThemes)}. Ce qui a bien marché : une session de travail de deux heures sans interruption. À améliorer : se coucher plus tôt.` });
  }
  const admin = ["Facture EDF novembre 2026", "Mutuelle — remboursement dentiste", "Bail du kot à Ixelles", "Déclaration d'impôts 2025", "Contrat internet Proximus", "Assurance habitation — attestation", "Inscription ULB 2026-2027", "Dossier de bourse d'études", "Abonnement STIB annuel", "Renouvellement du passeport"];
  admin.forEach((t) => out.push({ folder: "02-Administratif", title: t, tags: ["admin"], text: `Document administratif : ${t.toLowerCase()}. Échéance à surveiller dans l'agenda ; l'original numérisé est archivé dans le coffre.` }));
  const lectures = ["Gödel, Escher, Bach", "Shannon 1948 — théorie de l'information", "Clean Code", "Structure et interprétation des programmes", "Le Petit Prince", "Sapiens", "Lempel & Ziv 1977"];
  lectures.forEach((t) => out.push({ folder: "03-Lectures", title: `Fiche de lecture — ${t}`, tags: ["lecture"], text: `Notes de lecture sur ${t}. Passages retenus, idées à relier aux cours (groupes de symétrie, entropie, compression).` }));
  const projets = ["Home lab RPi5", "Serveur Jellyfin", "Sync Vault automatisé", "Site portfolio", "Automatisation LIC Flex", "Hooks multi-agents"];
  projets.forEach((t) => out.push({ folder: "04-Projets perso", title: t, tags: ["projet"], text: `Projet personnel « ${t} » : objectifs, matériel, étapes restantes et liens vers les runbooks associés.` }));
  const cuisine = ["Carbonade flamande", "Waterzooi de poulet", "Dahl de lentilles corail", "Gaufres de Liège", "Ramen maison", "Houmous"];
  cuisine.forEach((t) => out.push({ folder: "05-Cuisine", title: t, tags: ["recette"], text: `Recette : ${t}. Ingrédients pour quatre personnes, temps de préparation et astuces notées après essai.` }));
  ["Idée : synthèse vocale des cours", "Idée : flashcards depuis les fiches", "À lire : article sur les arbres B", "Courses à ne pas oublier"].forEach((t) =>
    out.push({ folder: "00-Inbox", title: t, tags: [], text: `Note rapide non classée : ${t.toLowerCase()}.` }),
  );
  return out;
}

export function travailSeeds(r: Rng): Seed[] {
  const out: Seed[] = [];
  ["Architecture", "Roadmap", "Pipeline d'ingestion", "Revue de la file", "Politique de sensibilité", "Budget LLM", "Journal des décisions"].forEach((t) =>
    out.push({ folder: "01-Projets/Vault Keeper", title: `Vault Keeper — ${t}`, tags: ["projet", "architecture"], text: `${t} : le moteur Rust orchestre l'ingestion et seule la crate vk-vault écrit dans un coffre, via un plan d'écriture atomique et annulable.` }),
  );
  for (let d = 24; d >= 2; d -= 2) {
    out.push({ folder: "02-Réunions", title: `${MONTH}-${String(d).padStart(2, "0")} Point hebdo`, tags: ["reunion"], text: `Compte rendu du point hebdomadaire : ${pick(r, ["priorités de la semaine", "revue de la file de tâches", "budget des appels LLM", "bugs de l'interface", "préparation de la démo"])}. Décisions et actions listées ci-dessous.` });
  }
  ["Index de recherche vide", "Ollama injoignable", "Erreur 429 du fournisseur", "PDF illisible", "Tesseract ne lit pas les PDF", "Restauration depuis git", "Écriture refusée : empreinte différente"].forEach((t) =>
    out.push({ folder: "03-Runbooks", title: `Runbook — ${t}`, tags: ["debug", "runbook"], text: `Symptôme : ${t.toLowerCase()}. Cause probable, vérifications à faire dans l'ordre, puis correctif et prévention.` }),
  );
  ["Atelier Dupont — devis", "Cabinet Lambert — maquette", "Association Mosaïque — site"].forEach((t) => out.push({ folder: "04-Clients", title: t, tags: ["client"], text: `Dossier client : ${t}. Périmètre, échéances et facturation.` }));
  return out;
}

/* ------------------------------ notes : corps markdown ------------------------------ */

export function courseBody(r: Rng, c: Course, chapter: string, source: string, links: string[]): string {
  const sents = c.sentences.map((s) => s.replaceAll("{t}", chapter.toLowerCase()));
  const lines = [
    `# ${chapter}`,
    "",
    `> Source : ${source} — ${c.name}`,
    "",
    "## Définitions",
    `- ${sents[0]}`,
    `- ${sents[1]}`,
    "",
    "## À retenir",
    `- ${sents[2]}`,
    `- ${sents[3]}`,
    "",
    "## Pour aller plus loin",
    sents[4],
  ];
  if (chance(r, 0.4)) lines.push("", "| Notion | Où la revoir |", "|---|---|", `| ${chapter} | ${source} |`, `| Exercices | TP${int(r, 1, 10)}.pdf |`);
  if (links.length) lines.push("", "## Voir aussi", ...links.map((l) => `- [[${l}]]`));
  return lines.join("\n");
}

export function seedBody(s: Seed, links: string[]): string {
  const lines = [`# ${s.title}`, "", s.text, "", "## Détails", "- Dernière mise à jour automatique par Vault Keeper.", "- Voir les liens ci-dessous pour le contexte."];
  if (links.length) lines.push("", "## Voir aussi", ...links.map((l) => `- [[${l}]]`));
  return lines.join("\n");
}

/* ------------------------------ erreurs de tâches ------------------------------ */

export interface FailureInfo {
  error: string;
  stage: "convert" | "classify" | "distill" | "plan" | "apply" | "archive";
}

/** Erreur réaliste pour un document donné (chemin absolu + nom). `n` = variante tirée au hasard. */
export function failureFor(r: Rng, name: string, path: string, vault: string): FailureInfo {
  const dir = path.slice(0, path.lastIndexOf("/"));
  const table: (() => FailureInfo)[] = [
    () => ({ stage: "convert", error: `tesseract : Error in pixReadStream: Pdf reading is not supported Leptonica Error in pixRead: pix not read: ${path} Error in pixRead: image file not found` }),
    () => ({ stage: "convert", error: `${name} : PDF illisible (PDF error: failed parsing cross reference table: invalid start value)` }),
    () => ({ stage: "distill", error: "anthropic : HTTP 429 Too Many Requests — rate_limit_error : le nombre de tokens par minute est dépassé pour cette organisation (retry-after : 34 s) ; requête abandonnée après 4 tentatives" }),
    () => ({ stage: "distill", error: "openai : délai dépassé après 120 s (timeout) en attente de la réponse de https://api.openai.com/v1/chat/completions ; la requête a été annulée côté client" }),
    () => ({ stage: "distill", error: "quota mensuel atteint : 5,00 $ dépensés sur 5,00 $ (budget « anthropic », mode strict) — le job reprendra au prochain cycle ou après relèvement du budget dans Modèles" }),
    () => ({ stage: "convert", error: `permission refusée (os error 13) : impossible de lire ${path} — Operation not permitted. Accorder l'accès complet au disque à Vault Keeper dans Réglages Système › Confidentialité et sécurité` }),
    () => ({ stage: "classify", error: "ollama : connexion refusée (http://127.0.0.1:11434) — Connection refused (os error 61) ; le démon est-il lancé ? (commande « ollama serve »)" }),
    () => ({ stage: "distill", error: "réponse du modèle invalide : JSON attendu, erreur à la ligne 14 colonne 3 (expected `,` or `}`) ; 3 réparations automatiques tentées sans succès" }),
    () => ({ stage: "apply", error: `refus d'appliquer : « ${dir.split("/").slice(-2).join("/")}/${name.replace(/\.\w+$/, "")}.md » a changé depuis la planification (empreinte différente) ; replanifier le job` }),
    () => ({ stage: "plan", error: "contexte trop long : 187 342 tokens estimés pour une fenêtre de 32 768 (qwen2.5:7b) ; découpage impossible sans perte d'information" }),
    () => ({ stage: "convert", error: `conversion : pdftotext a échoué (code 1) : Syntax Error: Couldn't read xref table — ${name}` }),
    () => ({ stage: "convert", error: `${name} : fichier chiffré, mot de passe requis (PDF protégé) ; ignoré` }),
    () => ({ stage: "archive", error: "disque plein : écriture impossible dans ~/Library/Application Support/vault-keeper/archive (os error 28 : No space left on device)" }),
    () => ({ stage: "classify", error: `politique : sensibilité « secret » ; envoi vers un fournisseur cloud refusé pour le coffre « ${vault} » (llm_policy = local_only)` }),
  ];
  const weights = [4, 3, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1];
  const total = weights.reduce((a, b) => a + b, 0);
  let x = r() * total;
  let i = 0;
  for (; i < weights.length - 1; i++) {
    x -= weights[i];
    if (x < 0) break;
  }
  return table[i]();
}

/** Erreur « très longue » (≈ 2000 caractères) : trace empilée plausible, tronquée à `len`. */
export function longError(seed: string, len = 2000): string {
  const frames = [
    "vk_pipeline::stage::convert::run_ocr",
    "vk_pipeline::engine::Engine::process_job",
    "vk_queue::worker::Worker::step",
    "tokio::runtime::task::core::Core<T,S>::poll",
    "std::sys::pal::unix::thread::Thread::new::thread_start",
  ];
  let s = `${seed} — Caused by: tesseract a échoué (code 1) : Error in pixReadStream: Pdf reading is not supported. Leptonica Error in pixRead: pix not read. `;
  let i = 0;
  while (s.length < len) {
    s += `#${i} ${frames[i % frames.length]} at /rustc/abc123/library/core/src/ops/function.rs:${250 + i}:5 — contexte : /Users/Jawad/Documents/ULB - Sciences Informatiques/BA1/MATH/F114 Mathématiques Q2/Séances/Cours${(i % 15) + 1}.pdf ; `;
    i++;
  }
  return s.slice(0, len);
}

/* ------------------------------ markdown de revue ------------------------------ */

export function reviewNoteBody(r: Rng, c: Course, chapter: string, source: string): string {
  const ex = int(r, 2, 9);
  const stem = source.replace(/\.\w+$/, "").replace(/ \(\d+\)$/, "");
  const notation =
    c.subject === "INFO"
      ? ["- Pseudo-code : voir l'encadré ci-dessous ; la complexité est notée $O(n \\log n)$ dans le meilleur des cas.", "1. Énoncer l'invariant avant d'écrire la boucle.", "2. Traiter le cas de base en premier.", "3. Justifier la terminaison par une quantité strictement décroissante."]
      : ["- Notation : $u_n$, $\\lim_{n\\to\\infty} u_n = \\ell$ lorsque la quantité converge.", "1. Unicité du résultat lorsqu'il existe.", "2. Stabilité par les opérations usuelles (somme, produit).", "3. Si $|u_n - \\ell| < \\varepsilon$ pour $n \\geq N$, alors le critère de Cauchy est satisfait."];
  return [
    `# ${stem} — ${chapter}`,
    "",
    "## Résumé",
    `${chapter} : notions essentielles du chapitre, reformulées à partir de ${source}. Les démonstrations longues sont référencées plutôt que recopiées.`,
    "",
    "## Définitions",
    `- **${chapter}** : voir la définition formelle du cours, page ${int(r, 2, 14)}.`,
    notation[0],
    "",
    "## Propriétés",
    notation[1],
    notation[2],
    notation[3],
    "",
    "## Exemple résolu",
    `Exercice ${ex} du TP : appliquer la méthode du cours à un cas simple, puis vérifier le résultat sur un exemple numérique.`,
    "",
    "| Étape | Action | Vérification |",
    "|---|---|---|",
    "| 1 | Poser les hypothèses | Cas limite testé |",
    "| 2 | Appliquer le résultat du cours | Unités / types cohérents |",
    "",
    "## Liens",
    `- [[${c.name} — plan du cours]]`,
    `- [[Méthodes d'examen — ${c.subject}]]`,
  ].join("\n");
}

export const PROMPT_TEXT = (name: string, chapter: string, long: boolean): string => {
  const base = [
    "[système]",
    "Tu es l'assistant de classement de Vault Keeper. Tu reçois un document déjà converti en texte ; tu proposes un plan d'écriture (jamais de suppression, jamais de réécriture d'une note existante).",
    "Réponds uniquement par un objet JSON conforme au schéma fourni. Les titres sont en français, sans date dans le nom de fichier.",
    "",
    "[contexte du coffre]",
    "Dossiers : BA1/MATH, BA1/INFO, BA1/PHYS, 00-Inbox. Types : cours, fiche, exercice. Sensibilité : private.",
    "",
    `[document : ${name}]`,
    `Chapitre — ${chapter}`,
  ];
  const para = `Définition. Une suite réelle (u_n) converge vers ℓ si, pour tout ε > 0, il existe un rang N tel que |u_n − ℓ| < ε dès que n ≥ N. Propriété. La limite, lorsqu'elle existe, est unique. Exemple. La suite 1/n converge vers 0. `;
  return base.join("\n") + "\n" + (long ? para.repeat(120) : para.repeat(4));
};

// Contenu de la visite guidée (lot C1). Ajouter une étape = une entrée ici + un `data-tour` sur l'élément
// (docs/extending/add-tour-step.md). Tous les textes de la visite vivent dans ce fichier.
export type Placement = "top" | "bottom" | "left" | "right";

export interface TourStep {
  id: string;
  /** Valeur de l'attribut `data-tour` de l'élément à mettre en lumière. */
  target: string;
  /** Page (id de nav.ts) à ouvrir avant l'étape. */
  page?: string;
  title: string;
  body: string;
  /** Côté préféré de la bulle (sinon : là où il y a le plus de place). */
  placement?: Placement;
}

export const TOUR_UI = {
  prev: "Précédent",
  next: "Suivant",
  finish: "Terminer",
  skip: "Passer",
  label: "Visite guidée",
  restart: "Relancer la visite guidée",
};

export const TOUR_STEPS: TourStep[] = [
  {
    id: "nav",
    target: "nav",
    page: "home",
    title: "Le menu, à gauche",
    body: "Les écrans sont rangés par usage : Accueil, Rechercher, Déposer, puis Activité, Configuration et Réglages. Clique sur un nom pour y aller, ou utilise ⌘ + un chiffre.",
    placement: "right",
  },
  {
    id: "home",
    target: "home-stats",
    page: "home",
    title: "Le tableau de bord",
    body: "L'accueil résume ta journée : notes à réviser, jobs en cours, activité en direct et graphe Cortex.",
    placement: "bottom",
  },
  {
    id: "drop",
    target: "dropzone",
    page: "drop",
    title: "Dépose tes fichiers ici",
    body: "Glisse un PDF, une note ou une image, colle du texte ou saisis des chemins. L'app lit le contenu, le résume et prépare une note pour ton coffre Obsidian.",
    placement: "bottom",
  },
  {
    id: "queue",
    target: "page-head",
    page: "queue",
    title: "La file d'attente",
    body: "Tout ce qui est en cours de traitement passe par ici. Tu peux mettre en pause, changer la priorité ou annuler un fichier.",
    placement: "bottom",
  },
  {
    id: "review",
    target: "page-head",
    page: "review",
    title: "Tu valides avant l'écriture",
    body: "Rien n'entre dans ton coffre sans ton accord : tu vois le plan, tu acceptes ou tu refuses. Ce que tu acceptes reste annulable dans l'historique.",
    placement: "bottom",
  },
  {
    id: "vaults",
    target: "page-head",
    page: "vaults",
    title: "Tes coffres",
    body: "Ici, tu retrouves tes coffres Obsidian : leur qualité, leurs liens, et le jardinage qui range le graphe pour toi.",
    placement: "bottom",
  },
  {
    id: "routing",
    target: "presets",
    page: "routing",
    title: "Les règles et les règles préfaites",
    body: "L'aiguillage décide où va chaque fichier. Pas envie de tout écrire ? Les règles préfaites s'ajoutent en un clic, sans rien écraser.",
    placement: "top",
  },
  {
    id: "watch",
    target: "page-head",
    page: "watch",
    title: "Les dossiers suivis",
    body: "Indique un dossier (Téléchargements, scans…) : tout ce qui y arrive part tout seul vers le bon coffre, sans que tu glisses quoi que ce soit.",
    placement: "bottom",
  },
  {
    id: "models",
    target: "page-head",
    page: "models",
    title: "Les modèles et le budget",
    body: "Choisis quel LLM travaille pour toi (API, local ou agent) et fixe une limite de tokens ou de coût. L'app s'arrête avant de la dépasser.",
    placement: "bottom",
  },
  {
    id: "machine",
    target: "machine-modes",
    page: "machine",
    title: "Ta machine, ménagée",
    body: "Si ton ordinateur chauffe ou que la batterie baisse, l'app ralentit toute seule. Ici, tu choisis ton profil : discret, équilibré ou plein régime.",
    placement: "top",
  },
  {
    id: "howto",
    target: "howto-track",
    page: "howto",
    title: "Le parcours d'un fichier",
    body: "Envie de comprendre ce qui se passe quand tu déposes un fichier ? Cet écran le montre étape par étape, de l'arrivée jusqu'à la note dans ton coffre.",
    placement: "bottom",
  },
  {
    id: "palette",
    target: "palette",
    title: "La recherche rapide",
    body: "Tape ⌘K (ou Ctrl+K) pour aller n'importe où ou lancer une action sans toucher la souris.",
    placement: "bottom",
  },
  {
    id: "settings",
    target: "tour-restart",
    page: "settings",
    title: "Les réglages",
    body: "Thème, fond animé, questionnaire de départ… Et si tu veux revoir cette visite, tu peux la relancer ici quand tu veux.",
    placement: "top",
  },
];

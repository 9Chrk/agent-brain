// Textes des états vides (lot C3) : ce que c'est, pourquoi c'est vide, et l'action suivante.
// Ajouter un état vide = une entrée ici, puis <Empty kind="..." go={go} /> (components/ui.tsx).
export interface EmptyText {
  /** Ce que c'est. */
  title: string;
  /** Pourquoi c'est vide, et ce qui va se passer. */
  why: string;
  /** Action suivante (bouton). `to` = id de page (nav.ts) ouverte par le bouton. */
  action?: { label: string; to: string };
}

export const EMPTY: Record<string, EmptyText> = {
  queue: {
    title: "Rien dans la file d'attente",
    why: "Ici, tu vois chaque fichier en cours de traitement. C'est vide parce qu'aucun fichier n'est arrivé (ou aucun ne correspond à ce filtre).",
    action: { label: "Déposer un fichier sur l'accueil", to: "home" },
  },
  review: {
    title: "Rien à revoir pour l'instant",
    why: "Quand l'app veut écrire une note et attend ton accord, le plan apparaît ici. Tout ce qui est déjà passé se trouve dans l'historique.",
    action: { label: "Voir l'historique", to: "history" },
  },
  history: {
    title: "Aucune écriture pour l'instant",
    why: "Chaque note écrite dans un coffre est listée ici, avec un bouton pour l'annuler. C'est vide parce qu'aucun fichier n'a encore été traité jusqu'au bout.",
    action: { label: "Déposer un fichier", to: "home" },
  },
  watch: {
    title: "Aucun dossier suivi",
    why: "Un dossier suivi envoie tout seul ses nouveaux fichiers vers un coffre. Tu n'en as pas encore : clique sur « + Ajouter » juste au-dessus. Le glisser-déposer de l'accueil marche sans.",
  },
  models: {
    title: "Aucun modèle configuré",
    why: "Sans modèle, l'app sait lire et ranger tes fichiers, mais pas les résumer. Un assistant détecte ce qui est déjà installé sur ta machine.",
  },
  destinations: {
    title: "Aucune règle de destination",
    why: "Sans règle, c'est l'IA qui choisit où ranger chaque fichier. Pour décider toi-même, ajoute une règle ou une règle préfaite.",
    action: { label: "Voir les règles préfaites", to: "routing" },
  },
  routes: {
    title: "Aucune route de modèle",
    why: "Sans route, chaque fichier part vers le modèle par défaut. Ajoute une route pour envoyer certains fichiers vers un autre modèle.",
    action: { label: "Voir les modèles", to: "models" },
  },
  presets: {
    title: "Aucune règle préfaite trouvée",
    why: "Les règles préfaites viennent du dossier de presets de l'app. Il est vide ou introuvable. Tu peux écrire tes propres règles à la main.",
  },
  audit: {
    title: "Aucune sortie réseau enregistrée",
    why: "Chaque appel vers Internet est noté ici. C'est vide parce que l'app n'a encore rien envoyé : c'est normal si tu n'utilises que des modèles locaux.",
    action: { label: "Voir les modèles", to: "models" },
  },
  hosts: {
    title: "Aucun hôte autorisé",
    why: "L'app ne peut contacter aucun site. Les hôtes s'ajoutent quand tu configures un modèle en ligne.",
    action: { label: "Configurer un modèle", to: "models" },
  },
  activity: {
    title: "Rien en cours",
    why: "Chaque étape d'un fichier s'affichera ici dès qu'il arrive.",
    action: { label: "Ajouter un dossier suivi", to: "watch" },
  },
};

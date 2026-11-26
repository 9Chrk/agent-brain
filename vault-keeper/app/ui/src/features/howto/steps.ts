// Contenu de l'écran « Comment ça marche » (lot C3) : le parcours d'un fichier, aligné sur les étapes du vrai pipeline
// (crates/vk-types : Stage). Ajouter une étape = une entrée ici ; aucun texte dans le composant.
export interface HowtoWhere {
  /** Id de page (nav.ts). */
  page: string;
  /** Libellé du bouton. */
  label: string;
}

export interface HowtoStep {
  id: string;
  /** Glyphe mono affiché sur la piste. */
  glyph: string;
  title: string;
  /** 1 à 2 phrases, français simple. */
  body: string;
  /** « Où le voir dans l'app ». */
  where: HowtoWhere[];
}

export const HOWTO_UI = {
  eyebrow: "Le parcours d'un fichier",
  intro: "Voici ce qui arrive à un fichier, de son arrivée jusqu'à la note dans ton coffre. Clique sur une étape, ou laisse la lecture défiler.",
  file: "Ton fichier",
  prev: "Étape précédente",
  next: "Étape suivante",
  play: "Lecture",
  pause: "Pause",
  stepOf: (i: number, n: number) => `Étape ${i} sur ${n}`,
  whereTitle: "Où le voir dans l'app",
  reduced: "Animation réduite : avance étape par étape avec les boutons.",
};

export const HOWTO_STEPS: HowtoStep[] = [
  {
    id: "arrive",
    glyph: "◎",
    title: "Un fichier arrive",
    body: "Tu le glisses sur l'accueil, ou il tombe dans un dossier suivi. L'app le repère tout de suite et le met dans la file.",
    where: [
      { page: "watch", label: "Dossiers suivis" },
      { page: "home", label: "Accueil" },
    ],
  },
  {
    id: "convert",
    glyph: "≡",
    title: "Détection et conversion",
    body: "L'app reconnaît le type du fichier (PDF, image, note…) puis le transforme en texte simple, lisible par l'IA. Le fichier d'origine est gardé tel quel.",
    where: [{ page: "queue", label: "File d'attente" }],
  },
  {
    id: "redact",
    glyph: "⊘",
    title: "Masquage des secrets",
    body: "Mots de passe, clés et numéros sensibles sont cachés avant tout envoi. Le texte brut avec tes secrets ne quitte jamais ta machine.",
    where: [{ page: "audit", label: "Sécurité" }],
  },
  {
    id: "sensitivity",
    glyph: "◐",
    title: "Sensibilité",
    body: "L'app évalue à quel point le contenu est privé. Plus c'est sensible, plus elle est prudente : elle peut te demander ton avis ou rester en local.",
    where: [{ page: "vaults", label: "Coffres" }],
  },
  {
    id: "route",
    glyph: "⇄",
    title: "Routage : où ça va ?",
    body: "Tes règles décident dans quel coffre et quel dossier ira la note. Sans règle qui colle, c'est l'IA qui propose un classement.",
    where: [{ page: "routing", label: "Aiguillage" }],
  },
  {
    id: "model",
    glyph: "∴",
    title: "Choix du modèle",
    body: "L'app choisit quelle IA va travailler, selon ton budget et l'état de ta machine. Si la limite est atteinte ou si l'ordinateur chauffe, elle attend ou ralentit.",
    where: [
      { page: "models", label: "Modèles" },
      { page: "machine", label: "Machine" },
    ],
  },
  {
    id: "propose",
    glyph: "✦",
    title: "L'IA propose",
    body: "L'IA résume le texte et propose une note, sous une forme stricte. Le code vérifie chaque champ et n'exécute jamais ce qu'elle écrit : elle suggère, rien de plus.",
    where: [{ page: "models", label: "Modèles" }],
  },
  {
    id: "plan",
    glyph: "▤",
    title: "Plan d'écriture",
    body: "Les notes à créer sont rassemblées dans un plan précis : quels fichiers, où, avec quel contenu. C'est ce plan, et lui seul, qui peut toucher ton coffre.",
    where: [{ page: "review", label: "À réviser" }],
  },
  {
    id: "review",
    glyph: "◇",
    title: "Ta revue, si besoin",
    body: "Si la note est délicate ou que l'app hésite, elle te montre le plan avant d'écrire. Tu acceptes, tu modifies ou tu refuses.",
    where: [{ page: "review", label: "À réviser" }],
  },
  {
    id: "write",
    glyph: "▣",
    title: "Écriture sûre, annulable",
    body: "La note est écrite d'un seul coup, sans jamais effacer ni écraser l'existant. Un doute ? Tu peux défaire l'écriture depuis l'historique.",
    where: [
      { page: "history", label: "Historique" },
      { page: "vaults", label: "Coffres" },
    ],
  },
];

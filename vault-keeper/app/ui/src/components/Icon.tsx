// Icônes de l'interface : SVG inline dessinés en code (aucune police d'icônes, aucun CDN).
// Grille 20 × 20, trait 1,5 px à bouts ronds, rendues à 16–18 px.
// Comme le rail de Synara (paire « idle / active »), chaque icône a un trait et, au besoin, une
// forme de remplissage (`fill`) : invisible au repos, teintée à ~16 % quand l'entrée est active.
// Le remplissage est piloté en CSS (`.ico-fill`), donc aucune re-création de nœud à l'activation.

export interface IconDef {
  /** Tracés au trait (un ou plusieurs sous-chemins). */
  d: string;
  /** Forme pleine du duoton (état actif / survol) — optionnelle. */
  fill?: string;
}

export const ICONS = {
  // ---- navigation
  /** Accueil : le graphe de notes (un nœud central relié à ses voisins). */
  home: {
    d: "M8.3 8.6 5.6 6.1M11.8 8.7l2.7-2.4M8.4 11.6l-2.5 2.6M11.7 11.4l2.4 2.3M12.2 10a2.2 2.2 0 1 1-4.4 0 2.2 2.2 0 0 1 4.4 0ZM6.1 5a1.55 1.55 0 1 1-3.1 0 1.55 1.55 0 0 1 3.1 0ZM17 5.2a1.55 1.55 0 1 1-3.1 0 1.55 1.55 0 0 1 3.1 0ZM6.3 15.3a1.55 1.55 0 1 1-3.1 0 1.55 1.55 0 0 1 3.1 0ZM16.9 14.9a1.55 1.55 0 1 1-3.1 0 1.55 1.55 0 0 1 3.1 0Z",
    fill: "M12.2 10a2.2 2.2 0 1 1-4.4 0 2.2 2.2 0 0 1 4.4 0Z",
  },
  search: {
    d: "M14.25 8.75a5.5 5.5 0 1 1-11 0 5.5 5.5 0 0 1 11 0ZM12.7 12.7l4.05 4.05",
    fill: "M14.25 8.75a5.5 5.5 0 1 1-11 0 5.5 5.5 0 0 1 11 0Z",
  },
  drop: {
    d: "M3.25 12.25v2.5a2 2 0 0 0 2 2h9.5a2 2 0 0 0 2-2v-2.5M10 3.25v9M6.5 9 10 12.5 13.5 9",
    fill: "M3.25 12.25h3l1.25 1.75h5l1.25-1.75h3v2.5a2 2 0 0 1-2 2h-9.5a2 2 0 0 1-2-2Z",
  },
  /** Dossiers suivis : un dossier et son point de veille. */
  watch: {
    d: "M2.75 6.25c0-.97.78-1.75 1.75-1.75h3.05c.5 0 .97.21 1.3.58l.9 1.17h5.75c.97 0 1.75.78 1.75 1.75v6.5c0 .97-.78 1.75-1.75 1.75h-11c-.97 0-1.75-.78-1.75-1.75ZM11.75 11a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0Z",
    fill: "M2.75 6.25c0-.97.78-1.75 1.75-1.75h3.05c.5 0 .97.21 1.3.58l.9 1.17h5.75c.97 0 1.75.78 1.75 1.75v6.5c0 .97-.78 1.75-1.75 1.75h-11c-.97 0-1.75-.78-1.75-1.75Z",
  },
  /** File d'attente : des couches empilées. */
  queue: {
    d: "M10 3.25 16.75 7 10 10.75 3.25 7ZM3.25 10.25 10 14l6.75-3.75M3.25 13.5 10 17.25l6.75-3.75",
    fill: "M10 3.25 16.75 7 10 10.75 3.25 7Z",
  },
  /** À réviser : une page cochée. */
  review: {
    d: "M6 3h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM7.25 10.25l1.9 1.9 3.6-4",
    fill: "M6 3h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
  },
  /** Historique : horloge à rebours. */
  history: {
    d: "M3.75 10a6.25 6.25 0 1 0 1.83-4.42M3.5 3.5v2.75h2.75M10 6.75V10l2.25 1.5",
    fill: "M16.25 10a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0Z",
  },
  /** Modèles : l'étincelle des LLM. */
  models: {
    d: "M9 2.75 10.55 7 14.75 8.5 10.55 10 9 14.25 7.45 10 3.25 8.5 7.45 7ZM15 12.5v4M13 14.5h4",
    fill: "M9 2.75 10.55 7 14.75 8.5 10.55 10 9 14.25 7.45 10 3.25 8.5 7.45 7Z",
  },
  /** Aiguillage : un flux qui se sépare. */
  routing: {
    d: "M3.25 10h3.5M6.75 10c2.25 0 2.75-4.5 5.75-4.5h4M6.75 10c2.25 0 2.75 4.5 5.75 4.5h4M14.5 3.5l2 2-2 2M14.5 12.5l2 2-2 2",
  },
  /** Coffres : la porte d'un coffre-fort. */
  vaults: {
    d: "M5.25 3.5h9.5a2 2 0 0 1 2 2v8.75a2 2 0 0 1-2 2h-9.5a2 2 0 0 1-2-2V5.5a2 2 0 0 1 2-2ZM12.75 9.9a2.75 2.75 0 1 1-5.5 0 2.75 2.75 0 0 1 5.5 0ZM10 9.9l1.25-1.25M5.75 16.25v1M14.25 16.25v1",
    fill: "M5.25 3.5h9.5a2 2 0 0 1 2 2v8.75a2 2 0 0 1-2 2h-9.5a2 2 0 0 1-2-2V5.5a2 2 0 0 1 2-2Z",
  },
  /** Machine : une jauge. */
  machine: {
    d: "M3.6 14.75a7 7 0 1 1 12.8 0M10 12.25l3-3.5M11.1 12.25a1.1 1.1 0 1 1-2.2 0 1.1 1.1 0 0 1 2.2 0ZM5.25 9.75l.9.4M10 5.75v1M14.75 9.75l-.9.4",
    fill: "M3.6 14.75a7 7 0 1 1 12.8 0Z",
  },
  /** Sécurité : un bouclier. */
  audit: {
    d: "M10 2.75 15.75 5v4.6c0 3.6-2.4 6.3-5.75 7.65C6.65 15.9 4.25 13.2 4.25 9.6V5ZM7.6 9.9l1.65 1.65 3.15-3.3",
    fill: "M10 2.75 15.75 5v4.6c0 3.6-2.4 6.3-5.75 7.65C6.65 15.9 4.25 13.2 4.25 9.6V5Z",
  },
  /** Réglages : deux curseurs. */
  settings: {
    d: "M3.5 6.25h7.25M15.25 6.25h1.25M3.5 13.75h1.75M9.25 13.75h7.25M14.75 6.25a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0ZM8.75 13.75a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0Z",
    fill: "M14.75 6.25a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0ZM8.75 13.75a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0Z",
  },
  /** Configuration guidée : baguette et étincelles. */
  onboarding: {
    d: "M3.75 16.25 12 8M11 7l2 2M15 2.75v3M13.5 4.25h3M16.25 10v2M15.25 11h2M7.5 3v2M6.5 4h2",
  },
  /** Comment ça marche : parcours d'un fichier étape par étape. */
  howto: {
    d: "M5.5 5.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0ZM5.5 5.5h7a2.25 2.25 0 0 1 0 4.5h-5a2.25 2.25 0 0 0 0 4.5h8.75M14 12.25l2.25 2.25L14 16.75",
    fill: "M5.5 5.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0Z",
  },

  // ---- actions et coque
  pause: { d: "M7.25 4.75v10.5M12.75 4.75v10.5" },
  play: { d: "M6.75 4.6v10.8c0 .4.44.64.77.42l8.1-5.4a.5.5 0 0 0 0-.84l-8.1-5.4a.5.5 0 0 0-.77.42Z", fill: "M6.75 4.6v10.8c0 .4.44.64.77.42l8.1-5.4a.5.5 0 0 0 0-.84l-8.1-5.4a.5.5 0 0 0-.77.42Z" },
  refresh: { d: "M16.25 10a6.25 6.25 0 1 1-1.83-4.42M16.5 3.5v2.75h-2.75" },
  send: { d: "M10 15.5V4.75M5.75 9 10 4.75 14.25 9" },
  open: { d: "M11.5 3.75h4.75V8.5M16.25 3.75 9.5 10.5M14.5 11.75v3a1.5 1.5 0 0 1-1.5 1.5H5.25a1.5 1.5 0 0 1-1.5-1.5V7a1.5 1.5 0 0 1 1.5-1.5h3" },
  link: { d: "M8.5 11.5a3 3 0 0 0 4.24 0l2.5-2.5a3 3 0 0 0-4.24-4.24l-1 1M11.5 8.5a3 3 0 0 0-4.24 0l-2.5 2.5a3 3 0 0 0 4.24 4.24l1-1" },
  sidebar: { d: "M4.5 3.75h11a2 2 0 0 1 2 2v8.5a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2v-8.5a2 2 0 0 1 2-2ZM7.75 3.75v12.5M5.25 7.5h0M5.25 10h0" },
  chevron: { d: "M6.5 8 10 11.5 13.5 8" },
  command: { d: "M7.5 7.5V5.75A1.75 1.75 0 1 0 5.75 7.5h8.5a1.75 1.75 0 1 0-1.75-1.75v8.5a1.75 1.75 0 1 0 1.75-1.75h-8.5a1.75 1.75 0 1 0 1.75 1.75Z" },
  check: { d: "M4.75 10.5 8.25 14l7-8" },
  plus: { d: "M10 4.75v10.5M4.75 10h10.5" },
  pencil: { d: "M12.6 4.4a1.6 1.6 0 0 1 2.3 0l.7.7a1.6 1.6 0 0 1 0 2.3l-8.1 8.1-3.25.75.75-3.25ZM11.5 5.5l3 3" },
  /** Jardinage : une feuille et sa nervure. */
  leaf: { d: "M15.75 4.25C9 4.25 4.75 7.5 4.75 12.6c0 1.5.6 2.6.6 2.6s1.1.55 2.5.55c5.2 0 7.9-4.6 7.9-11.5ZM4.25 15.75 11 9" },
  /** Rapport qualité : une fiche cochée. */
  report: { d: "M6.25 3.75h7.5a1.5 1.5 0 0 1 1.5 1.5v9.5a1.5 1.5 0 0 1-1.5 1.5h-7.5a1.5 1.5 0 0 1-1.5-1.5v-9.5a1.5 1.5 0 0 1 1.5-1.5ZM7.75 7.5h4.5M7.75 10.25h4.5M7.75 13h2" },
  ok: { d: "M16.75 10a6.75 6.75 0 1 1-13.5 0 6.75 6.75 0 0 1 13.5 0ZM7.25 10.25l1.9 1.9 3.6-4" },
  error: { d: "M16.75 10a6.75 6.75 0 1 1-13.5 0 6.75 6.75 0 0 1 13.5 0ZM7.75 7.75l4.5 4.5M12.25 7.75l-4.5 4.5" },
  warn: { d: "M8.7 3.75a1.5 1.5 0 0 1 2.6 0l5.6 9.75a1.5 1.5 0 0 1-1.3 2.25H4.4a1.5 1.5 0 0 1-1.3-2.25ZM10 7.75v3.25M10 13.5v.01" },
  /** Notifications : une cloche. */
  bell: {
    d: "M5.5 8a4.5 4.5 0 0 1 9 0c0 4.5 1.75 5.5 1.75 5.5H3.75S5.5 12.5 5.5 8ZM8.25 16a1.9 1.9 0 0 0 3.5 0",
    fill: "M5.5 8a4.5 4.5 0 0 1 9 0c0 4.5 1.75 5.5 1.75 5.5H3.75S5.5 12.5 5.5 8Z",
  },
  info: { d: "M16.75 10a6.75 6.75 0 1 1-13.5 0 6.75 6.75 0 0 1 13.5 0ZM10 9.25v4M10 6.75v.01" },
} satisfies Record<string, IconDef>;

export type IconName = keyof typeof ICONS;

export function Icon({ name, size = 16, className }: { name: IconName; size?: number; className?: string }) {
  const def: IconDef = ICONS[name];
  return (
    <svg
      className={`ico${className ? ` ${className}` : ""}`}
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {def.fill && <path className="ico-fill" d={def.fill} fill="currentColor" stroke="none" />}
      <path d={def.d} />
    </svg>
  );
}

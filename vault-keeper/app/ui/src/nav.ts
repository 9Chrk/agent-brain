// Architecture de navigation (lot B1) : une fonction = un seul endroit.
// Ajouter un écran : une entrée ici + le composant dans features/ (docs/extending/add-screen.md).
import type { ComponentType } from "react";
import type { IconName } from "./components/Icon";
import { Dashboard } from "./features/dashboard/Dashboard";
import { Search } from "./features/search/Search";
import { Drop } from "./features/drop/Drop";
import { Watchers } from "./features/watch/Watchers";
import { Queue } from "./features/queue/Queue";
import { Review } from "./features/review/Review";
import { History } from "./features/history/History";
import { Llm } from "./features/llm/Llm";
import { Routing } from "./features/routing/Routing";
import { Vaults } from "./features/vaults/Vaults";
import { Machine } from "./features/machine/Machine";
import { Audit } from "./features/audit/Audit";
import { Settings } from "./features/settings/Settings";
import { Onboarding } from "./features/onboarding/Onboarding";

export interface ScreenProps {
  go: (s: ScreenId) => void;
  ascii: boolean;
  setAscii: (v: boolean) => void;
}

export interface Page {
  id: string;
  label: string;
  /** Icône SVG inline (components/Icon.tsx : aucune police d'icônes à charger). */
  icon: IconName;
  /** Une phrase : à quoi sert l'écran (affichée sous le titre). */
  blurb: string;
  C: ComponentType<ScreenProps>;
  /** ⌘ + touche */
  key?: string;
  /** Absent du menu (atteint depuis un autre écran ou la palette). */
  hidden?: boolean;
}

export interface Section {
  id: string;
  label: string;
  pages: Page[];
}

export const SECTIONS: Section[] = [
  {
    id: "start",
    label: "",
    pages: [
      { id: "home", label: "Accueil", icon: "home", key: "0", blurb: "Ton cerveau de notes et l'activité en direct.", C: Dashboard },
      { id: "search", label: "Recherche", icon: "search", key: "f", blurb: "Cherche dans tous tes coffres : titres, tags et contenu.", C: Search },
    ],
  },
  {
    id: "ingest",
    label: "Ingérer",
    pages: [
      { id: "drop", label: "Déposer", icon: "drop", blurb: "Fichiers, chemins ou texte collé : choisis le coffre et suis chaque dépôt.", C: Drop },
      { id: "watch", label: "Dossiers suivis", icon: "watch", key: "1", blurb: "Les dossiers surveillés et ce qu'ils envoient vers tes coffres.", C: Watchers },
      { id: "queue", label: "File d'attente", icon: "queue", key: "2", blurb: "Tout ce qui est en cours : priorité, pause, annulation, purge.", C: Queue },
    ],
  },
  {
    id: "results",
    label: "Résultats",
    pages: [
      { id: "review", label: "À réviser", icon: "review", key: "3", blurb: "Les écritures qui attendent ton accord avant d'arriver dans le coffre.", C: Review },
      { id: "history", label: "Historique", icon: "history", key: "4", blurb: "Ce qui a été écrit, fichier par fichier — et comment l'annuler.", C: History },
    ],
  },
  {
    id: "intel",
    label: "Intelligence",
    pages: [
      { id: "models", label: "Modèles", icon: "models", key: "5", blurb: "Tes LLM : interrupteurs, consommation, ajout guidé.", C: Llm },
      { id: "routing", label: "Aiguillage", icon: "routing", key: "6", blurb: "Où va chaque fichier, et quel modèle le traite.", C: Routing },
    ],
  },
  {
    id: "vaults",
    label: "Stockage",
    pages: [{ id: "vaults", label: "Coffres", icon: "vaults", key: "7", blurb: "Une carte par destination Obsidian : sa config et ce qui y arrive.", C: Vaults }],
  },
  {
    id: "system",
    label: "Système",
    pages: [
      { id: "machine", label: "Machine", icon: "machine", key: "8", blurb: "Température, charge, batterie : comment l'app se bride.", C: Machine },
      { id: "audit", label: "Sécurité", icon: "audit", blurb: "Réseau autorisé, garanties et journal d'audit.", C: Audit },
      { id: "settings", label: "Réglages", icon: "settings", key: "9", blurb: "Apparence, configuration guidée, profil avancé.", C: Settings },
      { id: "onboarding", label: "Configuration guidée", icon: "onboarding", blurb: "Quelques questions pour préparer ton profil.", C: Onboarding, hidden: true },
    ],
  },
];

export const PAGES: Page[] = SECTIONS.flatMap((s) => s.pages);
export type ScreenId = string;

export function findPage(id: string): { page: Page; section: Section } {
  for (const section of SECTIONS) {
    const page = section.pages.find((p) => p.id === id);
    if (page) return { page, section };
  }
  return { page: SECTIONS[0].pages[0], section: SECTIONS[0] };
}

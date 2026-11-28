// Architecture de navigation (lot B1) : une fonction = un seul endroit.
// Ajouter un écran : une entrée ici + le composant dans features/ (docs/extending/add-screen.md).
import { lazy, type ComponentType } from "react";
import type { IconName } from "./components/Icon";
import { Dashboard } from "./features/dashboard/Dashboard";
import { Drop } from "./features/drop/Drop";

const Search = lazy(() => import("./features/search/Search").then((m) => ({ default: m.Search })));
const Watchers = lazy(() => import("./features/watch/Watchers").then((m) => ({ default: m.Watchers })));
const Queue = lazy(() => import("./features/queue/Queue").then((m) => ({ default: m.Queue })));
const Review = lazy(() => import("./features/review/Review").then((m) => ({ default: m.Review })));
const History = lazy(() => import("./features/history/History").then((m) => ({ default: m.History })));
const Llm = lazy(() => import("./features/llm/Llm").then((m) => ({ default: m.Llm })));
const Routing = lazy(() => import("./features/routing/Routing").then((m) => ({ default: m.Routing })));
const Vaults = lazy(() => import("./features/vaults/Vaults").then((m) => ({ default: m.Vaults })));
const Machine = lazy(() => import("./features/machine/Machine").then((m) => ({ default: m.Machine })));
const Audit = lazy(() => import("./features/audit/Audit").then((m) => ({ default: m.Audit })));
const Settings = lazy(() => import("./features/settings/Settings").then((m) => ({ default: m.Settings })));
const Howto = lazy(() => import("./features/howto/Howto").then((m) => ({ default: m.Howto })));
const Onboarding = lazy(() => import("./features/onboarding/Onboarding").then((m) => ({ default: m.Onboarding })));

export interface ScreenProps {
  go: (s: ScreenId, opts?: { jobId?: string }) => void;
  ascii: boolean;
  setAscii: (v: boolean) => void;
  liquidGlass?: boolean;
  setLiquidGlass?: (v: boolean) => void;
  focusJobId?: string | null;
  clearFocusJob?: () => void;
}

export interface Page {
  id: string;
  label: string;
  icon: IconName;
  /** Une phrase : à quoi sert l'écran (affichée sous le titre). */
  blurb: string;
  C: ComponentType<ScreenProps>;
  /** ⌘ + touche */
  key?: string;
  /** Absent du menu (atteint depuis un autre écran ou la palette). */
  hidden?: boolean;
  /** Onglet d'une page parente : absent du menu, affiché en onglet sous le titre du parent. */
  parent?: string;
  /** Libellé court quand la page est affichée en onglet. */
  tab?: string;
}

export interface Section {
  id: string;
  label: string;
  pages: Page[];
  /** Section épinglée en bas de la barre latérale (Synara : réglages en pied). */
  foot?: boolean;
}

// Organisation par usage (lot B3) :
//  - en tête, ce qu'on fait tous les jours : voir, chercher, déposer ;
//  - « Activité » suit le cycle de vie d'un dépôt : à réviser → en cours → historique ;
//  - « Configuration » suit le pipeline dans l'ordre : sources → aiguillage → modèles → coffres ;
//  - en pied, les réglages (Machine et Sécurité en onglets, pas de rubrique isolée).
export const SECTIONS: Section[] = [
  {
    id: "start",
    label: "",
    pages: [
      { id: "home", label: "Accueil", icon: "home", key: "0", blurb: "Ton cerveau de notes et l'activité en direct.", C: Dashboard },
      { id: "search", label: "Rechercher", icon: "search", key: "f", blurb: "Cherche dans tous tes coffres : titres, tags et contenu.", C: Search },
      { id: "drop", label: "Déposer", icon: "drop", key: "1", blurb: "Fichiers, chemins ou texte collé : choisis le coffre et suis chaque dépôt.", C: Drop },
    ],
  },
  {
    id: "activity",
    label: "Activité",
    pages: [
      { id: "review", label: "À réviser", icon: "review", key: "2", blurb: "Les écritures qui attendent ton accord avant d'arriver dans le coffre.", C: Review },
      { id: "queue", label: "En cours", icon: "queue", key: "3", blurb: "Ce qui est en traitement : priorité, pause, annulation, relance.", C: Queue },
      { id: "history", label: "Historique", icon: "history", key: "4", blurb: "Ce qui a été écrit, fichier par fichier — et comment l'annuler.", C: History },
    ],
  },
  {
    id: "config",
    label: "Configuration",
    pages: [
      { id: "watch", label: "Sources", icon: "watch", key: "5", blurb: "Les dossiers surveillés et ce qu'ils envoient vers tes coffres.", C: Watchers },
      { id: "routing", label: "Aiguillage", icon: "routing", key: "6", blurb: "Où va chaque fichier, et quel modèle le traite.", C: Routing },
      { id: "models", label: "Modèles", icon: "models", key: "7", blurb: "Tes LLM : interrupteurs, consommation, ajout guidé.", C: Llm },
      { id: "vaults", label: "Coffres", icon: "vaults", key: "8", blurb: "Tes coffres Obsidian : ce qui y arrive, ce qui peut en sortir, comment ils se rangent.", C: Vaults },
    ],
  },
  {
    id: "system",
    label: "",
    foot: true,
    pages: [
      { id: "settings", label: "Réglages", tab: "Général", icon: "settings", key: "9", blurb: "Apparence, configuration guidée, profil avancé.", C: Settings },
      { id: "machine", label: "Machine", icon: "machine", parent: "settings", blurb: "Température, charge, batterie : comment l'app se bride.", C: Machine },
      { id: "audit", label: "Sécurité", icon: "audit", parent: "settings", blurb: "Réseau autorisé, garanties et journal d'audit.", C: Audit },
      { id: "howto", label: "Comment ça marche", icon: "howto", parent: "settings", blurb: "Le parcours d'un fichier, de son arrivée jusqu'à la note dans ton coffre.", C: Howto },
      { id: "onboarding", label: "Configuration guidée", icon: "onboarding", blurb: "Quelques questions pour préparer ton profil.", C: Onboarding, hidden: true },
    ],
  },
];

export const PAGES: Page[] = SECTIONS.flatMap((s) => s.pages);
export type ScreenId = string;

/** Page affichée dans le menu (un onglet renvoie vers son parent). */
export const inMenu = (p: Page) => !p.hidden && !p.parent;

/** Onglets d'une page : elle-même + ses enfants (vide si la page n'a pas d'onglets). */
export function tabsOf(id: string): Page[] {
  const root = PAGES.find((p) => p.id === id);
  const parentId = root?.parent ?? id;
  const kids = PAGES.filter((p) => p.parent === parentId);
  if (!kids.length) return [];
  const parent = PAGES.find((p) => p.id === parentId);
  return parent ? [parent, ...kids] : kids;
}

export function findPage(id: string): { page: Page; section: Section } {
  for (const section of SECTIONS) {
    const page = section.pages.find((p) => p.id === id);
    if (page) return { page, section };
  }
  return { page: SECTIONS[0].pages[0], section: SECTIONS[0] };
}

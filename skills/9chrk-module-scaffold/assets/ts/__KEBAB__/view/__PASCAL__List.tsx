/**
 * Vue de `__KEBAB__` : affichage seul. Les données arrivent par les props ; aucune règle métier ici.
 * Styles : uniquement des classes reliées aux tokens de la DA (pas de valeur Tailwind arbitraire).
 */
import type { __PASCAL__ } from '../model/__KEBAB__';

/** Propriétés de la liste : les éléments à afficher et le message de l'état vide. */
export interface __PASCAL__ListProps {
  items: readonly __PASCAL__[];
  emptyLabel?: string;
}

/** Affiche la liste des éléments, avec un état vide explicite. */
export function __PASCAL__List({ items, emptyLabel = 'Aucun élément pour le moment.' }: __PASCAL__ListProps) {
  if (items.length === 0) return <p className="text-muted">{emptyLabel}</p>;
  return (
    <ul aria-label="__PASCAL__">
      {items.map((item) => (
        <li key={item.id}>{item.name}</li>
      ))}
    </ul>
  );
}

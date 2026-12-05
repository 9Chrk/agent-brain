/**
 * Modèle de `__KEBAB__` : entité, invariants et port de dépôt. Aucune I/O, aucun import de React.
 */

/** Entité métier du module, toujours valide une fois construite. */
export interface __PASCAL__ {
  readonly id: number;
  readonly name: string;
}

/** Erreur métier du module, avec un code stable exploitable par les vues. */
export class __PASCAL__Error extends Error {
  readonly code: 'empty-name' | 'not-found';

  /** Crée l'erreur avec son code (`empty-name`, `not-found`). */
  constructor(code: 'empty-name' | 'not-found', message: string) {
    super(message);
    this.code = code;
    this.name = '__PASCAL__Error';
  }
}

/** Construit l'entité en vérifiant ses invariants (nom non vide, espaces superflus retirés). */
export function create__PASCAL__(id: number, name: string): __PASCAL__ {
  const trimmed = name.trim();
  if (trimmed === '') throw new __PASCAL__Error('empty-name', 'name must not be empty');
  return { id, name: trimmed };
}

/** Port de persistance : implémenté dans `src/infra`, jamais dans le modèle. */
export interface __PASCAL__Repository {
  /** Enregistre (ou remplace) un élément. */
  save(item: __PASCAL__): Promise<void>;
  /** Renvoie l'élément d'identifiant `id`, ou `undefined`. */
  find(id: number): Promise<__PASCAL__ | undefined>;
  /** Renvoie tous les éléments, dans un ordre stable. */
  all(): Promise<__PASCAL__[]>;
}

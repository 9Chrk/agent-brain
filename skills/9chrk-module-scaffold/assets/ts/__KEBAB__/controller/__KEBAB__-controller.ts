/**
 * Cas d'usage de `__KEBAB__` : orchestrent le modèle, sans logique d'affichage.
 */
import { create__PASCAL__, __PASCAL__Error, type __PASCAL__, type __PASCAL__Repository } from '../model/__KEBAB__';

/** Service applicatif du module, paramétré par son dépôt (injection de dépendance). */
export class __PASCAL__Service {
  private readonly repository: __PASCAL__Repository;

  /** Crée le service au-dessus d'un dépôt. */
  constructor(repository: __PASCAL__Repository) {
    this.repository = repository;
  }

  /** Crée un élément valide, l'enregistre et renvoie l'élément créé. */
  async create(name: string): Promise<__PASCAL__> {
    const existing = await this.repository.all();
    const nextId = existing.reduce((max, item) => Math.max(max, item.id), 0) + 1;
    const item = create__PASCAL__(nextId, name);
    await this.repository.save(item);
    return item;
  }

  /** Renvoie l'élément demandé ou lève une erreur métier explicite. */
  async get(id: number): Promise<__PASCAL__> {
    const item = await this.repository.find(id);
    if (!item) throw new __PASCAL__Error('not-found', `__KEBAB__ ${id} not found`);
    return item;
  }

  /** Liste les éléments ; après toute action, l'écran relit cette liste (jamais un état local périmé). */
  list(): Promise<__PASCAL__[]> {
    return this.repository.all();
  }
}

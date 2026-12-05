/**
 * Tests de `__KEBAB__` : règles du modèle et cas d'usage via un dépôt en mémoire.
 */
import { describe, expect, it } from 'vitest';
import { create__PASCAL__, __PASCAL__Service, type __PASCAL__, type __PASCAL__Repository } from './index';

/** Dépôt en mémoire pour les tests. */
function inMemory(): __PASCAL__Repository {
  const items = new Map<number, __PASCAL__>();
  return {
    save: async (item) => { items.set(item.id, item); },
    find: async (id) => items.get(id),
    all: async () => [...items.values()].sort((a, b) => a.id - b.id),
  };
}

describe('__KEBAB__ model', () => {
  it('rejects an empty name', () => {
    expect(() => create__PASCAL__(1, '   ')).toThrow('name must not be empty');
  });
  it('trims the name', () => {
    expect(create__PASCAL__(1, '  a ').name).toBe('a');
  });
});

describe('__KEBAB__ service', () => {
  it('lists the new state right after a creation', async () => {
    const service = new __PASCAL__Service(inMemory());
    const created = await service.create('first');
    expect(await service.list()).toEqual([created]);
  });
  it('fails explicitly on an unknown id', async () => {
    await expect(new __PASCAL__Service(inMemory()).get(42)).rejects.toThrow('not found');
  });
});

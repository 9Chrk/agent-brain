# Qualité du code

## 1. Langue

- **Code toujours en anglais** : variables, fonctions, types, fichiers, dossiers, branches.
- **En français** : commentaires, docstrings, documentation, messages de commit et de PR.

✅ `fn cancel_booking(id: BookingId)` avec `/// Annule la réservation et libère le créneau.`
❌ `fn annuler_reservation(...)` · ❌ `// Cancels the booking` dans un projet à moi.

## 2. Docstrings et commentaires (non négociable)

- Une **docstring pour chaque fonction**, publique ou privée, y compris les petites : ce qu'elle fait, ses paramètres non évidents, ce qu'elle renvoie, ses erreurs.
- Un **commentaire dès qu'un passage est un peu complexe** : il explique le **pourquoi** (contrainte, piège, choix), pas le quoi.
- Pas de code commenté laissé en place : Git s'en souvient.

```python
def split_shift(shift: Shift, at: time) -> tuple[Shift, Shift]:
    """Coupe un service en deux à l'heure donnée.

    Lève ValueError si `at` est hors du service.
    """
    # Les pauses sont rattachées à la première moitié : c'est la règle de paie.
    ...
```

❌ `def split_shift(shift, at):` sans docstring · ❌ `i += 1  # incrémente i`

## 3. Tailles (quel que soit le langage)

- Fichier **≤ 300 lignes**, fonction **≤ 50 lignes**. Au-delà, je découpe (le hook `size-guard` avertit).
- Repères : ≤ 4 paramètres (sinon un objet / struct), imbrication ≤ 3 niveaux (sinon retour anticipé ou extraction).
- Sections courtes, jamais de fichier immense, y compris pour la doc et les tests.

## 4. Typage strict

- TS `strict: true`, Python annoté et vérifié (`mypy --strict` ou `pyright` strict), Rust `#![deny(warnings)]` + `clippy`.
- `any`, `# type: ignore`, `unwrap()` / `expect()` interdits hors tests, sauf commentaire qui justifie l'invariant.

## 5. Erreurs

- Jamais de `catch` / `except` silencieux. On traite, on enrichit le contexte ou on propage.
- Erreurs **typées** côté métier (`BookingError::SlotTaken`), messages actionnables côté utilisateur.
- Entrées validées à la frontière (API, CLI, fichiers), jamais au milieu du moteur.

❌ `try { … } catch {}` · ❌ `except Exception: pass`

## 6. Pas de magie

- Pas de nombres ni de chaînes magiques : constantes nommées, configuration centralisée et validée au démarrage.
- Pas de comportement caché (monkey-patching, métaprogrammation gratuite, effets de bord à l'import).
- Noms explicites, sans abréviations ; booléens en `is_`, `has_`, `can_`.

✅ `const MAX_SHIFT_HOURS = 10;` · ❌ `if (h > 10)`

## 7. Logs et sécurité du code

- Logs structurés, niveaux cohérents, **jamais** de secret, token, cookie, header `Authorization` ni donnée personnelle.
- Secrets par variable d'environnement ou coffre, jamais en dur.

## 8. Performance

Budgets définis par projet quand c'est pertinent (taille du bundle, temps de démarrage, FPS, mémoire), écrits dans la spec et vérifiés en phase 6.

# Ajouter un écran

1. `app/ui/src/features/<nom>/<Nom>.tsx` : le composant (un dossier = un écran).
2. `app/ui/src/nav.ts` : une entrée `Page` dans la bonne **section** de `SECTIONS` (libellé, glyphe mono, phrase `blurb`, raccourci ⌘ facultatif, `hidden` si l'écran n'apparaît pas au menu). Le titre, le fil d'Ariane et la palette ⌘K en découlent. **Une fonction = un seul écran** : si elle existe déjà ailleurs, y renvoyer (`go("…")`) au lieu de la dupliquer.
   Styles : réutiliser les classes de `app/ui/src/design/app.css` (`panel`, `stat`, `dots`, `ticks`, `switch`, `segmented`, `empty-state`, `stagger`…) ; styles propres dans `features/<nom>/<nom>.css`. Animations : `transform` / `opacity` seulement.
3. Données : une commande dans `app/src-tauri/src/lib.rs` (`#[tauri::command]`, **mince** : un appel à `Engine`) + `generate_handler!`.
4. `app/ui/src/ipc/api.ts` : méthode du `Backend` + `tauriBackend` ; `app/ui/src/ipc/mock.ts` : version simulée.
5. Type partagé nouveau ? Le définir dans `vk-types` avec `cfg_attr(feature = "ts", …)` puis `just gen-bindings`.
6. Logique pure → fichier `.ts` + test vitest.

**Vérifier** : `npm --prefix app/ui test && npm --prefix app/ui run typecheck && just lint && just ui`

**Checklist sécurité**
- [ ] Aucun `dangerouslySetInnerHTML` / `innerHTML` / `eval` ; contenu de document affiché en texte.
- [ ] Aucune URL distante (CSP).
- [ ] Aucune commande qui renverrait un secret.

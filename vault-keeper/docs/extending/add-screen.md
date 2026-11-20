# Ajouter un écran

1. `app/ui/src/features/<nom>/<Nom>.tsx` : le composant (un dossier = un écran).
2. `app/ui/src/App.tsx` : une entrée dans `SCREENS` (libellé, raccourci).
3. Données : une commande dans `app/src-tauri/src/lib.rs` (`#[tauri::command]`, **mince** : un appel à `Engine`) + `generate_handler!`.
4. `app/ui/src/ipc/api.ts` : méthode du `Backend` + `tauriBackend` ; `app/ui/src/ipc/mock.ts` : version simulée.
5. Type partagé nouveau ? Le définir dans `vk-types` avec `cfg_attr(feature = "ts", …)` puis `just gen-bindings`.
6. Logique pure → fichier `.ts` + test vitest.

**Vérifier** : `npm --prefix app/ui test && npm --prefix app/ui run typecheck && just lint && just ui`

**Checklist sécurité**
- [ ] Aucun `dangerouslySetInnerHTML` / `innerHTML` / `eval` ; contenu de document affiché en texte.
- [ ] Aucune URL distante (CSP).
- [ ] Aucune commande qui renverrait un secret.

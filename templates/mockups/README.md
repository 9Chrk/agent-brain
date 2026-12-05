<!--
  Mode d’emploi des maquettes → à copier dans docs/design/maquettes/README.md.
  Placeholders :
    {{NOM_PROJET}}     Nom du projet
    {{OUTIL}}          Outil de maquette retenu (Figma, Penpot, HTML statique…)
    {{LIEN_FICHIER}}   Lien vers le fichier source de l’outil, s’il y en a un
-->

# Maquettes — {{NOM_PROJET}}

Aucune ligne de front n’est écrite avant que les maquettes de **tous** les écrans du périmètre soient validées. Les maquettes traduisent la DA (`docs/design/DA.md`, `status: validée`) en écrans concrets : placement des éléments, parcours, états.

Outil : **{{OUTIL}}** · source : {{LIEN_FICHIER}}

## Ordre de production

1. **Inventaire des écrans** : lister chaque page et chaque état majeur dans le tableau de suivi ci-dessous, à partir de `docs/spec.md`.
2. **Parcours** : schéma des enchaînements entre écrans (`parcours.png` ou bloc `text` ci-dessous) ; chaque bouton mène quelque part, chaque action a un « après ».
3. **Fil de fer** (basse fidélité) : hiérarchie et placement seulement, en niveaux de gris. Validation rapide avant d’investir dans le détail.
4. **Haute fidélité** : tokens de la DA uniquement (couleurs, typo, espacements, rayons). Aucune valeur inventée hors `tokens.json`.
5. **États** : pour chaque écran, les variantes chargement, vide, erreur et succès quand elles existent.
6. **Breakpoints** : mobile (≤ 640 px), tablette (≈ 1024 px), bureau (≥ 1280 px) ; une seule largeur pour une app desktop à fenêtre fixe.
7. **Thèmes** : chaque thème retenu dans la DA (un seul pour un logiciel pro pour entreprises).

## Nommage des fichiers

```text
docs/design/maquettes/
├── README.md                          # Ce fichier : méthode + suivi
├── parcours.png                       # Enchaînement des écrans
└── <ecran>/                           # Un dossier par écran, nom en kebab-case anglais
    ├── <ecran>--desktop--light.png    # <ecran>--<breakpoint>--<theme>[--<etat>].png
    ├── <ecran>--mobile--light.png
    └── <ecran>--desktop--light--empty.png
```

Les exports sont en PNG (ou HTML statique servi en local) pour être lisibles par les agents et versionnés avec le code.

## Grille de validation d’un écran

Un écran passe en « validée » quand toutes les cases sont cochées **par moi** :

- [ ] on comprend à quoi sert la page sans explication (ligne du § 12 de la DA) ;
- [ ] l’action principale est évidente, unique et bien placée ;
- [ ] chaque bouton a une destination et un état « après » défini ;
- [ ] seuls des tokens de la DA sont utilisés ;
- [ ] les états chargement / vide / erreur sont dessinés ;
- [ ] le rendu tient aux breakpoints et thèmes retenus ;
- [ ] aucun anti-pattern de la DA (§ 13).

## Suivi

| Écran | Parcours | Fil de fer | Haute fidélité | États | Breakpoints | Statut |
| --- | --- | --- | --- | --- | --- | --- |
| {{ECRAN}} | ☐ | ☐ | ☐ | ☐ | ☐ | brouillon |

Statuts : `brouillon` → `à valider` → `validée`. Une maquette validée qui change repasse en `à valider`.

## Après validation

- La tâche « Maquettes » de `docs/plan/a-faire.md` passe dans `fait.md`, et le critère correspondant de `docs/plan/phases.md` est coché.
- Le front s’implémente composant par composant (tous états), puis écran par écran, en comparant chaque capture `docs/screenshots/` à sa maquette.
- Tout écart volontaire est d’abord reporté ici (maquette mise à jour et revalidée), jamais improvisé dans le code.

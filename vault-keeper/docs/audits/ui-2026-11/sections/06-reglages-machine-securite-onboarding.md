# 06 — Réglages, Machine, Sécurité et Configuration guidée

Périmètre : `Réglages` (`features/settings/Settings.tsx`), `Machine` (`features/machine/Machine.tsx`, après PR #19), `Sécurité` (`features/audit/Audit.tsx`), `Configuration guidée` (`features/onboarding/Onboarding.tsx`).

Preuves : `screens/settings__normal__1440x900.webp`, `screens/machine__normal__1440x900.webp`, `screens/audit__normal__1024x700.webp`, `screens/audit__normal__1440x900.webp`, `screens/onboarding__etape-12.webp`, `screens/onboarding__etape-13.webp`, `data/parcours-resume.md`.

---

## Réglages — Général (`settings`)

### Points forts
- Écran léger (214 nœuds DOM, 0 débordement), bascule instantanée (5–11 ms) entre les 3 sous-onglets `Général / Machine / Sécurité`, rappel rassurant au-dessus du TOML (« Sans aucun secret : les clés API sont dans le trousseau »).

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **mineur** | **Éditeur TOML brut exposé directement sur l'onglet Général.** Prend toute la moitié basse de l'écran et intimide un utilisateur non technique ; le bouton `Valider et enregistrer` blanc pur capte tout le poids visuel de la page. | `screens/settings__normal__1440x900.webp` | Replier l'éditeur TOML par défaut dans un accordéon « Mode avancé (profile.toml) » ou un 4ᵉ onglet `Avancé`. |
| 2 | **mineur** | **Réglage « Gravure de la Recherche » éloigné de son contexte.** Choisir `Thème / Nuit / Sépia / Améthyste / Ocre` sans voir la gravure de l'écran Recherche oblige à faire des allers-retours. | `screens/settings__normal__1440x900.webp` | Ajouter un mini-aperçu des teintes ou proposer le sélecteur directement depuis l'écran `Rechercher`. |
| 3 | **mineur** | **Absence d'état des outils locaux (OCR `tesseract` / langue `fra`, `whisper-cli`)** dans Réglages ou Machine, alors que l'absence de `tesseract` / `fra` provoque des centaines d'échecs. | Audit ingestion #16 | Afficher une carte compacte « Outils locaux » (tesseract, langue `fra`, commande d'installation copiée en un clic) dans `Machine` ou `Général`. |

---

## Réglages — Machine (`machine`)

### Points forts
- **Très réussie depuis la PR #19** : jauge CPU arc lisible, état thermique / alimentation / régime en vert émeraude net, 4 cartes radio claires (`Performance`, `Équilibré`, `Silencieux`, `Auto`) qui fusionnent choix et explication. 0 débordement, 0 clic impossible.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **mineur** | **Bande `HISTORIQUE CPU` vide au démarrage** : occupe ~90 px de hauteur vide (`2 × 3 s`) et repousse le panneau `Bridage appliqué` sous la ligne de flottaison en `1440×900`. | `screens/machine__normal__1440x900.webp` | Réduire la hauteur minimale du graphe d'historique pour que `Instrument`, `Profil de régulation` et `Bridage appliqué` tiennent tous au-dessus de la ligne de flottaison en `1440×900`. |

---

## Réglages — Sécurité (`audit`)

### Points forts
- Bloc `Garanties` clair, vérifiable et honnête (y compris l'avertissement `⚠ Un agent CLI gère lui-même son réseau : l'app ne peut pas le filtrer`), suivi immédiatement de la liste blanche `Hôtes autorisés`.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Explosion DOM : 4 224 à 5 224 nœuds DOM** pour le tableau `Journal des sorties réseau` (400 lignes rendues d'un coup, sans pagination ni filtre par fournisseur/hôte/statut). | `data/parcours-resume.md` (`audit` mesures) | Paginer par tranches de 50 lignes et ajouter un filtre rapide (`Tous / Autorisés / Refusés`, par fournisseur). |
| 2 | **majeur** | **Débordement horizontal à `1024×700`** sur le tableau `Journal des sorties réseau` (`div.panel-body`). | `data/parcours-resume.md` (`audit` débordements) | Envelopper la table dans un conteneur `overflow-x: auto` et compacter les colonnes (`Empreinte` tronquée avec copie au clic). |

---

## Configuration guidée (`onboarding`)

### Points forts
- Esthétique soignée et différenciante : diamant ASCII qui se taille au fil des réponses, panneau récapitulatif latéral en direct (« Ton espace »), barre de progression par segments, et badge indiquant où chaque réglage pourra être modifié plus tard (`se règle ensuite dans Réglages 9`).

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Absence d'écran de confirmation / synthèse finale.** À l'étape 12/12 (« Un besoin que ces options ne couvrent pas ? »), cliquer `Terminer` renvoie brutalement vers l'Accueil (`onboarding__etape-13.webp`) avec un simple toast éphémère « Configuration enregistrée ». L'utilisateur ne voit ni le récapitulatif des coffres/règles créés, ni le lien vers `CUSTOM_NEEDS.md` pourtant promis dans le sous-titre de la question 12, ni la prochaine étape concrète. | `screens/onboarding__etape-12.webp`, `screens/onboarding__etape-13.webp`, `data/parcours.json` (`onboarding.etapes[11..13]`) | Ajouter un écran final dédié (diamant achevé à 100 %, fichiers/coffres configurés, lien vers `CUSTOM_NEEDS.md` si rempli, bouton « Commencer » / lancement de la visite guidée — cf. PR #7 Lot C). |
| 2 | **mineur** | **Troncatures et jauge bloquée à `92 %` dans la carte « Ton espace »** : sur la dernière question (12/12), la progression indique `92 %` et les libellés de clés sont coupés (`AUTOMATISA...`, `MODÈLE LOC...`, `DOSSIER SU...`). | `screens/onboarding__etape-12.webp` | Raccourcir les libellés clés (`AUTO`, `MODÈLE`, `DOSSIER`) ou élargir la colonne clé de 12 px ; afficher `100 %` sur l'écran final. |
| 3 | **mineur** | **Transition trompeuse vers le cortex d'exemple.** L'étape juste après `Terminer` montre `260 notes · 3 coffres · exemple` avec tous les compteurs à 0, ce qui laisse croire à un utilisateur neuf que des notes existent déjà. | `screens/onboarding__etape-13.webp` | Afficher un bandeau d'accueil premier lancement clair (« Ton espace est prêt — dépose un premier fichier ») tant que le coffre est vide. |

---

## Synthèse

**Machine** et **Réglages — Général** sont propres et bien hiérarchisés. Les deux vrais chantiers de cette section sont : **paginer et rendre responsive le journal d'audit réseau** (`Sécurité`, 5 200 nœuds DOM + overflow `1024×700`) et **ajouter un véritable écran de conclusion à la Configuration guidée** (relié à `CUSTOM_NEEDS.md` et à la visite guidée de la PR #7).

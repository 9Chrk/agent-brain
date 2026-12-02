# Vault Keeper (Synapse) — audit des problèmes actuels

Date de l’audit : 30 novembre 2026 · Base du dépôt inspectée : `main`, `64d80f9` · Incident macOS : 29 novembre 2026, heure de Bruxelles.

> **Statut au 2 décembre 2026 — Résolu.**
> - **VK-01 à VK-80** (les 80 points de cet audit) et **VK-81 à VK-108** (28 anomalies complémentaires découvertes pendant la correction) ont tous été corrigés et couverts par tests dans le commit `7d91159`.
> - Les défauts de fluidité UI, la lenteur d’Aiguillage sur grands jeux de règles, l’identité **Synapse** (logo vectoriel + icônes OS + tray), le retour contextuel vers « Comment ça marche » et le morphing fluide du projecteur de la visite guidée ont été traités dans `5c837dd`, `4c27419` et `6c51064`.
> - Ce document est conservé comme **référence historique** et corpus d’acceptation ; voir [`STATUS.md`](../architecture/STATUS.md) pour l’état à jour.

Ce dossier sert à préparer des lots de correction. Il part de l’app installée, de la file d’ingestion et des écarts encore visibles dans le code. Les rapports de novembre restent utiles comme historique et comme corpus de tests. Le présent relevé les confronte à la base actuelle pour éviter de rouvrir des anomalies déjà traitées.

## 1. Synthèse et ordre de traitement

| Réf. | Problème | Impact utilisateur | Niveau de preuve | Priorité |
|---|---|---|---|---|
| VK-01 | Un PDF interrompt toute l’application en release | Fermeture de l’app pendant une conversion automatique | Reproduit hors UI avec le document de l’incident | P0 |
| VK-02 | La récupération relance le job interrompu sans distinguer les interruptions répétées | Boucle de crash et accès à la file compromis | Trois rapports concordants, état SQLite et lecture du mécanisme | P0 |
| VK-03 | Une erreur du worker peut ressembler à une file vide, et une erreur de persistance peut laisser un job actif | File immobile sans diagnostic exploitable à l’écran | Chemins confirmés dans le code, impact à reproduire sous panne | P1 |
| VK-04 | Démarrage du worker couplé à l’installation des watchers ; rescan à chaud | Des dossiers mal configurés peuvent bloquer le démarrage ou générer du travail inutile | Couplage et rescan confirmés dans le code | P1 |
| VK-05 | Le dépôt mélange doublon et nouvel ajout et renvoie un résultat partiel peu explicite | L’utilisateur ne sait pas quels fichiers seront réellement traités | Contrat IPC et lecture synchrone confirmés, latence à mesurer | P1 |
| VK-06 | L’empreinte de stockage dépend de la rétention des artefacts et de SQLite | Espace disque occupé et arbitrage difficile entre reprise et nettoyage | Rétention confirmée, volumes historiques à remesurer | P1 |
| VK-07 | Le build installé offre peu de preuves exploitables après un arrêt natif | Diagnostic long quand la pile est dépourvue de symboles | Observé sur le binaire de l’incident | P1 |
| VK-08 | L’OCR long partage les créneaux de traitement et certaines attentes restent difficiles à expliquer | Impression de blocage en traitement massif ou en pause | Concurrence et bornes confirmées, impact actuel à mesurer | P2 |
| VK-09 | Le comportement de la capture quand les préférences et la mémoire ciblent le même coffre dépend d’un changement local | Destination des préférences difficile à garantir | Diff local et branche de code de `HEAD` inspectés | P2 |
| VK-10 | Une annulation partielle peut classer tout le job comme annulé | Des écritures subsistent alors que l’état global suggère la fin de l’annulation | Condition moteur et retour UI inspectés | P1 |
| VK-11 | L’annulation d’un déplacement ignore l’échec du retrait de la destination | Deux copies peuvent subsister et le journal peut déclarer l’opération annulée | Chemin d’erreur confirmé dans le code | P1 |
| VK-12 | Une réindexation partielle peut retirer des notes de la recherche | Des notes présentes dans le coffre disparaissent temporairement des résultats | Parcours disque et suppression SQL recoupés | P1 |
| VK-13 | Une sauvegarde échouée peut déclencher une notification de succès | L’utilisateur peut croire qu’il dispose d’un point de restauration | Contrats moteur, IPC et UI recoupés | P1 |
| VK-14 | Sauvegarde du profil et activation des watchers peuvent diverger | L’écran annonce une erreur alors qu’une partie du changement est déjà persistée | Ordre des mutations confirmé | P1 |
| VK-15 | Le renommage d’un coffre engage SQLite et le profil en deux temps | Un arrêt intermédiaire peut désaligner l’historique et la configuration | Fenêtre de panne établie par lecture | P1 |
| VK-16 | Une approbation par lot peut s’arrêter après des écritures sans bilan partiel | Il faut reconstituer ce qui a été appliqué et ce qui reste en revue | Boucle et gestion d’erreur confirmées | P1 |
| VK-17 | Le diff d’historique utilise le contenu actuel et identifie les fichiers par chemin seul | Une édition ultérieure ou deux coffres homonymes peuvent rendre le résultat ambigu | Modèle et lecture inspectés | P2 |
| VK-18 | Le coût et la fidélité du Cortex dépendent du parcours disque et de l’échantillon | Le graphe peut paraître incomplet ou pointer vers une note homonyme | Algorithme confirmé, latence à mesurer | P2 |
| VK-19 | Le découpage et la synthèse peuvent écarter des passages d’un texte long | Une note semble couvrir un document entier alors qu’une partie manque | Deux chemins de perte de couverture inspectés | P1 |
| VK-20 | La capture peut dépasser un passage non abouti ou interpréter un remplacement comme une continuation | Des tours peuvent manquer dans les récapitulatifs | Contrat du curseur et identité de capture inspectés | P1 |
| VK-21 | Le budget cloud mensuel dépend des fournisseurs encore configurés | Retirer ou renommer un fournisseur peut réduire rétroactivement le total utilisé pour l’admission | Requête SQL et construction du périmètre recoupées | P1 |
| VK-22 | Un échec après réponse LLM peut séparer l’usage facturé du résultat du job | Un rejeu peut rappeler le modèle pour un résultat déjà produit | Ordre des écritures et gestion des erreurs inspectés | P1 |
| VK-23 | Des erreurs de surveillance peuvent passer sans diagnostic au niveau de la source | Une source active peut manquer des fichiers sans signal | Branches de scan et de notification confirmées | P1 |
| VK-24 | Les embeddings ont un chemin de contrôle distinct des appels LLM d’ingestion | La recherche et la réindexation peuvent encore solliciter un fournisseur mis en pause | Chemins d’appel et contrôles comparés | P2 |
| VK-25 | Une actualisation périodique peut écarter une réponse lente mais valide | Vue de file ou statut durablement ancien sous charge | Concurrence et filtrage des réponses confirmés, latence à reproduire | P2 |
| VK-26 | La purge peut afficher un état terminal avant la fin des opérations | Nettoyage incomplet difficile à reprendre depuis l’interface | Ordre des écritures et condition UI recoupés | P1 |
| VK-27 | La copie d’une archive et son référencement sont séparés | Un original peut rester sur disque hors du suivi du job | Écriture fichier et deux mutations SQLite distinctes | P1 |
| VK-28 | La gestion d’archive déduit son identité de raccourcis différents | Réutilisation d’une copie non vérifiée ou conservation injustifiée | Chemin d’archive et requête de recherche comparés | P2 |
| VK-29 | Un PDF mixte peut passer sans OCR pour ses pages scannées | Une partie du document est absente du texte converti | Condition de repli confirmée à l’échelle du document | P1 |
| VK-30 | L’échéance OCR ne couvre pas toute la durée de traitement d’une page | Conversion plus longue que la borne annoncée | Ordre des opérations confirmé | P2 |
| VK-31 | Le profil du bureau et celui de la CLI peuvent diverger | Paramètres effectifs différents et risque d’écraser un changement récent | Cache par moteur, écriture du fichier complet et fichier temporaire fixe | P1 |
| VK-32 | Une sortie réseau peut apparaître en direct sans trace durable | Journal d’audit incomplet après redémarrage en cas de panne SQLite | Échec de persistance ignoré dans le puits d’audit | P1 |
| VK-33 | Une reprise peut réactiver un job qui vient d’être annulé | Une action de reprise concurrente peut remettre du travail en file | Lecture puis mise à jour sans condition sur l’ancien état | P1 |
| VK-34 | La reprise des plans dérivés examine une fenêtre réduite | Un plan ancien peut rester en pause après redémarrage | Filtrage spécialisé après la limite SQL | P2 |
| VK-35 | Le jardinage manuel enregistre l’annulation après l’écriture | Des notes ou la configuration du graphe peuvent changer sans entrée d’undo durable | Mécanisme distinct du jardinage journalisé du pipeline | P1 |
| VK-36 | L’export de besoins anonymise seulement certains champs du profil | Des détails locaux peuvent être copiés dans un prompt de support | Champs masqués et champs conservés recoupés | P2 |
| VK-37 | Le statut des clés confond absence et indisponibilité du trousseau | Un fournisseur peut rester affiché comme non configuré après rétablissement du trousseau | Conversion de l’erreur en booléen et cache confirmés | P2 |
| VK-38 | Une reprise thermique ratée peut rester sans nouvelle tentative | Le mode machine indique une reprise alors que des jobs restent en pause | Déclenchement sur changement de régime confirmé | P2 |
| VK-39 | Certaines destinations invalides passent la validation du profil | Une règle enregistrée casse le traitement seulement lorsqu’elle correspond à un document | Validation et résolution des destinations recoupées | P2 |
| VK-40 | Un profil illisible peut empêcher l’ouverture de l’interface de récupération | Impossible d’atteindre les réglages pour réparer le démarrage | Propagation de l’erreur jusqu’au démarrage Tauri vérifiée dans le code | P1 |
| VK-41 | La déduplication peut fusionner deux intentions d’ingestion distinctes | Le second dépôt peut réutiliser le premier pipeline ou contexte de source | Clé de déduplication et retour avant insertion confirmés | P2 |
| VK-42 | La priorité stricte ne garantit pas de progression des jobs moins prioritaires | Un ancien job peut attendre tant que des jobs plus prioritaires restent admissibles | Ordre SQL confirmé, impact sous charge à mesurer | P2 |
| VK-43 | Modifier une note hors UTF-8 peut altérer ses octets | Une note ancienne peut perdre des caractères que l’annulation ne sait plus restituer | Décodage, empreintes et données d’annulation recoupés | P1 |
| VK-44 | Une insertion Markdown peut viser la mauvaise rubrique | Une mise à jour apparaît sous un autre titre ou dans un exemple de code | Recherche de rubrique et calcul du point d’insertion confirmés | P2 |
| VK-45 | Le rendu YAML peut changer le type d’une propriété textuelle | Obsidian peut interpréter un titre ou un résumé comme une liste, un nombre ou un booléen | Construction des métadonnées et sérialisation recoupées | P2 |
| VK-46 | Une commande Git intermédiaire peut échouer sans arrêter la sauvegarde | L’index peut être incomplet ou la sauvegarde peut être présentée comme inutile | Codes de sortie et décisions de sauvegarde recoupés | P1 |
| VK-47 | Le filtrage anticipé peut court-circuiter l’ordre des règles | Un document peut être ignoré malgré une règle prioritaire ou une destination imposée | Contrôle avant conversion et routeur principal comparés | P1 |
| VK-48 | La clé d’un fournisseur reste liée à son seul identifiant | Une nouvelle configuration peut réutiliser une clé prévue pour l’ancienne origine | Indexation du trousseau, rechargement du profil et création des fournisseurs recoupés | P1 |
| VK-49 | Un prix inconnu est compté comme nul dans le plafond cloud | Un modèle payant sans tarif configuré peut continuer à consommer malgré un plafond en dollars | Catalogue, estimation, admission et comptabilisation recoupés | P1 |
| VK-50 | La réservation du budget est inférieure à la sortie autorisée | Un appel admis près du plafond peut le dépasser même avec un tarif renseigné | Estimation par défaut, admission et paramètres d’appel comparés | P2 |
| VK-51 | Un fournisseur HTTP sans télémétrie peut être compté comme mesuré à zéro | Les quotas de jetons et l’historique d’usage peuvent sous-estimer les appels | Extraction de l’usage et total SQLite recoupés | P2 |
| VK-52 | Le repli HTTP peut démarrer après l’annulation de l’appel | Une requête supplémentaire peut partir après le retour de l’action d’annulation | Repli OpenAI-compatible et portée du jeton d’annulation recoupés | P1 |
| VK-53 | L’ouverture SQLite modifie le schéma avant de vérifier sa compatibilité | Un ancien binaire peut modifier une base qu’il refuse ensuite, et deux démarrages peuvent se gêner pendant une migration | Ordre des vérifications et mode de transaction examinés | P2 |
| VK-54 | L’adaptateur Codex peut choisir un fragment de la réponse structurée | Une réponse exploitable peut être rejetée ou interprétée comme un résultat incomplet | Sélection JSON, schéma et test de connexion recoupés | P1 |
| VK-55 | Un agent peut échouer après avoir produit une sortie acceptée | Une sortie partielle peut être traitée comme le résultat d’un processus arrivé à terme | Contrôle de statut et lecture bornée recoupés | P2 |
| VK-56 | Le récapitulatif de session ne couvre que le dernier segment capturé | Les décisions du début de session peuvent manquer malgré des captures intermédiaires réussies | Déclenchement, artefact et prompt de récapitulatif recoupés | P2 |
| VK-57 | Un premier scan interrompu peut laisser un index partiel considéré comme prêt | La recherche peut omettre des notes jusqu’à une réindexation explicite | Persistance par note et condition d’initialisation recoupées | P1 |
| VK-58 | Le jardinage automatique peut laisser l’index dans l’état d’avant l’ajout de liens | Le texte recherché peut différer du Markdown effectivement enregistré | Ordre Apply, Garden et normalisation de l’index recoupés | P2 |
| VK-59 | La recherche mélange d’anciens résultats avec le filtre courant | En sélectionnant un coffre, des notes présentes peuvent manquer et un ancien tour peut rester en chargement | État React et appel IPC recoupés | P2 |
| VK-60 | L’envoi en Inbox perd la révision du plan affiché | Une décision prise sur un aperçu ancien peut appliquer la version courante du plan | Interface, payload IPC et vérification moteur recoupés | P1 |
| VK-61 | Le lecteur de capture ignore les messages du rollout Codex vérifié | Une installation suivant le guide peut laisser les conversations Codex sans capture | Guide et lecteur comparés au format JSONL Codex amont, version installée à tester | P2 |
| VK-62 | Un hook de capture peut échouer sans diagnostic local visible | Une capture attendue peut manquer sans explication dans l’application | Retours du script et branches CLI recoupés | P2 |
| VK-63 | Le tag de release et la version du paquet sont définis séparément | Une release peut contenir un installateur dont la version diffère de celle annoncée | Workflow de release et manifestes recoupés | P2 |
| VK-64 | Le réglage `app.updates` ne déclenche aucune mise à jour | Un profil peut annoncer une préférence de mise à jour sans effet sur la version installée | Schéma du profil, initialisation Tauri et parcours de distribution relus | P2 |
| VK-65 | Un plan recalculé après conflit peut s’appliquer avant sa nouvelle revue | Après un arrêt, l’écriture peut reprendre sur un plan que l’utilisateur n’a pas confirmé | Ordre des mutations et reprise SQLite recoupés | P1 |
| VK-66 | Une relance peut remettre en file un job encore exécuté | Deux exécutions du même job peuvent se disputer son état et ses artefacts | Annulation, reprise de ligne et enregistrement des exécutions recoupés | P1 |
| VK-67 | L’annulation peut solder son journal alors que le coffre est indisponible | Une note créée par Vault Keeper peut rester dans le coffre d’origine après son retour | Ouverture du coffre, restauration et marquage SQLite recoupés | P1 |
| VK-68 | Une restauration réussie peut rester enregistrée comme non annulée | Après redémarrage, l’annulation peut signaler un conflit sur une note qu’elle a déjà restaurée | Ordre disque puis SQLite et comparaison d’empreintes recoupés | P1 |
| VK-69 | Un renommage réussi peut laisser l’ancien identifiant dans les plans et l’undo | Des jobs en revue peuvent échouer et des écritures déjà effectuées devenir impossibles à annuler | Colonnes renommées, données sérialisées et contrôle à la restauration recoupés | P1 |
| VK-70 | Un événement de l’ancienne surveillance peut être associé au nouveau coffre | Après modification d’une source, un ancien événement peut alimenter une destination différente de celle configurée au moment de sa réception | Révision des événements, enregistrement du profil et sélection du coffre recoupés | P1 |
| VK-71 | Le changement de jour budgétaire peut être consommé pendant une pause | Un job redevenu admissible peut rester en attente pendant la nouvelle journée | Marqueur UTC, sélection des jobs et levée de pause recoupés | P1 |
| VK-72 | La File et la Revue peuvent cacher des jobs encore actionnables | Un job à revoir ou à reprendre peut rester compté mais inaccessible dans la liste | Fenêtre IPC, requête SQLite et filtrage des écrans recoupés | P1 |
| VK-73 | Le questionnaire peut appliquer les réponses d’une branche abandonnée | Le profil LLM sauvegardé peut différer du choix final du questionnaire | Conservation du brouillon et application des effets Rust recoupées | P1 |
| VK-74 | Un démon peut démarrer sans reprendre les jobs d’un ancien démon | Un job sans propriétaire peut rester affiché comme en cours malgré le retour du worker | Vérification des verrous à l’ouverture et acquisition du démon recoupées | P2 |
| VK-75 | La redirection en Inbox peut produire des chemins en conflit ou des liens cassés | La première extraction de tâches peut échouer et un découpage peut créer un sommaire incohérent | Plans de tâches et de découpage comparés à la redirection et à la simulation | P2 |
| VK-76 | La cible d’une fiche de cours dépend des fichiers voisins | Un support peut se retrouver dans deux fiches, ou partager une fiche avec un autre support | Construction du nom, détection des homonymes et écriture de la fiche recoupées | P2 |
| VK-77 | Les embeddings conservent le même identifiant lors d’un changement d’origine | La recherche peut comparer des vecteurs calculés par deux instances différentes sous le même nom de modèle | Chemins d’appel et requêtes vérifiés, SQL exécuté en mémoire | P2 |
| VK-78 | Le filtre de dossier accepte des noms ou des préfixes au-delà du dossier demandé | Une recherche filtrée peut inclure des notes d’un dossier voisin ou des notes dont seul le titre du fichier correspond | Filtrage des chemins et application à la recherche confirmés | P2 |
| VK-79 | Des types de fichiers choisis ensemble peuvent se remplacer | Une source peut ignorer les formats sélectionnés avant le dernier effet appliqué | Options du questionnaire et remplacement de valeurs recoupés | P2 |
| VK-80 | La détection de modèles peut écraser un brouillon déjà modifié | Les champs saisis ou le type de fournisseur choisi peuvent changer lorsqu’une ancienne détection aboutit | Détection IPC et parcours du formulaire recoupés | P2 |

P0 signifie perte de disponibilité du produit. P1 couvre les problèmes qui affectent le traitement, la récupération ou le diagnostic. P2 couvre les cas dont l’impact dépend du profil ou de la charge. « Confirmé dans le code » décrit une propriété du chemin exécuté. Une mesure ou un rejet effectivement observé est signalé séparément.

## 2. Versions et méthode

- **Application installée lors de l’incident.** Vault Keeper 0.1.0, macOS ARM64. Le UUID de l’exécutable installé correspondait à celui des rapports de crash. Son SHA-256 correspondait au binaire release local examiné pendant l’investigation. Le profil de compilation commité à la base utilisait `lto = true`, `strip = true` et `panic = "abort"`.
- **Dépôt.** Le commit `17d598b` a remanié la reprise, les verrous, les budgets, les watchers et le traitement des événements. Le rejeu documenté du 28 novembre a exercé des scénarios isolés avec un faux Ollama. Le commit `64d80f9` concerne le rendu du résultat de sauvegarde.
- **Modifications locales présentes avant cet audit.** `Cargo.toml` contient déjà un essai avec `panic = "unwind"`. `scripts/check-boundaries.sh` contient le garde-fou associé et un exemple local sert de sonde PDF. Le code et le test de capture présentent un autre diff local. Le rejeu release après le changement de stratégie de panique n’a pas fourni de résultat exploitable dans les traces disponibles. Le statut du correctif reste « candidat à valider ».
- **Sources.** Rapport macOS fourni, trois rapports locaux comparés, journal et métadonnées SQLite consultés pendant l’investigation, sonde de conversion locale, puis relecture du code et des audits de novembre. Les extraits du document utilisateur, les chemins privés et les identifiants complets sont exclus de ce dossier.
- **Complément du 1er décembre 2026.** Revue statique des 14 composants du périmètre sur `9chrk/vault-keeper-audit-2026-11-30`, au commit [`dd74946b`](https://github.com/9Chrk/agent-brain/commit/dd74946b35677425b7224e77e1ffab3f1b4b13bc). Les constats VK-43 à VK-64 et leurs critères d’acceptation portent sur cette révision. Les vérifications d’exécution restent à mener dans un profil de test. Les observations de l’incident et la référence à `main` ci-dessus concernent le relevé du 30 novembre.
- **Seconde passe du 1er décembre 2026.** Revue du commit [`dc88a1cb`](https://github.com/9Chrk/agent-brain/commit/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb) autour de la reprise des écritures, de la file, de la surveillance, du questionnaire, des cours et de la recherche. Les constats VK-65 à VK-80 proviennent de la lecture du code. Pour VK-77, les requêtes extraites du code ont aussi été exécutées dans une base SQLite en mémoire avec une note synthétique. Cet essai vérifie les critères de réutilisation et de sélection des vecteurs. Le basculement complet entre deux instances Ollama et les autres scénarios d’acceptation restent à exécuter.

Le parcours concerné va du dépôt ou du dossier suivi à la prise de job SQLite, puis à la conversion, à la préparation de la note et à son application via un plan. Le crash s’est produit en amont de la préparation de la note. Les comportements d’archivage, de revue et d’application restent des frontières distinctes à vérifier lors des tests de reprise.

## 3. VK-01 — La conversion PDF peut arrêter l’application entière

### Ce qui a été observé

Le rapport joint signale un `EXC_CRASH (SIGABRT)` sur le thread 18 à 15:54:06, environ 4,506 s après le lancement. Deux autres rapports du même après-midi montrent la même suite d’offsets dans l’image de l’application, avec des numéros de threads différents. Le thread principal attendait dans la boucle AppKit. Les traces WebKit autour du crash ne suffisent pas à lui attribuer l’arrêt.

Le journal enregistre des conversions avant le premier arrêt et annonce la reprise d’un job aux deux démarrages suivants. La base, consultée après le dernier arrêt, laissait le job du syllabus PDF en `running / convert`, avec zéro tentative consommée. Les dernières lignes du journal nommaient aussi d’autres PDF traités auparavant. L’état du job et le rejeu sont les éléments qui identifient le document à examiner.

La sonde release appelant le registre de conversion sur le document concerné reproduit un arrêt du processus avec code 134. Elle émet le message `bad length of hexstring` dans `adobe-cmap-parser` 0.4.1. C’est la preuve directe sur le chemin de conversion. Le binaire installé est dépourvu des symboles requis pour attribuer ses offsets à des lignes. Le rebuild de diagnostic a un UUID différent et ses adresses ne peuvent pas servir de symbolication exacte du crash original.

### Mécanisme

`Registry::convert` délègue le PDF à `pdf::analyze`. L’extraction de texte passe par `pdf-extract`, dont l’analyse des correspondances caractères/Unicode peut atteindre `adobe-cmap-parser`. La dépendance panique lorsqu’elle ne sait pas traiter la longueur rencontrée. Vault Keeper entoure déjà l’extraction et les appels de rasterisation de `catch_unwind`. Avec la stratégie `abort`, la panique termine directement le processus et le code de récupération n’a aucune possibilité de rendre une erreur.

La logique prévoit une réparation de la table xref puis un repli vers une ouverture raster et l’OCR. Ces branches dépendent de la possibilité de reprendre la main. Le rejeu devra relever séparément la survie du processus et le résultat documentaire : texte exploitable, bascule OCR ou échec métier explicite. La première propriété suffit à fermer le crash, la seconde détermine ce que devient le job.

### Travail à préparer

- Rejouer le document d’origine dans une release issue du profil corrigé et conserver le code de sortie ainsi que l’issue de conversion. Exécuter le rejeu sans fournisseur ni coffre réel.
- Vérifier les chemins d’extraction, d’ouverture et de rendu sur le build distribué. Un test Rust standard peut utiliser une autre stratégie de panique que l’exécutable empaqueté.
- Comparer les options de traitement de la dépendance dans un second lot : parseur corrigé, repli mieux qualifié, ou isolation hors processus si les incidents montrent des arrêts irrécupérables. Le passage à `unwind` couvre les paniques récupérables dans les frontières existantes. Les dépassements de pile, arrêts natifs et limites mémoire restent des scénarios à couvrir séparément.

**Acceptation.** En release, le PDF ne ferme plus le processus, son job aboutit à un état explicable et un job sain placé derrière lui termine. La validation couvre au moins un PDF texte, un scan OCR et un PDF irréparable. Le résultat est vérifié sur l’app empaquetée en plus de la sonde.

**Code.** [Profil release](../../Cargo.toml) · [Analyse et rasterisation](../../crates/vk-ingest/src/pdf.rs) · [Conversion](../../crates/vk-engine/src/pipeline.rs) · [Tests PDF existants](../../crates/vk-ingest/tests/pdf.rs).

## 4. VK-02 — La reprise automatique peut reproduire un arrêt en boucle

À l’ouverture du moteur, la récupération contrôle les verrous du démon et des jobs. Elle tente d’abord de traiter les écritures interrompues, puis `Queue::recover` repasse les jobs `running` à `queued`. Le job garde son étape et peut être repris à partir de ses artefacts persistés. Cette stratégie permet de récupérer une fermeture accidentelle. Elle traite de la même façon un fichier qui arrête systématiquement le processus.

Le compteur `attempts` gère les erreurs qui reviennent au moteur. L’arrêt observé arrive avant ce retour et le compteur est resté à zéro. Un démarrage suivant peut donc reproduire la même séquence indéfiniment, même si les réessais métier sont bornés. Une pause globale peut laisser passer les étapes gratuites, dont la conversion. Elle ne constitue donc pas une mise à l’abri du document concerné.

**Décisions à prendre.** Distinguer une première interruption, une interruption répétée au même stade et une écriture en cours de récupération. Définir où conserver l’information et à quel moment la mettre à jour. Prévoir un état visible ou une action de mise à l’écart qui conserve le motif et permet un rejeu volontaire. Rendre l’historique de reprise suffisamment précis pour faire le lien entre le job et son étape sans copier son contenu.

**Acceptation.** Dans un profil isolé, une première fermeture forcée permet la reprise d’un job sain. Une interruption répétée au même stade laisse l’application accessible, le job concerné identifiable et la file capable de progresser. Les actions relancer, annuler et purger restent cohérentes. Un job pris par une autre instance active n’est pas repris par erreur. Les scénarios autour d’`Apply` vérifient l’absence de double écriture et la conservation des traces d’annulation.

**Code.** [Ouverture et verrous de récupération](../../crates/vk-engine/src/lib.rs) · [Reprise SQLite et claim](../../crates/vk-queue/src/lib.rs) · [Exécution de daemon](../../crates/vk-engine/src/vk_watch_handle.rs).

## 5. VK-03 — Le worker et la file manquent d’un signal de santé

Les deux boucles d’exécution du démon traitent `Ok(0)` et `Err(_)` dans la même branche. Une erreur qui remonte de la file ou du calcul du budget peut donc déclencher la même attente qu’une file vide, sans message propre à cette branche. À l’intérieur du pipeline, `advance` consigne une erreur de persistance puis renvoie `false`. `finish` consigne aussi les échecs de mise à jour. Si la mutation échoue, l’état en base peut rester `running` alors que le chemin de traitement s’arrête. Le code actuel fournit déjà des logs dans ces fonctions et un message d’erreur de démarrage du démon. Le manque porte sur le suivi d’un worker déjà démarré et la réconciliation après une erreur en cours de job.

**Impact.** Les compteurs de l’accueil peuvent afficher un job comme actif sans exécution réelle. Une file immobile peut avoir des causes différentes, notamment panne de base, erreur transitoire, saturation ou absence de travail admissible. Ces états demandent des réponses utilisateur différentes.

**Travail à préparer.** Rendre observable le résultat des boucles d’exécution, avec regroupement des erreurs répétitives. Définir le sort d’un job dont la transition ne peut être persistée et les conditions sous lesquelles une remise en file est sûre. Distinguer l’état de la file de la disponibilité des sources et du worker. Examiner la reprise des opérations où le disque et SQLite peuvent avoir avancé à des moments différents.

**Acceptation.** Injecter un défaut de lecture et un défaut de mise à jour dans une file isolée. L’utilisateur doit pouvoir distinguer panne et attente normale. Après retour à une base saine, chaque job doit retrouver un état cohérent, sans passer en succès avant la persistance du résultat ni rejouer une écriture déjà constatée.

**Code.** [Boucles du démon](../../crates/vk-engine/src/vk_watch_handle.rs) · [Transitions de pipeline](../../crates/vk-engine/src/pipeline.rs) · [État exposé à l’UI](../../app/src-tauri/src/lib.rs).

## 6. VK-04 — Un changement de configuration des sources peut perturber le traitement

`spawn_with_known` installe le dispositif de surveillance avant de lancer les workers. Les chemins absents sont filtrés et journalisés. Si l’installation restante renvoie une erreur, la fonction se termine avant de créer les workers. Au démarrage, le shell Tauri expose ce défaut dans `profile_errors`. Au rechargement, l’ancien dispositif est conservé si le nouveau n’a pas démarré. Ces améliorations laissent ouverte la question de l’indépendance entre ingestion manuelle et surveillance des dossiers.

Plusieurs mutations du profil passent par `restart_daemon`, lequel appelle `reload_watchers` quand un handle existe. Ce rechargement appelle le scan avec `known = None`. Les fichiers peuvent être reparcourus, lus et hachés même si la déduplication empêche de créer de nouveaux jobs. L’effet est plausible sur les gros corpus. Le débit réel et la latence UI du build actuel restent à mesurer. La file bornée du watcher et le rescan sur débordement existent déjà.

**Acceptation.** Couvrir un watcher non disponible au lancement, un changement hors watchers, une modification de filtre à chemin constant, et une rafale d’événements pendant une copie. Les dépôts manuels doivent rester traitables selon le comportement dégradé retenu. Un changement sans rapport avec les sources n’entraîne pas de parcours complet. La mise à jour d’un filtre continue à redécouvrir les fichiers pertinents, et une erreur de surveillance est attribuée au dossier concerné.

**Code.** [Rechargement IPC](../../app/src-tauri/src/lib.rs) · [Démarrage et rescan](../../crates/vk-engine/src/vk_watch_handle.rs) · [Lecture et soumission d’un fichier](../../crates/vk-engine/src/lib.rs).

## 7. VK-05 — Le résultat du dépôt ne décrit pas clairement les décisions par fichier

Le moteur renvoie `(Job, bool)`. Lors du dépôt, l’IPC ajoute le job retourné à la réponse en écartant ce booléen. Les erreurs individuelles sont consignées en avertissement. La commande traite au plus 1 000 entrées et effectue la soumission synchrone, qui peut inclure lecture intégrale, hachage et persistance. Le traitement des dossiers a depuis obtenu un chemin de remontée distinct. Le constat historique « tous les dossiers sont ignorés en silence » ne doit donc pas être repris tel quel.

**Impact.** Dans un lot qui mélange des fichiers nouveaux, des doublons et des refus, l’utilisateur peut confondre « déjà connu » et « ajouté ». Un refus d’anti-boucle ou de taille mérite un résultat rattaché au fichier. Le risque de ralentissement natif pendant un dépôt lourd reste à mesurer.

**Acceptation.** Un seul dépôt contient un nouveau fichier, un doublon, un dossier, un chemin invalide, un original du coffre et un fichier trop volumineux. Les retours distinguent chaque décision et rendent visible la limite du lot. Mesurer la réactivité de la fenêtre lors d’un dépôt lourd sur macOS avant de décider du déport en tâche de fond.

**Code.** [Commande de dépôt](../../app/src-tauri/src/lib.rs) · [Soumission et anti-boucle](../../crates/vk-engine/src/lib.rs).

## 8. VK-06 — La rétention des originaux et la taille sur disque restent à piloter

Les anciens chiffres de l’audit d’ingestion décrivent un instantané antérieur. Le code a depuis ajouté le nettoyage d’artefacts transitoires pour plusieurs états terminaux. L’exception des jobs ignorés faute d’outil conserve volontairement le brut pour relancer l’OCR ou la transcription, même quand la source a disparu. Le chemin `finish` ne demande pas le même nettoyage pour `Failed`. Le retrait des données utiles à une relance dépend donc de l’état du job, de son étape et de la disponibilité de l’original.

**Questions à mesurer.** Quelle part du volume correspond aux bruts, aux documents intermédiaires, aux artefacts de revue, à la base, et au WAL ? Quels états concentrent cette part ? Combien de pages libres subsistent après nettoyage ? Une suppression logique peut réduire les données utilisées sans restituer immédiatement l’espace du fichier SQLite.

**Acceptation.** Mesurer une base représentative en lecture seule puis exercer chaque politique sur une copie. Vérifier la relance d’un outil manquant avec et sans source, l’historique, la revue et la relance d’un échec en conservant l’empreinte. Tout nettoyage ou compactage plus large doit disposer d’une stratégie de sauvegarde, de seuils et d’une estimation du temps d’indisponibilité.

**Code et historique.** [Fin du pipeline](../../crates/vk-engine/src/pipeline.rs) · [Labo d’usage, reprise et nettoyage](USAGE-LAB-2026-11.md).

## 9. VK-07 — Le build distribué manque d’éléments de diagnostic

Trois rapports de crash concordants ont fourni l’UUID et la pile d’offsets. Le binaire correspondant est stripped et aucun dSYM compatible n’a été retrouvé pendant l’investigation. Le rebuild instrumenté a produit un UUID différent. Chercher des symboles par décalage sur ce rebuild a produit des frames incompatibles entre elles. Le diagnostic a finalement reposé sur la reproduction locale, un moyen qui dépend de la disponibilité du document concerné.

**Travail à préparer.** Conserver les symboles et l’identité de chaque build empaqueté. Définir un journal local minimal du dernier job et de son étape au moment d’une interruption. Clarifier ce qui peut figurer dans un export de support, en particulier le UUID du build, la plateforme, les transitions et les motifs normalisés. Le contenu des notes et les secrets restent hors de l’export.

**Acceptation.** Partir d’un rapport contrôlé produit par un artefact empaqueté, retrouver ses symboles via le UUID correspondant et identifier la fonction dans une pile. Vérifier que le diagnostic corrèle également l’état du worker et la dernière transition persistée, avec des données synthétiques.

**Code.** [Profil de production](../../Cargo.toml) · [Recette de build](../../justfile) · [Journal moteur](../../crates/vk-engine/src/lib.rs).

## 10. VK-08 — OCR long, pauses et lisibilité de l’attente

L’OCR PDF travaille page par page, avec des bornes de pages et de temps. Le moteur dispose d’une seconde voie coopérative seulement si le régime autorise au moins deux jobs concurrents. Un job OCR long peut donc occuper une voie pendant qu’un autre traitement attend. L’accueil distingue désormais actifs, en file et pauses ciblées, et utilise les compteurs globaux lorsque le statut est disponible. L’ancien écart entre les 300 jobs visibles et les compteurs totaux ne suffit plus à qualifier l’interface actuelle.

Pour auditer ce qui reste, distinguer la pause globale, la pause d’un fournisseur, la pause d’une source, le régime thermique, l’attente d’un outil et l’occupation réelle de la capacité. Séparer aussi l’estimation de tokens du délai d’attente d’une conversion locale. Les chiffres historiques liés à l’ancien estimateur ne constituent pas une mesure du build actuel.

**Acceptation.** Mesurer le délai avant le premier job court avec plusieurs PDF OCR et des Markdown. Rejouer sous différents régimes et valider à l’écran la raison de chaque blocage et l’action disponible. Couvrir un fournisseur qui tombe, une source mise en pause et un outil absent. Enregistrer durée, état, et achèvement des étapes gratuites.

**Code.** [Boucle OCR](../../crates/vk-engine/src/ocr.rs) · [Concurrence et thermique](../../crates/vk-engine/src/vk_watch_handle.rs) · [Accueil](../../app/ui/src/features/dashboard/Dashboard.tsx).

## 11. VK-09 — Destination des préférences lors de la capture de session

Sur `HEAD`, la capture ouvre un coffre séparé pour les préférences si son identifiant diffère de celui du coffre de mémoire. En cas d’identifiant identique, la branche donne `None` au planificateur. Le diff local réemploie le coffre de mémoire dans ce cas, tout en préservant `None` si la destination des préférences est absente. La lecture établit cet écart de comportement. L’issue réelle sur l’app installée et les chemins de planification restent à confirmer par la régression dédiée.

**Acceptation.** Rejouer la même capture dans trois profils isolés : destination absente, destination distincte et destination commune. Vérifier quelles notes sont planifiées et écrites, et qu’un rejeu ne duplique pas une préférence. Contrôler les écritures autorisées avant d’utiliser un coffre réel.

**Code.** [Préparation du plan de capture](../../crates/vk-engine/src/capture.rs) · [Tests de capture](../../crates/vk-engine/src/tests/capture.rs).

## 12. VK-10 — L’état « annulé » peut masquer des conflits encore ouverts

`revert_entries` traite les écritures individuellement. Les restaurations réussies sont marquées et resynchronisées avec l’index. Un écart d’empreinte est collecté dans la liste des conflits, afin de préserver une édition externe. `undo_job` passe ensuite le job à `Cancelled` dès qu’une écriture a été annulée **ou** que la liste des conflits est vide. Un succès et un conflit suffisent ainsi à classer un job entier comme annulé. Le raccourci de retour arrière affiché après approbation dans la revue extrait uniquement le nombre d’écritures annulées du retour IPC et omet les conflits.

**Effet attendu à vérifier.** Après l’annulation d’un job multi-fichiers dont une note a été modifiée dans Obsidian, l’utilisateur peut voir un compteur d’annulation et un état global terminal alors qu’une modification du job reste présente. Une erreur autre qu’un conflit peut aussi interrompre la boucle après des restaurations déjà validées.

**Acceptation.** Appliquer un plan de trois notes dans un coffre synthétique, modifier la deuxième hors de Vault Keeper, puis lancer l’annulation. Le bilan doit identifier les notes restaurées, la note protégée et l’action possible. Vérifier le même résultat depuis la revue et l’historique. Injecter aussi une erreur opérationnelle après la première restauration et vérifier que le bilan partiel reste consultable après redémarrage.

**Code.** [Boucle d’annulation et état global](../../crates/vk-engine/src/lib.rs) · [Action d’annulation dans la revue](../../app/ui/src/features/review/Review.tsx).

## 13. VK-11 — L’annulation d’un déplacement peut laisser les deux copies

Pour annuler un déplacement, `revert_unlocked` vérifie l’empreinte de la destination et l’absence de la source, recrée la source, puis ignore le résultat de la suppression de la destination. Si cette dernière opération échoue, l’appel renvoie un succès. Le moteur marque alors l’entrée comme annulée et synchronise la recherche sur cette base. La même fonction traite toute erreur de lecture de la destination comme une absence du fichier via `fs::read(...).ok()`, ce qui peut également valider une annulation sans avoir constaté l’état du fichier. Il s’agit du chemin d’undo explicite, distinct du rollback d’une écriture interrompue.

**Acceptation.** Simuler séparément une destination absente, une lecture refusée et un retrait qui échoue après recréation de la source. Vérifier les deux chemins sur disque, l’état de l’entrée d’annulation et les résultats de recherche. Un second essai doit réconcilier un état intermédiaire sans écraser les éventuelles éditions externes.

**Code.** [Annulation dans le coffre](../../crates/vk-vault/src/lib.rs#L575) · [Marquage et synchronisation](../../crates/vk-engine/src/lib.rs#L1057).

## 14. VK-12 — Un parcours incomplet peut supprimer des entrées de recherche valides

`Vault::iter_notes` renvoie une simple liste. Un `read_dir` qui échoue saute le répertoire et `flatten()` écarte les entrées en erreur. Une erreur sur le type d’une entrée la fait également disparaître du parcours. Le moteur construit ensuite la liste `keep` à partir de ce qu’il a trouvé, puis `remove_missing` retire toute entrée indexée absente de cette liste. Le moteur protège déjà l’index quand le coffre entier est détecté comme indisponible avant le parcours. La distinction se perd lorsque la racine reste visible mais qu’un sous-dossier ne peut être énuméré.

**Effet attendu à vérifier.** La recherche peut perdre des résultats pour un sous-dossier temporairement inaccessible, y compris si les notes restent physiquement présentes. Le retour numérique de la réindexation additionne les entrées modifiées et retirées, ce qui ne permet pas de reconnaître ce cas à lui seul.

**Acceptation.** Indexer un coffre synthétique puis rendre un sous-dossier temporairement non énumérable. Confirmer que le scénario déclenche bien une erreur de parcours sur le compte de test. Vérifier que les résultats déjà indexés sont conservés avec un signal de fraîcheur dégradée. Rétablir l’accès, supprimer réellement une note et vérifier que la réconciliation complète retire uniquement cette entrée. Ajouter un scénario où le coffre change de racine en cours de réindexation.

**Code.** [Énumération disque](../../crates/vk-vault/src/lib.rs#L625) · [Construction de la liste de conservation](../../crates/vk-engine/src/search.rs#L67) · [Suppression des entrées absentes](../../crates/vk-queue/src/search.rs#L158).

## 15. VK-13 — Le message de sauvegarde expose le résultat avec un niveau de succès

Le moteur distingue commit, absence de dépôt, absence de changement et erreur par coffre dans `VaultBackup`. L’IPC transforme chaque rapport en chaîne de caractères. L’écran Coffres affiche toute promesse résolue avec le niveau `"ok"`, y compris un rapport qui commence par `✗` ou indique qu’il n’y a pas de dépôt. La branche d’erreur visuelle couvre uniquement le rejet de la commande. Le commit `64d80f9` rend bien le texte du résultat réel. L’écart restant porte sur la perte du statut structuré et le signal visuel.

**Acceptation.** Tester la création d’un commit, un dépôt sans changement, un coffre sans dépôt et un échec Git injecté sur des dépôts temporaires. Chaque résultat doit porter le niveau correct, indiquer si un nouveau commit existe et présenter un motif exploitable en cas d’échec. La sauvegarde desktop garde son contrat local.

**Code.** [Rapport moteur](../../crates/vk-engine/src/backup.rs#L29) · [Conversion en texte par IPC](../../app/src-tauri/src/lib.rs#L411) · [Notification de l’écran Coffres](../../app/ui/src/features/vaults/Vaults.tsx#L178).

## 16. VK-14 — Le profil peut être sauvegardé alors que ses sources ne sont pas activées

Les commandes de sauvegarde du profil appellent `set_profile` avant `restart_daemon`. À ce stade, le TOML a été enregistré et le profil chargé par le moteur a changé. Si le nouveau dispositif de surveillance échoue à démarrer, `reload_watchers` conserve l’ancien et la commande renvoie une erreur. Les actions d’ajout, de retrait et de renommage de coffre suivent également cette séquence. Le statut expose l’erreur du démon, mais le retour de la commande ne distingue pas la persistance du profil de l’activation effective. Ce problème de cohérence est distinct du coût de rescan de VK-04.

**Acceptation.** Injecter un échec lors de l’installation d’un watcher après sauvegarde. Comparer le TOML relu, le profil moteur, les sources actives et le message affiché. Définir un contrat qui rend l’état partiel explicite ou garantit un retour à l’ancien état. Rejouer après correction de la configuration et après redémarrage.

**Code.** [Commandes de profil et de coffres](../../app/src-tauri/src/lib.rs#L266) · [Persistance du profil](../../crates/vk-engine/src/lib.rs#L255) · [Remplacement des watchers](../../crates/vk-engine/src/vk_watch_handle.rs#L53).

## 17. VK-15 — Le renommage ne dispose pas d’un protocole de reprise entre SQLite et le profil

`Engine::rename_vault` prépare un profil renommé, met SQLite à jour, puis enregistre le profil. Si la seconde opération renvoie une erreur, le moteur tente de renommer la base en sens inverse et ignore le résultat de ce retour arrière. Une interruption après la mise à jour SQLite et avant la sauvegarde du profil peut laisser la base référencer le nouvel identifiant tandis que l’ancien est encore configuré. Ce scénario reste à provoquer dans un environnement isolé. Le code confirme la fenêtre entre les deux mutations.

**Acceptation.** Sur un coffre de test avec historique, index et jobs en attente, interrompre le renommage entre les deux étapes. Vérifier qu’au redémarrage un seul identifiant est retenu sur tous les supports concernés, que l’historique reste consultable et que l’undo vise toujours le bon coffre. Injecter aussi un échec de sauvegarde du profil puis un échec du rollback et vérifier la remontée des deux états.

**Code.** [Ordre des opérations et rollback](../../crates/vk-engine/src/lib.rs#L380) · [Commande Tauri](../../app/src-tauri/src/lib.rs#L318).

## 18. VK-16 — L’approbation en lot ne rend pas compte des résultats partiels

La revue relit chaque instantané puis approuve séquentiellement les plans au-dessus du seuil avec leur révision. Ce contrôle protège déjà contre une approbation périmée. Une erreur de lecture d’instantané est toutefois convertie en `null` et comptée comme un plan ignoré. Une erreur d’approbation sort de la boucle entière. Le `catch` affiche cette erreur sans les compteurs d’application ou d’ignorance et sans le rafraîchissement explicite de la branche de succès. Les écritures des plans précédemment approuvés peuvent déjà être persistées.

**Acceptation.** Placer trois plans en revue, modifier le deuxième après lecture de sa révision et lancer la sélection par confiance. Le bilan doit identifier le premier plan appliqué, le conflit sur le deuxième et ce qu’il advient du troisième selon la stratégie retenue. Tester aussi séparément un instantané indisponible et une confiance sous le seuil.

**Code.** [Approbation par lot](../../app/ui/src/features/review/Review.tsx#L169) · [Prise d’une approbation avec révision](../../crates/vk-queue/src/lib.rs#L462).

## 19. VK-17 — L’historique peut mélanger l’écriture du job et l’état courant de la note

`history_diff` lit le fichier présent sur disque comme côté « après » et signale via `changed_since` que son empreinte diffère de celle du journal. Après une édition ou une suppression externe, ce côté reflète donc l’état observé aujourd’hui. Pour les jobs multi-coffres, la liste et la recherche d’une entrée utilisent le chemin relatif comme clé. Si deux entrées du même job ont le même chemin dans deux coffres distincts, l’une est masquée dans la liste et l’ouverture ou le diff ne disposent pas du coffre comme clé de sélection. La fréquence réelle de cette collision reste à mesurer.

**Acceptation.** Tester une note modifiée puis supprimée après application. Définir le niveau de fidélité historique attendu et l’indiquer dans l’interface. Tester aussi un job multi-coffres avec deux chemins relatifs identiques. Chaque ligne doit indiquer son coffre et ouvrir le bon objet, avec le diff et l’état d’annulation correspondants.

**Code.** [Identification, diff et ouverture](../../crates/vk-engine/src/history.rs#L62) · [Écran Historique](../../app/ui/src/features/history/History.tsx).

## 20. VK-18 — Les limites du Cortex affectent le coût et la fidélité de la carte

Le moteur borne les lectures de contenu et le nombre de nœuds, mais énumère d’abord les notes des coffres disponibles. Le plafond de nœuds ne borne donc pas le parcours des répertoires. La résolution des liens utilise ensuite seulement les notes échantillonnées, cherche d’abord un chemin exact et prend la première note indexée par nom simple en cas de repli. Un lien peut ainsi manquer si sa cible est hors échantillon, ou être associé à la première note homonyme retenue par le graphe. Ce résultat décrit la projection de Vault Keeper. La concordance avec le graphe Obsidian reste à mesurer.

**Acceptation.** Mesurer le premier affichage et le suivant sur un petit coffre puis sur un grand corpus, en comptant les entrées parcourues et les notes lues. Tester deux notes de même nom dans des dossiers différents, un lien explicite et un lien hors échantillon. Le graphe doit donner une lecture cohérente des liens confirmés et des limites de l’échantillonnage.

**Code.** [Énumération et résolution des liens](../../crates/vk-engine/src/graph.rs#L159) · [Parcours des notes](../../crates/vk-vault/src/lib.rs#L625).

## 21. VK-19 — Les synthèses longues peuvent perdre leur couverture sans l’indiquer

`split_markdown_chunks` découpe sur les paragraphes. Pour un paragraphe plus long que la limite, il ajoute seulement un préfixe et passe au paragraphe suivant. Le reste est donc abandonné même si des créneaux de découpage restent disponibles. La limite du nombre de morceaux peut aussi laisser une fin de document hors du traitement. En aval, le moteur résume les morceaux en série. Sur une erreur autre qu’une pause, une annulation ou un budget bloqué, il quitte la boucle. S’il dispose déjà d’un résumé, il renvoie ces résumés partiels sous un en-tête qui indique le nombre total de parties calculées. S’il n’en dispose d’aucun, il utilise un préfixe du texte. Les deux chemins peuvent continuer avec une couverture réduite.

**Acceptation.** Suivre des marqueurs distincts au début, au milieu et à la fin d’un paragraphe long, puis au-delà de la limite de morceaux. Avec un fournisseur simulé, faire échouer le résumé du deuxième morceau et vérifier que le moteur expose les passages pris en compte et le motif d’arrêt. Définir quels cas peuvent produire une note avec avertissement et lesquels exigent une revue ou un nouvel essai. Comptabiliser l’usage des morceaux déjà traités.

**Code.** [Boucle de synthèse](../../crates/vk-engine/src/actions.rs#L192) · [Découpage](../../crates/vk-engine/src/actions.rs#L227).

## 22. VK-20 — Le curseur de capture mesure une lecture, sans suivre son aboutissement

La capture lit un curseur de lignes par identifiant de session. Elle le remet à zéro uniquement quand le fichier contient moins de lignes que la valeur enregistrée. Un fichier remplacé par un transcript de même longueur ou plus long peut donc être interprété comme la continuation du précédent. L’empreinte de déduplication utilise l’identifiant de session et les bornes de lignes. Elle ne contient pas une empreinte des passages lus. Enfin, la capture avance le curseur après la mise en file, avant le traitement LLM et l’écriture. Un job en échec reste récupérable selon les règles de la file, mais le prochain hook ne recapture pas automatiquement ses lignes.

**Acceptation.** Tester l’ajout normal et la dernière ligne incomplète, puis remplacer un transcript par un fichier de longueur égale avec des tours différents. Simuler aussi un échec du job avant application après que le curseur a avancé. Le résultat doit distinguer contenu lu, contenu mis en file et contenu effectivement conservé. Préciser le chemin de récupération et vérifier qu’un rejeu normal ne duplique pas les notes.

**Code.** [Curseur et identité de capture](../../crates/vk-engine/src/capture.rs#L124) · [Mise en file et avance du curseur](../../crates/vk-engine/src/capture.rs#L169).

## 23. VK-21 — Le périmètre du budget cloud change quand le profil change

Pour le plafond mensuel global, le moteur transmet les identifiants des fournisseurs cloud présents dans le profil courant. SQLite additionne les dépenses du mois pour ces identifiants, ainsi que les réservations cloud actives. Les dépenses historiques du fournisseur retiré ou renommé cessent de figurer dans cette somme une fois qu’aucune réservation correspondante ne les compense. Les lignes historiques restent présentes. Le problème concerne l’admission des nouveaux appels face à un plafond présenté comme global, et peut aussi concerner un identifiant dont le type passe de cloud à local.

**Acceptation.** Simuler une dépense cloud proche du plafond, retirer ou renommer le fournisseur, puis tenter une nouvelle demande sur un autre fournisseur. Vérifier la stabilité du total sur le même mois et le renouvellement au changement de mois. Définir la provenance et le traitement des lignes historiques existantes avant de changer le schéma.

**Code.** [Liste construite depuis le profil courant](../../crates/vk-engine/src/budget.rs#L25) · [Agrégation mensuelle et admission](../../crates/vk-queue/src/budget.rs#L70).

## 24. VK-22 — L’usage LLM peut être enregistré séparément du résultat exploitable

Après une réponse réussie, `call_budgeted` règle la réservation et insère l’usage global dans une transaction. Il émet ensuite l’événement d’usage, puis lit et écrit séparément l’artefact d’usage du job. Une erreur à ce dernier stade peut renvoyer un échec au pipeline après réception de la réponse et enregistrement de l’usage global. L’appelant ne reçoit alors pas la réponse comme résultat réussi. Une nouvelle exécution de l’étape peut rappeler le fournisseur. En cas d’arrêt avant le règlement de la réservation, le coût fournisseur réel peut aussi rester inconnu localement jusqu’à expiration de la réservation. Ces cas ont des conséquences différentes et demanderont des tests ciblés.

**Acceptation.** Injecter un défaut de persistance entre réponse simulée, enregistrement de l’usage et sauvegarde des artefacts du job. Vérifier le nombre d’appels, les réservations, l’état du job, la visibilité de l’usage et la décision de reprise. Simuler aussi une fermeture après envoi avant réponse. Le bilan doit distinguer le coût enregistré du résultat récupérable et d’une exécution fournisseur incertaine.

**Code.** [Traitement après réponse](../../crates/vk-engine/src/budget.rs#L61) · [Transaction de règlement](../../crates/vk-queue/src/budget.rs#L107).

## 25. VK-23 — Une source peut avoir un scan incomplet alors que sa surveillance paraît active

Le parcours initial saute les répertoires non énumérables et les entrées en erreur, puis ne rend aucun bilan au-delà des événements transmis. En surveillance continue, le callback de debounce traite seulement `Ok(events)`. Les erreurs du backend de surveillance ne remontent donc pas à la boucle du moteur par cette voie. Le rescan sur saturation du canal existe, mais il dépend de l’arrivée d’événements que le canal ne peut pas accepter. Une erreur du backend qui ne produit aucun événement ne prend pas ce chemin. VK-04 concerne l’installation du watcher, tandis que ce constat concerne sa santé après installation et la complétude du scan.

**Acceptation.** Provoquer une erreur de parcours sur un sous-dossier, puis une erreur de surveillance après démarrage. Vérifier le signal visible pour la source, la distinction entre dossier vide et scan partiel, et le rattrapage des fichiers après rétablissement de l’accès. Contrôler la déduplication pendant ce rattrapage.

**Code.** [Parcours et callback](../../crates/vk-watch/src/lib.rs#L101) · [Déclencheur du rescan](../../crates/vk-engine/src/vk_watch_handle.rs#L91).

## 26. VK-24 — Le périmètre des pauses ne couvre pas explicitement les embeddings

La recherche sémantique et la réindexation choisissent un fournisseur Ollama local activé dans le profil et appellent le client d’embeddings directement. Elles ne passent pas par l’admission budgétaire ni par les vérifications de pause et de régime appliquées au pipeline LLM. Le client réseau reste gardé. Cette différence est concrète dans le code, mais le comportement attendu du produit doit être clarifié. Une pause qui concerne seulement l’ingestion pourrait autoriser une recherche interactive. Une pause présentée comme celle du fournisseur ou visant à réduire la charge machine demande un contrat plus précis, notamment pour la réindexation en arrière-plan.

**Acceptation.** Utiliser un faux Ollama et compter les appels d’embedding sur recherche et réindexation avec pause globale, pause fournisseur et régime thermique limitant. Rendre visible le mode actif et vérifier que le plein texte reste disponible selon le contrat choisi. Séparer explicitement l’usage interactif du traitement de fond.

**Code.** [Sélection et appels d’embedding](../../crates/vk-engine/src/search.rs#L50) · [Admission du pipeline](../../crates/vk-engine/src/budget.rs#L10).

## 27. VK-25 — Le polling peut entretenir un état périmé quand l’IPC ralentit

Le store interroge le statut et les jobs en parallèle avec `Promise.all`. Chaque lancement incrémente une génération. Une réponse valable est ignorée si un appel plus récent a démarré entre-temps. La fenêtre active déclenche un appel toutes les cinq secondes sans attendre la fin du précédent. Si les réponses prennent systématiquement plus de cinq secondes, cette combinaison peut écarter chaque résultat d’actualisation. Le canal d’événements met encore à jour certaines données. Le risque porte sur les instantanés de réconciliation et sur les moments où le canal est dégradé. Un rejet de la liste des jobs empêche aussi d’adopter un statut qui aurait répondu correctement lors du même cycle.

**Acceptation.** Simuler des réponses IPC lentes au-delà de l’intervalle pendant plusieurs cycles, une requête qui échoue, puis un retour à la normale. Vérifier qu’une réponse valide finit par mettre à jour l’écran, que les événements récents restent prioritaires et que l’interface distingue données fraîches, anciennes et indisponibles.

**Code.** [Générations et collecte des réponses](../../app/ui/src/store.tsx#L66) · [Intervalle et retour au premier plan](../../app/ui/src/store.tsx#L160).

## 28. VK-26 — La purge peut afficher un état terminal avant la fin des opérations

Le moteur persiste et émet `Cancelled / purgé` avant de prendre le verrou d’écriture, restaurer les notes, traiter l’archive et enregistrer la purge. Une erreur ou une interruption intermédiaire laisse potentiellement ce premier état visible. La file et l’historique s’appuient sur le préfixe `purgé` pour masquer l’action. Une erreur de suppression d’archive peut aussi être retournée dans le rapport alors que les artefacts identifiant son emplacement sont ensuite supprimés.

**Acceptation.** Interrompre la purge après chaque étape sur un coffre de test. Vérifier la distinction entre purge demandée, partielle et terminée, la reprise après redémarrage et la conservation des références tant qu’un nettoyage reste attendu.

**Code.** [Séquence moteur](../../crates/vk-engine/src/lib.rs#L1016) · [État calculé par l’UI](../../app/ui/src/features/queue/purge.ts)

## 29. VK-27 — La copie d’une archive et son référencement sont séparés

Le pipeline écrit le fichier puis persiste séparément le chemin et l’identifiant du coffre. Une interruption entre ces opérations peut laisser une copie sans référence complète. Le rejeu calcule son chemin à partir du mois courant. En cas de redirection vers un autre coffre, le nettoyage de l’ancienne copie intervient après la mise à jour des références et peut échouer sans signal propre. Ce scénario concerne l’archive brute et ses références, indépendamment du journal des notes appliquées.

**Acceptation.** Injecter des interruptions aux frontières disque/SQLite, y compris au changement de mois et sur une redirection. Chaque copie restante doit être attribuable et toute copie dont le retrait a échoué doit rester identifiable.

**Code.** [Écriture et références](../../crates/vk-engine/src/pipeline.rs#L298) · [Redirection](../../crates/vk-engine/src/pipeline.rs#L488)

## 30. VK-28 — La gestion d’archive déduit son identité de raccourcis différents

L’archivage réutilise un chemin existant sans relire son empreinte complète, alors que la purge vérifie bien le SHA-256 avant suppression. Une copie écrasée par une synchronisation externe peut donc être acceptée comme l’original archivé. Le test de partage, lui, compare l’empreinte et le coffre déclaré du job, sans comparer l’emplacement enregistré de l’archive. Deux jobs de même contenu dans le même coffre peuvent avoir des chemins différents, notamment à des mois différents, et le nettoyage peut alors conserver une copie par excès de prudence.

**Acceptation.** Tester un fichier déjà présent avec contenu distinct, deux chemins distincts partageant un SHA-256 et deux jobs référençant le même emplacement. Vérifier à chaque fois le fichier conservé, son empreinte et la référence utilisée par le rapport.

**Code.** [Réutilisation et suppression de l’archive](../../crates/vk-vault/src/lib.rs#L306) · [Critère de partage](../../crates/vk-queue/src/lib.rs#L634)

## 31. VK-29 — Un PDF mixte peut passer sans OCR pour ses pages scannées

L’analyse choisit l’extraction texte et s’arrête dès que le texte global n’est pas vide. Le repli raster/OCR est décidé pour le document entier. Une première page numérique suffit donc à éviter l’OCR des pages image qui suivent. VK-01 concerne la stabilité du parseur. Ici, la conversion peut réussir tout en laissant des pages non couvertes.

**Acceptation.** Construire un PDF synthétique avec une page texte, une page image portant une phrase distinctive et une page blanche. Vérifier la couverture page par page, le comportement sans Tesseract et l’indication des pages non exploitables avant application.

**Code.** [Décision de repli PDF](../../crates/vk-ingest/src/pdf.rs#L103) · [OCR par page](../../crates/vk-engine/src/ocr.rs#L25)

## 32. VK-30 — L’échéance OCR ne couvre pas toute la durée de traitement d’une page

La boucle calcule le temps restant avant rasterisation et le réutilise ensuite pour Tesseract. Elle ne le recalcule pas après le rendu. Le contrôle d’échéance et d’annulation se fait entre les pages et l’appel de rasterisation en mémoire ne reçoit pas de jeton. Une page lente à rendre peut donc dépasser le délai attendu sans être interrompue au même point qu’un sous-processus OCR.

**Acceptation.** Simuler un rendu lent puis une annulation ou une échéance pendant ce rendu. Mesurer la latence d’arrêt et la durée totale, vérifier le temps effectivement attribué à Tesseract et le bilan de couverture si une partie du texte a déjà été obtenue.

**Code.** [Calcul du délai et rendu](../../crates/vk-engine/src/ocr.rs#L40)

## 33. VK-31 — Le profil du bureau et celui de la CLI peuvent diverger

Chaque moteur charge son profil à l’ouverture puis le conserve en mémoire. Les commandes de remplacement enregistrent un profil entier sans comparer sa version avec celle lue sur disque. Un bureau ouvert pendant un changement réalisé par la CLI peut garder l’ancienne configuration. Une sauvegarde issue de ce profil ancien peut écraser les changements CLI. Deux processus qui sauvegardent au même moment partagent également le nom du fichier temporaire. Le verrou interne d’un moteur ne coordonne pas deux instances.

**Acceptation.** Ouvrir deux moteurs de test sur le même profil. Modifier deux paramètres différents depuis chaque instance et tester les écritures successives puis concurrentes. Vérifier l’état du fichier et le profil effectivement actif après relecture. Le produit doit détecter le conflit ou définir une règle de fusion explicite.

**Code.** [Chargement moteur](../../crates/vk-engine/src/lib.rs#L182) · [Sauvegarde temporaire](../../crates/vk-config/src/lib.rs#L591)

## 34. VK-32 — Une sortie réseau peut apparaître en direct sans trace durable

Le puits d’audit reçoit l’enregistrement d’egress, appelle SQLite, ignore son résultat, puis émet l’événement. Une panne de la base peut laisser l’interface afficher l’événement en direct alors que l’historique n’a rien enregistré. La sauvegarde Git distante ignore aussi ce résultat sur son propre chemin. Les garde-fous d’autorisation réseau restent en place. Ce constat porte sur la traçabilité et la réaction à une panne du journal.

**Acceptation.** Avec un fournisseur simulé et sans envoi externe, provoquer une erreur d’enregistrement de l’audit. Vérifier le signal visible, l’état après redémarrage et le comportement défini pour une opération autorisée dont la trace durable est indisponible.

**Code.** [Puits d’audit](../../crates/vk-engine/src/lib.rs#L85) · [Audit de la sauvegarde Git](../../crates/vk-engine/src/backup.rs#L106)

## 35. VK-33 — Une reprise peut réactiver un job qui vient d’être annulé

Les fonctions de reprise énumèrent les jobs en pause ou en attente de budget, puis appellent `set_state` par identifiant. Cette écriture n’exige pas que le job soit encore dans l’état lu. Une annulation concurrente peut donc être écrasée par une remise en file. Le claim atomique protège la prise d’un job en file, mais intervient après cette transition.

**Acceptation.** Orchestrer reprise et annulation sur la même ligne SQLite entre l’énumération et la transition. Vérifier également l’attente de budget, l’absence d’appel modèle après annulation et la cohérence de l’état émis.

**Code.** [Remise en file](../../crates/vk-engine/src/lib.rs#L577) · [Transition inconditionnelle](../../crates/vk-queue/src/lib.rs#L650)

## 36. VK-34 — La reprise des plans dérivés examine une fenêtre réduite

La récupération lit uniquement les mille jobs `Paused` les plus récents, puis cherche les jobs de plan dérivé dans la liste. Une vague de pauses ordinaires peut masquer un plan plus ancien à récupérer. Si le jeu de jobs ne change pas, réouvrir le moteur peut sélectionner à nouveau la même fenêtre. Cela concerne les plans secondaires de capture, et non le claim des jobs gratuits étudié précédemment.

**Acceptation.** Créer un plan dérivé ancien et plus de mille jobs ordinaires en pause. Vérifier que la récupération atteint le plan, distingue artefact présent ou absent et évite de modifier les pauses ordinaires.

**Code.** [Récupération des plans dérivés](../../crates/vk-engine/src/capture.rs#L190) · [Limite SQL](../../crates/vk-queue/src/lib.rs#L323)

## 37. VK-35 — Le jardinage manuel enregistre l’annulation après l’écriture

Le jardinage manuel applique le plan de liens avant d’enregistrer le rapport d’undo. Il applique aussi la configuration du graphe avant d’enregistrer son entrée. Un défaut SQLite entre ces étapes peut rendre l’opération non retraçable alors que l’interface présente ses écritures comme annulables. La lecture puis la fusion de graph.json traitent un contenu illisible ou invalide comme une base vide avant réécriture. La présence d’un fichier invalide mérite un résultat explicite, et sa version originale doit rester récupérable.

**Acceptation.** Injecter une erreur de journal après chacune des deux écritures, puis tester une configuration du graphe invalide et une édition externe entre lecture et écriture. Vérifier absence d’écrasement silencieux, conservation de l’original et reprise de l’undo.

**Code.** [Jardinage manuel](../../crates/vk-engine/src/lib.rs#L1102) · [Fusion du graphe](../../crates/vk-garden/src/lib.rs#L452) · [Écriture du graphe](../../crates/vk-vault/src/lib.rs#L611)

## 38. VK-36 — L’export de besoins anonymise seulement certains champs du profil

Le rapport CUSTOM_NEEDS annonce un profil anonymisé. Son générateur remplace les chemins des coffres et des watchers, puis sérialise le reste du profil. Des identifiants, libellés, URL de fournisseurs ou le chemin du modèle Whisper peuvent donc rester visibles. Le besoin saisi est aussi incorporé au document. Le trousseau est indépendant de cette sérialisation. Ce constat concerne les données de configuration identifiantes et la promesse de l’export.

**Acceptation.** Utiliser des données fictives reconnaissables dans tous les champs de profil et dans le besoin. Inspecter le Markdown et le prompt copiables. Définir les champs indispensables au diagnostic et montrer ceux qui seront partagés avant toute copie externe.

**Code.** [Générateur de rapport](../../crates/vk-onboarding/src/lib.rs#L362) · [Options du profil](../../crates/vk-config/src/lib.rs#L507)

## 39. VK-37 — L’état des clés peut rester faux après un incident du trousseau

La lecture du trousseau distingue une entrée absente d’une erreur dans `reveal_for_provider`. `has` transforme ensuite les deux en `false`. Le moteur met ce booléen en cache par fournisseur. En cas d’indisponibilité transitoire, le statut peut continuer à annoncer une clé absente après rétablissement. La persistance de la valeur dépend des chemins d’invalidation internes. Une modification faite depuis un autre processus soulève le même problème de fraîcheur.

**Acceptation.** Simuler une absence réelle, une erreur temporaire puis un trousseau opérationnel. Vérifier le diagnostic et sa mise à jour sans redémarrage, sans exposer la valeur de la clé. Tester aussi une modification réalisée depuis une seconde instance.

**Code.** [Résultat de lecture du trousseau](../../crates/vk-secrets/src/lib.rs#L91) · [Cache moteur](../../crates/vk-engine/src/lib.rs#L321).

## 40. VK-38 — La reprise thermique dépend d’un événement unique

Lors d’une sortie de pause thermique, le gouverneur mémorise son nouvel état et émet `SystemChanged`, puis le moteur tente de remettre les jobs concernés en file. Si la mutation SQLite échoue, l’échantillonnage journalise l’erreur. Quand le régime reste ensuite stable, les échantillons suivants n’exécutent plus cette branche. Les jobs peuvent donc rester en pause jusqu’à un autre mécanisme de reprise alors que l’état machine a déjà changé.

**Acceptation.** Simuler une sortie de pause puis un défaut SQLite transitoire précisément à la remise en file. Après rétablissement de la base avec une température stable, vérifier la réconciliation automatique des jobs et la conservation des pauses encore justifiées.

**Code.** [Mise à jour du régime](../../crates/vk-engine/src/thermal.rs#L73) · [Remise en file après l’événement](../../crates/vk-engine/src/thermal.rs#L163).

## 41. VK-39 — Le profil accepte certaines destinations que le routage refusera

La validation compile les regex et contrôle le coffre et le dossier pour une action `route`. Elle ne fait pas le même contrôle pour un coffre explicite dans une action `inbox` ou `archive_only`. Le routeur construit ces décisions en reprenant la destination saisie. Le pipeline vérifie ensuite l’existence du coffre et renvoie une erreur si celui-ci est inconnu. Une configuration peut ainsi être enregistrée, puis échouer au premier document correspondant. La vérification de syntaxe des règles existait déjà. L’écart concerne la validation des références selon le type d’action.

**Acceptation.** Tester les quatre actions du routeur avec destination présente, implicite ou inconnue selon leur contrat. Une destination explicite invalide doit être signalée avant sauvegarde, avec la règle concernée. Vérifier également l’import et les profils hérités.

**Code.** [Validation du profil](../../crates/vk-config/src/lib.rs#L767) · [Construction de la décision](../../crates/vk-route/src/lib.rs#L73) · [Résolution dans le pipeline](../../crates/vk-engine/src/pipeline.rs#L473).

## 42. VK-40 — Un profil invalide peut empêcher l’accès à l’écran de récupération

`Engine::open` charge le profil existant avant de construire le moteur. Une erreur de lecture ou de parsing remonte à la fonction de configuration Tauri, dont la version verrouillée transforme un échec en panique au démarrage. Même avec la stratégie `unwind`, cette erreur sort du parcours normal. L’écran de l’application qui signale les erreurs d’actualisation dépend d’un lancement déjà suffisamment avancé pour recevoir les appels IPC. Ce cas est distinct du crash PDF, où le moteur est ouvert et où le worker interrompt l’application plus tard.

**Acceptation.** Lancer un bundle de test avec un profil TOML illisible, puis avec un profil syntaxiquement valide mais refusé à l’ouverture. Fournir un diagnostic accessible et une voie de correction qui conserve le fichier d’origine. Vérifier de nouveau l’ouverture après réparation. Exercer séparément l’échec d’ouverture de la base pour décider quelles erreurs relèvent du même parcours.

**Code.** [Ouverture du moteur](../../crates/vk-engine/src/lib.rs#L182) · [Initialisation Tauri](../../app/src-tauri/src/lib.rs#L579) · [Écran d’erreur côté interface](../../app/ui/src/App.tsx#L349).

## 43. VK-41 — La déduplication compare le contenu sans comparer toute l’intention

L’insertion cherche d’abord un job non annulé de même SHA-256 et de coffre compatible. Une soumission miroir ajoute un contrôle sur le chemin. Les autres soumissions ne comparent ni la source ni le pipeline, puis réutilisent l’ancien job avant d’insérer les nouveaux artefacts. Deux watchers ciblant le même coffre avec des pipelines différents peuvent donc ne produire qu’un job pour des octets identiques. Ce chevauchement peut être voulu pour un rescan, mais il devient ambigu lorsque le second dépôt demande un traitement différent.

**Acceptation.** Envoyer deux fois les mêmes octets via une seule source, puis via deux sources aux pipelines distincts avec le même coffre cible. Vérifier le pipeline et le motif présentés pour les deux dépôts. Définir quels cas représentent un doublon et lesquels doivent rester indépendants ou exiger une action explicite.

**Code.** [Résolution du pipeline à la soumission](../../crates/vk-engine/src/lib.rs#L426) · [Déduplication dans la transaction](../../crates/vk-queue/src/lib.rs#L300).

## 44. VK-42 — Les jobs moins prioritaires peuvent attendre sous charge soutenue

La file sélectionne d’abord la plus haute priorité et départage ensuite par date de création. Le même ordre s’applique aux étapes gratuites pendant la pause globale. Tant qu’un job plus prioritaire est disponible à chaque prise, un job ordinaire déjà admissible ne progresse pas. C’est une conséquence de l’ordre choisi. Aucun blocage de ce type n’a été mesuré sur l’application installée. Le défaut historique de fenêtre de recherche reste distinct et n’est pas requis pour ce scénario.

**Acceptation.** Maintenir une arrivée de jobs hautement prioritaires pendant qu’un job ordinaire attend, en mode normal puis pendant la pause globale pour les étapes gratuites. Mesurer l’attente maximale et définir si le produit veut garantir un tour aux jobs ordinaires ou afficher explicitement leur attente liée à la priorité.

**Code.** [Ordonnancement normal](../../crates/vk-queue/src/lib.rs#L400) · [Ordonnancement des étapes gratuites](../../crates/vk-queue/src/lib.rs#L438).

## 45. Réconciliation avec les audits de novembre

| Constat historique | État relevé sur la base de cet audit |
|---|---|
| Prise de job non atomique et ancien worker encore actif lors d’un rechargement | Claim atomique présent. Le rechargement remplace les watchers et ne redémarre pas les workers en cours. Les interruptions restent à traiter dans VK-02 et VK-03. |
| Étapes gratuites bloquées par la fenêtre des jobs récents | Requête dédiée aux étapes gratuites présente. Garder la régression, notamment pendant une pause globale. |
| Absence de signal lorsque le démon ne démarre pas | L’erreur est stockée et exposée dans le statut. Le couplage initial et la surveillance des boucles d’exécution restent ouverts. |
| Tous les bruts conservés après traitement | Nettoyage introduit pour plusieurs états terminaux, avec exception d’outil manquant. Les volumes actuels restent à mesurer. |
| Reprise de l’écriture susceptible de rejouer aveuglément une application | Le moteur traite les écritures pendantes sous verrou avant la récupération de la file. Tester les points d’interruption dans le futur lot de reprise. |
| Fournisseur défaillant et file bloquée au premier job | Le rejeu synthétique documente des tentatives bornées et une pause du fournisseur lors d’un refus de connexion. Il ne valide ni un LLM réel, ni l’affichage desktop de tous les cas de blocage. |
| Sauvegarde desktop présentée sans retour adéquat | Le commit `64d80f9` affiche le texte du résultat. Le niveau de notification fait l’objet de VK-13. Le bundle installé reste à vérifier sur ce parcours. |

Références : [audit initial d’ingestion](ingestion-workflow-2026-11.md) · [labo et rejeu synthétique](USAGE-LAB-2026-11.md) · [audit UI et périmètre de la démo](ui-2026-11/README.md).

## 46. Lots à implémenter après l’audit

1. **Rétablir l’ouverture de l’app.** Valider le candidat release selon VK-01. Vérifier le fichier rencontré et le job suivant. Produire un bundle et enregistrer son identité. Garder l’installation réelle et le rejeu dans un profil de test comme étapes de validation distinctes.
2. **Empêcher qu’un seul job immobilise la file.** Traiter VK-02 et VK-03 avec des scénarios d’interruption et de panne. Vérifier en priorité la reprise des écritures, l’annulation concurrente et l’accès à l’interface après un échec.
3. **Rendre les opérations quotidiennes explicables.** Traiter VK-04, VK-05 et VK-07. Exercices attendus : dossier indisponible, gros dépôt mixte et rapport de crash contrôlé. Fixer les résultats visibles avant de modifier les API et les écrans.
4. **Mesurer la charge et vérifier les configurations limites.** Établir les mesures de stockage et de latence de VK-06 et VK-08. Vérifier le cas de capture VK-09 dans un profil isolé et décider de son intégration indépendamment du correctif PDF.
5. **Fiabiliser les opérations qui engagent des écritures.** Traiter VK-10, VK-11 et VK-15 avec des interruptions contrôlées. Vérifier ensemble les fichiers, la base, le profil, l’index et le journal d’annulation. Traiter le bilan d’approbation par lot avec VK-16 et l’identification des écritures historiques avec VK-17.
6. **Rendre les résultats et données dérivées fiables.** Valider les rapports de sauvegarde (VK-13), l’état d’activation des sources (VK-14), la réindexation dégradée (VK-12) et les limites du graphe (VK-18).
7. **Garantir la couverture des sources et des documents.** Tester séparément les passages longs (VK-19), le curseur de capture (VK-20) et le rattrapage d’une erreur de surveillance (VK-23).
8. **Fiabiliser la comptabilité et expliciter les contrôles du modèle.** Couvrir les changements de fournisseurs et les interruptions après réponse (VK-21, VK-22), puis décider du périmètre applicable aux embeddings (VK-24). Tester la réconciliation UI sous IPC lent (VK-25) indépendamment du comportement du modèle.
9. **Réconcilier le cycle de vie des archives.** Couvrir les états intermédiaires de la purge, les copies résiduelles et l’identification exacte d’une archive (VK-26 à VK-28).
10. **Vérifier les limites de conversion et d’exploitation.** Mesurer la couverture des PDF mixtes et l’échéance OCR (VK-29, VK-30). Valider la concurrence bureau/CLI et la trace d’egress sous panne d’écriture (VK-31, VK-32).
11. **Sécuriser les actions qui traversent plusieurs états.** Exercer l’annulation concurrente, la reprise des plans dérivés et le journal du jardinage (VK-33 à VK-35). Vérifier séparément le contenu de l’export de besoins (VK-36).
12. **Réconcilier l’état après le retour d’une dépendance.** Tester le rétablissement du trousseau et la remise en file après reprise thermique (VK-37, VK-38).
13. **Valider les destinations avant l’ingestion.** Tester les règles de routage à la sauvegarde, à l’import et lors de la reprise d’un profil existant (VK-39).
14. **Valider le démarrage dégradé et les règles de file.** Tester un profil invalide, les intentions concurrentes sur un contenu identique et l’attente sous priorité soutenue (VK-40 à VK-42).
15. **Préserver les écritures et les décisions de revue.** Couvrir les encodages existants et la révision envoyée en Inbox (VK-43, VK-60). Dans le même lot, vérifier les rubriques Markdown et le typage YAML (VK-44, VK-45).
16. **Garantir l’issue du routage et des sauvegardes.** Exercer les règles qui se recouvrent, les destinations imposées et les erreurs Git intermédiaires (VK-46, VK-47).
17. **Fiabiliser les appels modèles et les agents.** Couvrir la réutilisation des clés, les plafonds et le repli après annulation. Valider le statut et le format des sorties d’agents avant leur consommation (VK-48 à VK-52, VK-54 et VK-55).
18. **Vérifier le cycle des données dérivées et le démarrage.** Couvrir les ouvertures SQLite concurrentes, les récapitulatifs et les hooks de capture, la reprise d’indexation et les recherches filtrées (VK-53, VK-56 à VK-59, VK-61 et VK-62).
19. **Valider la distribution.** Contrôler les versions des paquets et tester le remplacement d’une installation sur les trois systèmes pris en charge (VK-63 et VK-64).
20. **Vérifier la reprise des écritures et des décisions.** Interrompre la remise en revue d’un plan, rejouer une annulation et vérifier les références après renommage. Exercer aussi les plans redirigés vers Inbox (VK-65, VK-67 à VK-69 et VK-75).
21. **Réconcilier la file lors d’une pause, d’une relance et d’un changement de surveillance.** Couvrir les changements de propriétaire, la fin de l’ancien worker et la révision de la source, ainsi que l’accès aux jobs anciens depuis l’interface (VK-66, VK-70 à VK-72 et VK-74).
22. **Vérifier les choix d’installation et de configuration.** Rejouer les changements de branche du questionnaire, la sélection de plusieurs formats et la détection différée d’un fournisseur (VK-73, VK-79 et VK-80).
23. **Vérifier l’identité des fiches de cours et des résultats de recherche.** Exercer les noms voisins, le changement de provenance des embeddings et la correspondance par dossier (VK-76 à VK-78).

Lors de chaque lot, conserver la révision du dépôt, le type de build, l’identité du bundle, le scénario, le code de sortie et les états avant/après. Rejouer les tests documentés dans le [justfile](../../justfile) et rapporter séparément les résultats des tests moteur, des tests UI, du build et du lancement du paquet.

## 47. Matrice de validation transversale

| Cas | Frontière à perturber | Ce que le résultat doit permettre de vérifier | Sujets |
|---|---|---|---|
| Erreur pendant une écriture | Disque, puis enregistrement du résultat en base | Relation entre fichiers réellement présents, retour UI et état durable du job | VK-02, VK-03, VK-10, VK-11, VK-16 |
| Coffre partiellement accessible | Énumération d’un sous-dossier | Conservation des résultats connus et visibilité du scan incomplet | VK-12, VK-18 |
| Configuration appliquée en plusieurs étapes | Profil, SQLite, surveillance | État persistant après chaque échec et résultat après une nouvelle ouverture | VK-04, VK-14, VK-15 |
| Rapport de réussite avec issue dégradée | IPC, notification, état de la file | Le libellé et le niveau reflètent le résultat réel et les éléments restants | VK-05, VK-10, VK-13, VK-16 |
| Divergence entre état courant et historique | Édition externe, suppression et chemins relatifs identiques | Provenance de chaque fichier, fraîcheur du diff et comportement de l’annulation | VK-10, VK-11, VK-17 |
| Couverture d’un contenu traité par morceaux | Paragraphe long, erreur à mi-synthèse ou remplacement d’un transcript | Passage conservé, passage omis et action de récupération | VK-19, VK-20 |
| Appel modèle interrompu ou fournisseur remplacé | Usage SQLite, profil, résultat transitoire et contrôles d’appels | Budget restant stable, appels réellement effectués et comportement de reprise | VK-21, VK-22, VK-24 |
| État qui paraît stable pendant une panne partielle | Backend de surveillance ou requêtes IPC plus lentes que le polling | Fraîcheur de l’état, signal d’erreur et rattrapage | VK-23, VK-25 |
| Cycle d’une archive et d’une purge | Disque, références SQLite puis état terminal | Concordance entre copies présentes, références de job et nettoyage réellement effectué | VK-26, VK-27, VK-28 |
| Traitement PDF partiel ou trop lent | Extraction par page, rasterisation et outil OCR | Couverture réelle, latence d’arrêt et signal donné à l’utilisateur | VK-29, VK-30 |
| État durable partagé entre composants | Sauvegarde de profil concurrente ou journal d’audit indisponible | Cohérence après réouverture et signal des mutations non persistées | VK-31, VK-32 |
| Reprise et opérations manuelles concurrentes | Annulation pendant une remise en file, file profonde ou faute SQLite | État terminal préservé, couverture de la récupération et undo durable | VK-33, VK-34, VK-35 |
| Support et partage de profil | Export de besoins avec paramètres identifiants simulés | Contrôle du contenu copié et distinction avec le trousseau | VK-36 |
| Retour à la normale après une panne transitoire | Trousseau indisponible ou SQLite en échec lors de la reprise thermique | Actualité du statut et traitement des jobs restés bloqués | VK-37, VK-38 |
| Démarrage dégradé et pression sur la file | Profil illisible, contenus identiques ou arrivée prioritaire continue | Accès à la récupération, traitement attendu et délai d’attente | VK-40, VK-41, VK-42 |
| Écriture de note et revue d’un plan modifié | Encodage disque, rubriques, frontmatter et révision IPC | Conservation des octets, propriétés lisibles et accord sur la révision affichée | VK-43 à VK-45, VK-60 |
| Règles recouvrantes et sauvegarde dégradée | Préfiltrage de l’ingestion et codes de sortie Git | Destination effective et résultat fidèle de la sauvegarde | VK-46, VK-47 |
| Changement ou incident de fournisseur | Liaison clé-origine, estimation, télémétrie et annulation | Appels attendus et comptabilité cohérente | VK-48 à VK-52 |
| Ouverture de base et sortie d’agent | Version SQLite, verrou de migration, statut et JSON | Base préservée et résultat d’agent complet | VK-53 à VK-55 |
| Captures successives et événements de hook | Checkpoints, formats de transcript et diagnostic local | Couverture du récapitulatif et visibilité des échecs | VK-56, VK-61, VK-62 |
| Index et recherche affichée | Scan initial, jardinage, périmètre de requête et réponses hors ordre | Couverture de l’index et résultats propres à la requête | VK-57 à VK-59 |
| Installation puis remplacement du paquet | Version du tag et métadonnées des installateurs | Version effective et conservation du profil et de la base | VK-63, VK-64 |
| Conflit de plan et redémarrage | Recalcul du plan, révocation de l’approbation et retour en revue | Aucune application avant revue de la nouvelle révision | VK-65 |
| Annulation et renommage d’un coffre | Racine indisponible, restauration avant marquage, identifiants sérialisés | Journal durable et restauration dans le bon coffre après réouverture | VK-67 à VK-69 |
| Continuité du traitement | Fin du worker précédent, marqueur UTC, acquisition du démon | Un seul propriétaire et reprise des jobs admissibles ou abandonnés | VK-66, VK-71, VK-74 |
| Configuration de sources et questionnaire | Révision du watcher, branche abandonnée, choix multiples et détection tardive | Destination d’origine respectée et profil conforme aux choix finaux | VK-70, VK-73, VK-79, VK-80 |
| Accès aux actions de la File et de la Revue | Plus de 300 jobs récents autour d’un ancien job encore actif | Un job compté reste accessible et actionnable | VK-72 |
| Écriture en Inbox et mise à jour des cours | Destinations internes d’un plan et stabilité des noms des fiches | Liens valides et fiche propre à chaque support | VK-75, VK-76 |
| Filtrage et classement de recherche | Origine du modèle d’embedding et limites des segments de dossier | Vecteurs comparables et portée exacte du filtre | VK-77, VK-78 |

Les constats VK-10 à VK-64 proviennent de la lecture du code et des contrats entre couches. La matrice prépare leur validation en environnement isolé. Elle ne constitue pas un relevé de tests exécutés sur le bundle installé.

## 48. Complément d’audit du 1er décembre 2026

| Composant examiné | Constats |
|---|---|
| Écriture des coffres | VK-43 · Voir aussi VK-02, VK-10, VK-11, VK-16, VK-35 |
| Rendu Markdown et YAML | VK-44, VK-45 |
| Sauvegardes Git | VK-46 · Voir aussi VK-13 |
| Routage | VK-47 · Voir aussi VK-39, VK-41 |
| Trousseau de secrets | VK-48 · Voir aussi VK-37 |
| Moteur LLM et fournisseurs | VK-49, VK-50, VK-51, VK-52 · Voir aussi VK-19, VK-21, VK-22, VK-24, VK-32 |
| SQLite et migrations | VK-53 · Voir aussi VK-03, VK-06, VK-15, VK-33, VK-34, VK-42 |
| Exécution des agents externes | VK-54, VK-55 · Voir aussi VK-29, VK-30 pour la conversion et l’OCR |
| Capture des conversations | VK-56, VK-61 · Voir aussi VK-09, VK-20 |
| Indexation et recherche | VK-57, VK-58 · Voir aussi VK-12, VK-18, VK-24 |
| Interface React | VK-59, VK-60 · Voir aussi VK-05, VK-13, VK-25, VK-26 |
| IPC Tauri | VK-60 · Voir aussi VK-05, VK-14, VK-16, VK-40 |
| Hooks Claude Code et Codex | VK-61, VK-62 |
| Installation et mises à jour | VK-63, VK-64 · Voir aussi VK-07 |

### VK-43 — Modifier une note hors UTF-8 peut altérer ses octets

La lecture utilisée dans les opérations d’écriture décode avec substitution UTF-8. Les empreintes et le contenu d’annulation sont construits à partir du texte ainsi obtenu. Si une note contient des octets incompatibles, une réécriture peut persister des caractères de remplacement, y compris dans les parties laissées intactes par l’opération.

**Impact.** Une note ancienne peut perdre des caractères que l’annulation ne sait plus restituer.

**Travail à préparer.** Valider l’encodage avant toute modification d’une note existante et utiliser les octets d’origine pour vérifier sa version.

**Acceptation.** Sur un coffre temporaire, une note dans un encodage non pris en charge produit un refus explicite et sa somme reste identique. Une note UTF-8 peut toujours être modifiée puis annulée, avec retour aux octets d’origine.

**Code.** [Simulation et annulation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-vault/src/lib.rs#L253-L268) · [Lecture de la note](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-vault/src/lib.rs#L602-L605) · [Écriture](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-vault/src/lib.rs#L472-L483).

### VK-44 — Une insertion Markdown peut viser la mauvaise rubrique

`insert_under` cherche la première occurrence textuelle du titre puis la prochaine ligne commençant par `## `. Cette recherche accepte un préfixe de titre et ne distingue pas les blocs de code du corps Markdown.

**Impact.** Une mise à jour apparaît sous un autre titre ou dans un exemple de code.

**Travail à préparer.** Identifier les titres de niveau deux hors frontmatter et hors blocs de code, comparer le libellé complet et insérer selon les limites de la rubrique.

**Acceptation.** Dans une note de test qui contient des titres au préfixe commun et un exemple de code avec un pseudo-titre, vérifier que l’aperçu et l’écriture visent la rubrique exacte et préservent les autres blocs.

**Code.** [Insertion Markdown](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-vault/src/render.rs#L292-L331).

### VK-45 — Le rendu YAML peut changer le type d’une propriété textuelle

Le plan crée des propriétés textuelles pour le titre et le résumé. Le rendu déduit le type du contenu de la chaîne. Il traite notamment les valeurs encadrées de crochets comme des listes déjà sérialisées et laisse certains nombres ou booléens apparents sans guillemets.

**Impact.** Obsidian peut interpréter un titre ou un résumé comme une liste, un nombre ou un booléen.

**Travail à préparer.** Transporter jusqu’au sérialiseur le type attendu des métadonnées, en particulier la différence entre du texte et la liste des tags.

**Acceptation.** Relire le frontmatter généré avec un parseur YAML. Les titres ou résumés avec crochets ou ressemblant à des nombres ou booléens doivent rester des chaînes. `tags` doit rester une liste.

**Code.** [Métadonnées du plan](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-plan/src/lib.rs#L65-L78) · [Rendu du frontmatter](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-vault/src/render.rs#L206-L235).

### VK-46 — Une commande Git intermédiaire peut échouer sans arrêter la sauvegarde

Le lanceur renvoie le statut du processus même lorsque Git sort en erreur. Les chemins de sauvegarde et de snapshot ignorent les statuts de `init`, `add`, `status` et `diff --cached --name-only` lorsqu’ils exécutent ces commandes. Le moteur peut alors annoncer qu’il n’y a rien à sauvegarder sur la seule base d’une sortie vide ou continuer avec l’index déjà en place.

**Impact.** L’index peut être incomplet ou la sauvegarde peut être présentée comme inutile.

**Travail à préparer.** Vérifier le statut de chaque commande. Interpréter la sortie de `status` et de `diff --cached --name-only` après une exécution réussie et interrompre la suite de la sauvegarde si un prérequis a échoué.

**Acceptation.** Avec un Git simulé, couvrir init, ajout et lecture d’index en échec. Le résultat doit nommer l’étape en défaut et empêcher tout commit ou push de l’index incomplet.

**Code.** [Statut du sous-processus](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/lib.rs#L151-L176) · [Snapshot et sauvegarde](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/git.rs#L70-L119) · [Suite de la sauvegarde](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/backup.rs#L80-L99).

### VK-47 — Le filtrage anticipé peut court-circuiter l’ordre des règles

Avant la conversion, le moteur cherche une règle `skip` qui correspond au nom. Cette recherche peut trouver une règle située après une autre règle applicable. Le routeur principal parcourt les règles dans l’ordre et tient compte de la destination imposée. L’étape anticipée et la décision finale peuvent donc diverger.

**Impact.** Un document peut être ignoré malgré une règle prioritaire ou une destination imposée.

**Travail à préparer.** Conserver une seule règle de priorité. Limiter le rejet anticipé aux cas où il est certain de reproduire la décision du routeur principal.

**Acceptation.** Vérifier dans un profil de test deux règles qui se recouvrent, puis une source dont la destination est imposée. Le diagnostic et l’ingestion doivent appliquer le même ordre de décision.

**Code.** [Contrôle anticipé](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/pipeline.rs#L324-L343) · [Routage du job](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/pipeline.rs#L432-L470) · [Priorité du routeur](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-route/src/lib.rs#L58-L90).

### VK-48 — La clé d’un fournisseur reste liée à son seul identifiant

Le trousseau stocke la clé sous l’identifiant du fournisseur. Le rechargement du profil vide le cache et le constructeur d’API reprend la clé du même identifiant. Le cycle de vie de la clé suit donc l’identifiant même quand l’origine change ou quand une configuration est retirée puis recréée.

**Impact.** Une nouvelle configuration peut réutiliser une clé prévue pour l’ancienne origine.

**Travail à préparer.** Demander de confirmer ou de remplacer la clé lors d’un changement d’origine ou de protocole d’API. Rendre explicite le choix de conserver ou de supprimer la clé au retrait du fournisseur.

**Acceptation.** Avec un trousseau mémoire et un fournisseur simulé, un changement d’origine exige la confirmation de la clé avant l’appel. Un changement de libellé seul conserve la configuration de la clé.

**Code.** [Stockage de la clé](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-secrets/src/lib.rs#L78-L101) · [Rechargement](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/lib.rs#L274-L291) · [Construction du fournisseur](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/lib.rs#L673-L701).

### VK-49 — Un prix inconnu est compté comme nul dans le plafond cloud

Le catalogue renvoie zéro lorsqu’un prix manque. Les estimations d’admission et la comptabilisation après appel utilisent ce même calcul. Le catalogue livré contient des prix zéro explicites pour des modèles locaux, et la représentation du coût ne distingue pas ces prix d’un modèle cloud absent du catalogue.

**Impact.** Un modèle payant sans tarif configuré peut continuer à consommer malgré un plafond en dollars.

**Travail à préparer.** Représenter un tarif inconnu et définir son traitement sous un plafond monétaire, avec un prix explicite ou une politique choisie pour le fournisseur.

**Acceptation.** Sur un fournisseur simulé, couvrir un modèle sans tarif, un modèle déclaré gratuit et un modèle avec tarif. Vérifier leurs états d’admission et leurs coûts enregistrés.

**Code.** [Calcul de prix](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-llm/src/pricing.rs#L30-L41) · [Catalogue livré](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/presets/pricing.toml#L12-L22) · [Estimation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/actions.rs#L356-L366) · [Admission et comptabilisation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/budget.rs#L20-L65).

### VK-50 — La réservation du budget est inférieure à la sortie autorisée

L’estimation commune réserve la moitié du maximum de sortie demandé. Le budget admet l’appel d’après cette estimation, alors que le fournisseur HTTP peut produire jusqu’au maximum demandé. L’usage est réglé après l’appel.

**Impact.** Un appel admis près du plafond peut le dépasser même avec un tarif renseigné.

**Travail à préparer.** Pour un plafond strict, réserver une borne explicite pour l’entrée et la sortie, et adapter la sortie autorisée si nécessaire. Décrire le niveau de garantie offert par chaque type de fournisseur.

**Acceptation.** Avec un fournisseur simulé et un budget proche de sa limite, vérifier le comportement d’une réponse à la longueur maximale et la libération de la réservation après l’appel.

**Code.** [Réservation de sortie](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-types/src/provider.rs#L50-L63) · [Admission et comptabilisation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/budget.rs#L20-L65) · [Paramètres du fournisseur HTTP](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-llm/src/providers.rs#L107-L122).

### VK-51 — Un fournisseur HTTP sans télémétrie peut être compté comme mesuré à zéro

Les champs de jetons manquants ou illisibles sont ramenés à zéro. Le fournisseur construit ensuite un enregistrement marqué `measured: true` et la base additionne les compteurs d’entrée et de sortie pour le budget. Une réponse métier valide peut donc fournir une ligne d’usage à zéro avec un statut mesuré.

**Impact.** Les quotas de jetons et l’historique d’usage peuvent sous-estimer les appels.

**Travail à préparer.** Distinguer les compteurs présents, partiels et absents. Utiliser une estimation identifiée ou exposer l’absence de mesure selon la politique du quota.

**Acceptation.** Sur un endpoint simulé renvoyant une réponse métier valide, vérifier les cas sans télémétrie, à télémétrie partielle et avec des zéros explicites. Le statut et le calcul du quota reflètent chaque cas.

**Code.** [Valeur par défaut](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-llm/src/providers.rs#L49-L56) · [Construction de l’usage](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-llm/src/providers.rs#L137-L183) · [Agrégat des jetons](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-queue/src/budget.rs#L67-L73).

### VK-52 — Le repli HTTP peut démarrer après l’annulation de l’appel

Le fournisseur OpenAI-compatible renvoie une requête en mode JSON simple après un statut HTTP 400. L’enveloppe d’annulation peut rendre la main au demandeur pendant que le thread poursuit l’appel en cours. Le thread ne vérifie pas l’annulation entre la première réponse et le repli.

**Impact.** Une requête supplémentaire peut partir après le retour de l’action d’annulation.

**Travail à préparer.** Vérifier l’annulation avant tout nouvel envoi et réserver le repli aux refus explicites du format structuré. Utiliser une échéance commune aux deux tentatives.

**Acceptation.** Avec un endpoint simulé, annuler pendant une réponse 400 retardée et vérifier qu’aucun second envoi ne démarre. Vérifier aussi qu’un refus de format explicite permet le repli quand l’appel est actif.

**Code.** [Repli HTTP](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-llm/src/providers.rs#L127-L135) · [Lancement du thread](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-llm/src/providers.rs#L209-L223) · [Retour d’annulation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-types/src/provider.rs#L66-L87).

### VK-53 — L’ouverture SQLite modifie le schéma avant de vérifier sa compatibilité

L’ouverture initialise les schémas principal et de recherche avant de vérifier `user_version` et `meta.schema`. La migration v1 vers v2 ouvre ensuite une transaction différée, lit la structure et tente de prendre un verrou d’écriture. Deux connexions peuvent observer la même structure avant que l’une doive promouvoir sa transaction.

**Impact.** Un ancien binaire peut modifier une base qu’il refuse ensuite, et deux démarrages peuvent se gêner pendant une migration.

**Travail à préparer.** Vérifier les versions avant toute modification persistante. Sérialiser la lecture de l’état et l’écriture de migration dans une transaction qui réserve le verrou d’écriture dès le début.

**Acceptation.** L’ouverture d’une base de test issue d’une version ultérieure est refusée et laisse intacts schéma, versions et mode de journal. Deux ouvertures simultanées d’une base v1 aboutissent à une base v2 avec ses lignes et index conservés.

**Code.** [Migration et ouverture](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-queue/src/lib.rs#L112-L163) · [Schéma de recherche](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-queue/src/search.rs#L15-L39) · [Test de migration existant](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-queue/src/lib.rs#L1118-L1142).

### VK-54 — L’adaptateur Codex peut choisir un fragment de la réponse structurée

L’adaptateur cherche une accolade en remontant depuis la fin de stdout et retient le premier objet avec plus d’un champ. Un objet imbriqué peut donc être retenu avant l’objet qui l’englobe. Cette condition écarte aussi le résultat à un champ demandé par le test de connexion.

**Impact.** Une réponse exploitable peut être rejetée ou interprétée comme un résultat incomplet.

**Travail à préparer.** Sélectionner la réponse finale structurée à sa racine selon le format de sortie de l’agent et vérifier sa conformité au schéma demandé.

**Acceptation.** Avec une sortie Codex simulée, couvrir un objet à un champ, une réponse avec des notes ou des liens imbriqués et une réponse accompagnée de messages de diagnostic.

**Code.** [Sélection de l’objet](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/adapters.rs#L164-L172) · [Test de connexion](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/lib.rs#L704-L720) · [Jeu de test actuel](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/tests.rs#L220-L230).

### VK-55 — Un agent peut échouer après avoir produit une sortie acceptée

Le contrôle partagé rejette un code de sortie non nul seulement si stdout est vide. Lorsqu’une sortie non vide contient un JSON utilisable, plusieurs adaptateurs poursuivent l’analyse. Le lecteur borné ne transmet pas d’indication explicite de troncature.

**Impact.** Une sortie partielle peut être traitée comme le résultat d’un processus arrivé à terme.

**Travail à préparer.** Valider le statut et l’intégralité de la sortie avant de publier le résultat. Prévoir un traitement spécifique uniquement si le format d’un adaptateur garantit explicitement un autre statut de succès.

**Acceptation.** Avec des doubles locaux, retourner un JSON valide suivi d’un code en erreur, puis une réponse qui dépasse la limite de lecture. Dans les deux cas, vérifier que le moteur reçoit une erreur exploitable.

**Code.** [Contrôle du processus](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/adapters.rs#L65-L71) · [Exemple d’analyse](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/adapters.rs#L164-L172) · [Limite de lecture](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-agents/src/lib.rs#L139-L150).

### VK-56 — Le récapitulatif de session ne couvre que le dernier segment capturé

La décision de produire un récapitulatif à `PreCompact` ou `SessionEnd` utilise le nombre total de tours, mais le job reçoit uniquement ceux qui suivent le dernier checkpoint. Il peut même être créé avec un texte vide lorsque le curseur est en fin de transcript. Le prompt demande ensuite une synthèse de la session sur la seule base de ce texte.

**Impact.** Les décisions du début de session peuvent manquer malgré des captures intermédiaires réussies.

**Travail à préparer.** Construire un contexte de récapitulatif borné couvrant toute la session, distinct du contexte d’extraction incrémentale. Sans contenu disponible, signaler l’absence de récapitulatif et éviter l’appel au modèle.

**Acceptation.** Après plusieurs `Stop` aboutis, déclencher `SessionEnd` sans nouveau tour. Le récapitulatif conserve les décisions de début et de fin de session et ne relance pas l’extraction des faits précédents.

**Code.** [Décision de récapituler](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-ingest/src/capture.rs#L177-L187) · [Contexte soumis](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/capture.rs#L123-L175) · [Prompt du récapitulatif](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/capture.rs#L267-L282).

### VK-57 — Un premier scan interrompu peut laisser un index partiel considéré comme prêt

Le premier scan valide les entrées une par une. Une erreur peut interrompre ce scan après une première insertion. Une recherche suivante initialise l’index seulement lorsque son nombre d’entrées vaut zéro. Une seule note enregistrée suffit donc à masquer un premier scan incomplet.

**Impact.** La recherche peut omettre des notes jusqu’à une réindexation explicite.

**Travail à préparer.** Enregistrer l’achèvement d’un scan par coffre et par racine, ou publier une génération complète de l’index. Exposer l’état partiel et reprendre le scan selon le cas.

**Acceptation.** Interrompre le premier scan d’un coffre temporaire après la première note. La recherche suivante reprend le scan ou affiche l’état incomplet, et la recherche retrouve toutes les notes après reprise.

**Code.** [Scan et initialisation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/search.rs#L86-L141) · [Transaction par note](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-queue/src/search.rs#L107-L130).

### VK-58 — Le jardinage automatique peut laisser l’index dans l’état d’avant l’ajout de liens

L’étape Apply actualise l’index. L’étape Garden peut ensuite modifier les notes par un plan d’ajout de liens, journaliser l’écriture et avancer sans réindexer les chemins modifiés. Le texte indexé conserve la cible des wikiliens après normalisation.

**Impact.** Le texte recherché peut différer du Markdown effectivement enregistré.

**Travail à préparer.** Mettre à jour l’index pour les chemins écrits lors du jardinage, y compris au moment de reprendre un checkpoint d’écriture déjà effectué.

**Acceptation.** Comparer le texte indexé et le Markdown après application et jardinage sur un coffre temporaire. Refaire la comparaison après une reprise contrôlée entre l’écriture et l’actualisation de l’index.

**Code.** [Enchaînement Apply et Garden](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/pipeline.rs#L663-L706) · [Normalisation des wikiliens](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/search.rs#L18-L21) · [Actualisation des chemins](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/search.rs#L188-L207).

### VK-59 — La recherche mélange d’anciens résultats avec le filtre courant

La requête transmet le coffre choisi et limite le retour à 40 notes. Après un changement de coffre, la recherche en direct peut sortir parce que le texte égale `lastSubmitted.current`. Les tours affichés sont alors filtrés côté écran, même quand les résultats disponibles sont ceux d’un autre coffre ou seulement les premiers résultats globaux. Par ailleurs, si deux recherches distinctes se chevauchent, la réponse la plus ancienne est ignorée alors que son tour peut rester affiché avec `hits: null`.

**Impact.** En sélectionnant un coffre, des notes présentes peuvent manquer et un ancien tour peut rester en chargement.

**Travail à préparer.** Identifier chaque requête par son texte et son périmètre, relancer le tour courant lors d’un changement de coffre et terminer les tours conservés, y compris quand une recherche est abandonnée.

**Acceptation.** Sur un index de test, changer de coffre et revenir à « Tous les coffres » à texte identique. Vérifier les résultats contre une requête fraîche. Avec deux réponses simulées qui se terminent dans l’ordre inverse, chaque tour conservé affiche un résultat, une erreur ou une recherche interrompue.

**Code.** [Requête et déclenchement](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/ui/src/features/search/Search.tsx#L95-L136) · [Résultats affichés](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/ui/src/features/search/Search.tsx#L375-L406).

### VK-60 — L’envoi en Inbox perd la révision du plan affiché

L’aperçu de revue contient l’empreinte du plan. Le bouton et le raccourci d’approbation la transmettent, tandis que leurs équivalents « Envoyer en Inbox » transmettent seulement l’identifiant du job. La commande Tauri accepte pourtant `expected_revision`. Sans cette valeur, le moteur relit le plan courant, le redirige et peut l’appliquer. La comparaison lors de la prise du job continue à protéger la version lue par le moteur pendant l’action.

**Impact.** Une décision prise sur un aperçu ancien peut appliquer la version courante du plan.

**Travail à préparer.** Faire passer la révision de l’aperçu dans le contrat TypeScript et dans les deux points d’entrée de l’action. Présenter le conflit de révision avec un accès au nouvel aperçu.

**Acceptation.** En test de contrat, changer le plan entre son affichage et l’action Inbox. Le bouton et le raccourci doivent tous deux refuser la révision périmée avant écriture. La version à jour doit pouvoir être envoyée.

**Code.** [Actions de revue](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/ui/src/features/review/Review.tsx#L215-L223) · [Boutons de revue](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/ui/src/features/review/Review.tsx#L300-L305) · [Pont TypeScript](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/ui/src/ipc/api.ts#L341-L347) · [Commande Rust](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/src-tauri/src/lib.rs#L121-L136) · [Contrôle de révision](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/lib.rs#L863-L886) · [Redirection du plan](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-engine/src/lib.rs#L898-L909).

### VK-61 — Le lecteur de capture ignore les messages du rollout Codex vérifié

Le guide inclut `~/.codex/hooks.json` dans la migration. Le script d’installation affiche le bloc Claude Code et laisse l’enveloppe Codex à adapter. Vault Keeper lit des enregistrements racine `user` ou `assistant` avec `message.content`. Sur la révision Codex amont vérifiée, le hook expose le chemin du rollout et les messages JSONL sont des `response_item` dont le rôle et le contenu sont dans `payload`. Le lecteur Vault Keeper ignore ces enregistrements.

**Impact.** Une installation suivant le guide peut laisser les conversations Codex sans capture.

**Travail à préparer.** Fournir un gabarit pour chaque client pris en charge et versionner les contrats d’enveloppe et de transcript dans des fixtures synthétiques.

**Acceptation.** Avec des données d’essai, vérifier que le hook `Stop` de chaque client documenté produit exactement un job contenant les tours attendus. Un format inconnu doit produire un diagnostic distinct.

**Code.** [Guide d’installation](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/INSTALL.md#L73-L91) · [Sortie de l’installateur](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/agent-config/hooks/install-vk-hooks.sh#L13-L16) · [Enveloppe attendue](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-cli/src/capture.rs#L60-L81) · [Format du transcript](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-ingest/src/capture.rs#L105-L130) · [Chemin de transcript côté Codex](https://github.com/openai/codex/blob/8c04e2529c7793ab55d4d29457f2aef3fbdb4125/codex-rs/core/src/session/mod.rs#L6448-L6462) · [Messages JSONL de test côté Codex](https://github.com/openai/codex/blob/8c04e2529c7793ab55d4d29457f2aef3fbdb4125/codex-rs/memories/write/src/rollout_input_tests.rs#L6-L40).

### VK-62 — Un hook de capture peut échouer sans diagnostic local visible

Le wrapper sort silencieusement si `vk` est absent et masque la sortie d’erreur par défaut. La CLI traite également certaines erreurs d’entrée ou de démarrage en sortant avec succès pour éviter de perturber le client hôte. Ces chemins rendent un incident difficile à distinguer d’un événement volontairement ignoré.

**Impact.** Une capture attendue peut manquer sans explication dans l’application.

**Travail à préparer.** Conserver un résultat non bloquant pour le client et émettre un diagnostic local borné sans copier le contenu des conversations.

**Acceptation.** Sur un profil de test, couvrir un binaire absent, une enveloppe incomplète et une file indisponible. Le client continue de fonctionner et le diagnostic distingue ces états d’une capture réussie ou ignorée.

**Code.** [Wrapper de capture](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/agent-config/hooks/vk-capture.sh#L7-L19) · [Sortie CLI](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-cli/src/capture.rs#L108-L125).

### VK-63 — Le tag de release et la version du paquet sont définis séparément

Le workflow se déclenche sur `vk-v*` et reprend le tag dans le titre de la release. Le bundle Tauri lit sa version dans `tauri.conf.json` et les binaires Rust utilisent la version du workspace. Le workflow ne compare pas ces versions avant de produire les installateurs. Il produit séparément les sommes de contrôle, qui vérifient l’intégrité des fichiers distribués.

**Impact.** Une release peut contenir un installateur dont la version diffère de celle annoncée.

**Travail à préparer.** Contrôler au début du workflow que le tag correspond à la version des manifestes utilisés pour les paquets et les binaires distribués.

**Acceptation.** Sur une release de test, un tag en désaccord avec les manifestes bloque la production du brouillon. En cas d’accord, vérifier la version dans les métadonnées des installateurs des trois OS, puis vérifier leurs sommes publiées.

**Code.** [Déclencheur et publication](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/.github/workflows/vault-keeper-release.yml#L6-L49) · [Version Tauri](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/src-tauri/tauri.conf.json#L1-L10) · [Version du workspace](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/Cargo.toml#L5-L15).

### VK-64 — Le réglage `app.updates` ne déclenche aucune mise à jour

Le profil désérialise `app.updates` et le décrit comme un choix de mises à jour automatiques, désactivé par défaut. Le démarrage Tauri ne charge aucun module de mise à jour et la configuration du bundle ne définit aucun canal. L’installation documentée passe par le téléchargement manuel depuis les Releases GitHub.

**Impact.** Un profil peut annoncer une préférence de mise à jour sans effet sur la version installée.

**Travail à préparer.** Documenter le parcours manuel de mise à jour et le statut du champ dans le profil. Si un mécanisme est ajouté, aligner la documentation sur le comportement mesuré et vérifier la compatibilité des profils existants.

**Acceptation.** Installer deux versions successives avec un profil et une base d’essai, vérifier leur version effective et la conservation des données. Tant que le parcours reste manuel, aucune interface ou documentation ne doit indiquer que `app.updates` active un téléchargement automatique.

**Code.** [Champ du profil](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/crates/vk-config/src/lib.rs#L506-L512) · [Plugins au démarrage](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/src-tauri/src/lib.rs#L553-L578) · [Configuration du bundle](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/app/src-tauri/tauri.conf.json#L36-L51) · [Installation distribuée](https://github.com/9Chrk/agent-brain/blob/dd74946b35677425b7224e77e1ffab3f1b4b13bc/vault-keeper/INSTALL.md#L3-L11).

## 49. Seconde passe du 1er décembre 2026

### VK-65 — Un plan recalculé après conflit peut s’appliquer avant sa nouvelle revue

En cas de conflit à l’étape Apply, le moteur persiste le plan recalculé, retire l’approbation puis demande au pipeline de persister l’état `NeedsReview`. En cas d’arrêt dans cet intervalle, la reprise remet le job en file à l’étape Apply. Cette étape relit le plan recalculé sans passer par le contrôle d’approbation de l’étape Review.

**Impact.** Après un arrêt, l’écriture peut reprendre sur un plan que l’utilisateur n’a pas confirmé.

**Travail à préparer.** Persister ensemble le nouveau plan, la révocation de l’approbation et le retour en revue. À la reprise, exiger une décision valide pour la révision effectivement appliquée.

**Acceptation.** Avec des notes synthétiques, interrompre le traitement aux frontières de persistance du conflit. Après redémarrage, la révision recalculée reste en revue et le coffre ne change qu’après confirmation.

**Code.** [Vérification en revue](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/pipeline.rs#L627-L647) · [Recalcul du plan](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/pipeline.rs#L648-L674) · [État de fin](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/pipeline.rs#L236-L248) · [Récupération SQLite](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L662-L665).

### VK-66 — Une relance peut remettre en file un job encore exécuté

Annuler écrit `Cancelled` et demande l’arrêt de l’exécution sans attendre la libération du job. Relancer peut aussitôt remettre cette ligne en file. Une autre boucle peut alors prendre le job pendant que l’ancienne exécution se termine. Le registre d’exécutions et les écritures de progression se basent sur le seul identifiant du job. Les mises à jour de l’ancien worker peuvent donc atteindre le nouveau cycle après la sortie de l’état `Cancelled`.

**Impact.** Deux exécutions du même job peuvent se disputer son état et ses artefacts.

**Travail à préparer.** Différer la relance jusqu’à la fin du traitement précédent ou attribuer un identifiant à chaque exécution et l’exiger pour les mutations SQLite, les artefacts et les écritures.

**Acceptation.** Avec deux workers et un fournisseur local simulé dont la réponse est retardée, annuler puis relancer immédiatement. Vérifier qu’une seule exécution peut faire progresser le job et que la fin de l’ancienne ne retire pas le contrôle d’annulation de la nouvelle.

**Code.** [Relance et annulation](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L968-L1009) · [Registre des exécutions](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/pipeline.rs#L138-L151) · [Prise d’un job](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L400-L421) · [Transitions et relance](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L540-L598).

### VK-67 — L’annulation peut solder son journal alors que le coffre est indisponible

L’ouverture d’un coffre peut recréer une racine manquante. Si l’annulation d’une création ouvre cette nouvelle racine, la restauration interprète le fichier absent comme un résultat déjà atteint. Le moteur marque alors l’entrée comme annulée, même si le coffre d’origine a simplement été déplacé ou démonté.

**Impact.** Une note créée par Vault Keeper peut rester dans le coffre d’origine après son retour.

**Travail à préparer.** Distinguer l’ouverture d’un coffre existant de son initialisation. Exiger une racine identifiée avant de considérer l’absence d’une note comme la preuve d’une annulation.

**Acceptation.** Mettre temporairement hors ligne un coffre de test contenant une note créée par un job. L’annulation conserve son entrée en attente sans recréer de racine. Après retour du coffre, le moteur annule la création et met le journal à jour.

**Code.** [Ouverture du coffre](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L353-L360) · [Annulation et marquage](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L1057-L1069) · [Note absente lors de la restauration](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-vault/src/lib.rs#L580-L590).

### VK-68 — Une restauration réussie peut rester enregistrée comme non annulée

Pour annuler la modification d’une note, la restauration vérifie l’empreinte du contenu après écriture, puis rétablit le texte antérieur. Le moteur marque le journal SQLite et actualise l’index ensuite. Si le processus s’arrête après la restauration et avant le marquage, le rejeu compare le texte restauré à l’empreinte issue de l’écriture et peut conclure à un conflit.

**Impact.** Après redémarrage, l’annulation peut signaler un conflit sur une note qu’elle a déjà restaurée.

**Travail à préparer.** Persister une intention d’annulation avant la mutation et réconcilier la version attendue du fichier, le journal et l’index à la reprise.

**Acceptation.** Sur une note synthétique, interrompre l’annulation entre la restauration et le marquage. Après réouverture, le moteur termine l’annulation une seule fois sans faux conflit. Dans un second essai, une édition externe effectuée entre-temps doit être préservée.

**Code.** [Restauration et empreintes](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-vault/src/lib.rs#L580-L605) · [Finalisation et index](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L1057-L1071) · [Marquage SQLite](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L901-L904).

### VK-69 — Un renommage réussi peut laisser l’ancien identifiant dans les plans et l’undo

Le renommage met à jour les colonnes `vault` des jobs et de plusieurs tables, puis sauvegarde le profil. Le plan du job reste un document séparé dans la table des artefacts. La revue et l’application chargent ce document et ouvrent le coffre d’après `plan.vault`. La ligne d’undo possède aussi une entrée sérialisée avec son propre identifiant de coffre. Après un renommage achevé, le moteur peut ouvrir le nouveau coffre d’après la colonne SQLite, puis refuser l’entrée d’annulation qui porte encore l’ancien identifiant.

**Impact.** Des jobs en revue peuvent échouer et des écritures déjà effectuées devenir impossibles à annuler.

**Travail à préparer.** Inclure les références sérialisées dans le protocole de renommage ou utiliser une identité interne stable pour les plans et l’annulation. Traiter les plans déjà en file et conserver le contrôle de leur révision.

**Acceptation.** Renommer un coffre de test avec un plan en revue, un plan prêt à appliquer et une écriture annulable. Après réouverture, les deux plans retrouvent le bon coffre et la restauration de l’écriture déjà effectuée fonctionne avec le nouvel identifiant.

**Code.** [Protocole moteur](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L378-L389) · [Colonnes renommées](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/search.rs#L133-L143) · [Aperçu de revue](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L845-L850) · [Chargement et application du plan](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/pipeline.rs#L648-L663) · [Lecture des entrées d’annulation](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L863-L871) · [Contrôle de l’identité lors de la restauration](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-vault/src/lib.rs#L580-L589).

### VK-70 — Un événement de l’ancienne surveillance peut être associé au nouveau coffre

L’application persiste le profil avant de recharger la surveillance. Le worker vérifie la génération de l’événement avant d’ouvrir et de lire le fichier. La mise en file résout ensuite l’identifiant du watcher dans le profil courant. Si le watcher a changé, cette lecture peut utiliser sa nouvelle destination. S’il a été retiré, le moteur peut prendre le coffre et le pipeline par défaut.

**Impact.** Après modification d’une source, un ancien événement peut alimenter une destination différente de celle configurée au moment de sa réception.

**Travail à préparer.** Associer l’événement à la révision et à la racine qui l’ont produit. Revalider cette association avant de créer le job et traiter explicitement les événements de watchers retirés.

**Acceptation.** Retarder la lecture d’un fichier éligible de test. Modifier la racine et la destination, puis tester séparément le retrait de la source. Vérifier qu’aucun événement ancien n’atterrit dans un autre coffre.

**Code.** [Sauvegarde et rechargement](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/src-tauri/src/lib.rs#L265-L281) · [Vérification de génération](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/vk_watch_handle.rs#L161-L170) · [Lecture du fichier](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L395-L411) · [Résolution à la mise en file](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L436-L449).

### VK-71 — Le changement de jour budgétaire peut être consommé pendant une pause

Le moteur enregistre le nouveau jour avant le réveil des jobs `WaitingBudget`. Le réveil ignore les jobs tant que la pause globale ou celle de leur source s’applique. La levée de pause ne réexamine ensuite que les jobs `Paused`. Un échec SQLite après l’enregistrement du jour peut aussi laisser le marqueur à jour alors que des jobs restent en attente.

**Impact.** Un job redevenu admissible peut rester en attente pendant la nouvelle journée.

**Travail à préparer.** Rendre la réévaluation rejouable et la déclencher à la levée de la pause applicable. Conserver l’attente lorsque le nouveau budget reste insuffisant.

**Acceptation.** Avec une horloge et un fournisseur simulés, franchir minuit UTC avec une pause globale, puis avec une pause de source. Après la reprise, les jobs admissibles repartent le même jour. Injecter aussi un échec SQLite transitoire au réveil.

**Code.** [Transition du jour UTC](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L484-L506) · [Levée de pause](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L552-L571) · [Réexamen du budget](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L591-L607).

### VK-72 — La File et la Revue peuvent cacher des jobs encore actionnables

Le store récupère les 300 jobs les plus récemment mis à jour, tous états confondus. Le traitement des événements applique la même taille de fenêtre. La File et la Revue filtrent ensuite cet ensemble côté React, puis paginent les résultats. Après suffisamment de jobs récents terminés, une ancienne revue ou une ancienne pause peut sortir de la fenêtre. L’audit d’ingestion initial décrivait déjà l’effet de cette limite sur les compteurs d’Accueil. Les compteurs globaux sont depuis lus depuis le statut, mais la limite s’applique toujours à la navigation dans les listes.

**Impact.** Un job à revoir ou à reprendre peut rester compté mais inaccessible dans la liste.

**Travail à préparer.** Interroger le backend par état avant d’appliquer la limite, puis paginer les résultats de la portée affichée.

**Acceptation.** Préparer une revue et une pause anciennes, suivies de plus de 300 jobs terminés. Vérifier la concordance entre les compteurs et les listes et l’accès aux actions pour les anciens jobs.

**Code.** [Fenêtre initiale et événements](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/store.tsx#L66-L124) · [Tri et limite SQLite](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L323-L331) · [Sélection de la Revue](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/review/Review.tsx#L33-L58) · [Sélection de la File](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/queue/Queue.tsx#L29-L39) · [Compteurs de l’Accueil](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/App.tsx#L212-L217) · [Relevé de novembre](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/docs/audits/ingestion-workflow-2026-11.md#L390-L405).

### VK-73 — Le questionnaire peut appliquer les réponses d’une branche abandonnée

L’interface garde les réponses quand l’utilisateur revient en arrière et envoie le dictionnaire complet. La validation de l’interface suit le parcours affiché. La construction du profil applique les réponses dans l’ordre du questionnaire, y compris celles d’une ancienne branche. Une réponse de configuration agent peut donc continuer à ajouter ses effets après le choix final d’un fournisseur API.

**Impact.** Le profil LLM sauvegardé peut différer du choix final du questionnaire.

**Travail à préparer.** Calculer le parcours actif côté Rust à partir des réponses finales et appliquer uniquement les effets des questions atteignables. Conserver les brouillons dans l’interface pour permettre un retour à la branche précédente.

**Acceptation.** Dans un profil de test, configurer un agent, revenir en arrière et terminer en mode API. Refaire le scénario dans l’autre sens. Vérifier que les nouveaux effets suivent le choix final et que les fournisseurs préexistants hors de ce choix sont conservés.

**Code.** [Envoi du brouillon et retour arrière](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/onboarding/Onboarding.tsx#L143-L189) · [Parcours visible](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/onboarding/flow.ts#L11-L23) · [Application des réponses](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-onboarding/src/lib.rs#L156-L205) · [Branches du questionnaire](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/presets/questionnaire.yaml#L40-L78).

### VK-74 — Un démon peut démarrer sans reprendre les jobs d’un ancien démon

L’ouverture du moteur diffère la récupération si le verrou du démon ou celui des jobs est tenu. Plus tard, le démarrage du worker peut acquérir le verrou du démon sans refaire le contrôle. Si le démon précédent s’est arrêté entre ces deux moments, les jobs encore `Running` restent hors de la sélection des jobs mis en file.

**Impact.** Un job sans propriétaire peut rester affiché comme en cours malgré le retour du worker.

**Travail à préparer.** Rapprocher la récupération de l’acquisition du verrou de propriétaire. Conserver la vérification des traitements CLI actifs et permettre un nouveau contrôle si leur verrou était encore tenu.

**Acceptation.** Ouvrir deux moteurs de test sur la même base. Ouvrir le second pendant que le premier détient le verrou, puis arrêter le premier avec un job synthétique en cours. Démarrer le second sans rouvrir le moteur et vérifier qu’il reprend le job abandonné.

**Code.** [Vérification à l’ouverture](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/lib.rs#L217-L247) · [Démarrage du démon](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/vk_watch_handle.rs#L152-L160) · [Sélection de la file](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/lib.rs#L400-L421).

### VK-75 — La redirection en Inbox peut produire des chemins en conflit ou des liens cassés

La redirection choisit les destinations opération par opération d’après les fichiers déjà présents. Un plan de tâches peut créer une note puis ajouter une section au même chemin. La redirection transforme ces opérations en créations qui peuvent viser la même destination et être refusées par le simulateur. Dans un plan de découpage, le sommaire conserve les anciens chemins inscrits dans son corps et les opérations explicites d’ajout de lien sont écartées.

**Impact.** La première extraction de tâches peut échouer et un découpage peut créer un sommaire incohérent.

**Travail à préparer.** Calculer les destinations et les réserver pour le plan entier. Regrouper les opérations qui concernent la même note et réécrire les liens entre les notes redirigées.

**Acceptation.** Envoyer une première extraction de tâches en Inbox et vérifier que la note créée contient les tâches. Envoyer un découpage et ouvrir depuis le sommaire chaque note créée à sa nouvelle destination.

**Code.** [Redirection et noms uniques](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-plan/src/lib.rs#L161-L195) · [Plan d’extraction de tâches](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-plan/src/actions.rs#L277-L287) · [Sommaire du découpage](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-plan/src/actions.rs#L147-L164) · [Conflit de création](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-vault/src/lib.rs#L370-L389).

### VK-76 — La cible d’une fiche de cours dépend des fichiers voisins

Le nom d’une fiche est calculé à partir du nom normalisé du support. Pour un support non Markdown, le suffixe d’extension dépend de la présence actuelle d’un voisin de même nom parmi trois extensions. Après l’ajout ou le retrait d’un voisin, une nouvelle version du même support peut donc viser un autre chemin. Deux noms différents qui aboutissent à la même forme normalisée peuvent aussi viser le même chemin. Si la fiche existe, le plan y ajoute une section sans vérifier l’identité du support.

**Impact.** Un support peut se retrouver dans deux fiches, ou partager une fiche avec un autre support.

**Travail à préparer.** Donner à la fiche une destination stable par source relative et vérifier son identité avant d’ajouter une section. Prévoir la reprise des fiches générées selon l’ancienne convention.

**Acceptation.** Sur un coffre de test, importer puis modifier un support après l’ajout et le retrait d’un voisin. L’historique doit rester dans une seule fiche. Deux supports de noms distincts qui se normalisent à l’identique doivent garder deux destinations et deux liens utilisables.

**Code.** [Suffixe d’extension](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/courses.rs#L65-L84) · [Normalisation des noms](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-ingest/src/courses.rs#L20-L30) · [Chemin et mise à jour de la fiche](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-plan/src/courses.rs#L94-L140).

### VK-77 — Les embeddings conservent le même identifiant lors d’un changement d’origine

Le moteur choisit une instance Ollama et un nom de modèle. Pour réutiliser un vecteur de note, SQLite vérifie le nom, le chemin du coffre et l’empreinte du contenu. Pour sélectionner les vecteurs à comparer à la requête, la base vérifie le nom et la dimension. Changer d’instance ou remplacer un modèle derrière le même nom peut laisser les anciens vecteurs actifs lorsque la dimension reste identique.

**Impact.** La recherche peut comparer des vecteurs calculés par deux instances différentes sous le même nom de modèle.

**Travail à préparer.** Associer les vecteurs à l’identité de l’instance et à la version du modèle si elle est disponible. Invalider les vecteurs dont la provenance ne correspond plus, avec recherche plein texte pendant la reconstruction.

**Acceptation.** Basculer entre deux instances Ollama simulées avec le même nom de modèle et des vecteurs de même dimension. Vérifier la réutilisation lorsqu’elles sont identiques, puis la reconstruction et le repli plein texte lors d’un changement d’identité.

**Code.** [Sélection de l’instance et réutilisation](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/search.rs#L50-L62) · [Création des embeddings](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/search.rs#L98-L107) · [Embedding de requête](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-engine/src/search.rs#L145-L153) · [Empreinte et nom du modèle](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/search.rs#L465-L487) · [Sélection par modèle et dimension](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/search.rs#L524-L537).

### VK-78 — Le filtre de dossier accepte des noms ou des préfixes au-delà du dossier demandé

Le filtre compare une chaîne au début du chemin ou après une barre oblique, sans vérifier où se termine le segment. Il applique cette règle au chemin complet de la note. Une recherche `folder:Cours` peut ainsi inclure `Cours-archives/Introduction` et `Notes/Cours`. Ce deuxième chemin désigne une note nommée « Cours ».

**Impact.** Une recherche filtrée peut inclure des notes d’un dossier voisin ou des notes dont seul le titre du fichier correspond.

**Travail à préparer.** Comparer les segments de répertoire avec leur frontière. Conserver la correspondance avec les sous-dossiers de la portée choisie et documenter la syntaxe des chemins.

**Acceptation.** Sur un index de test, vérifier que les notes dans `Cours` et ses sous-dossiers correspondent, tandis que celles de `Cours-archives` et la note `Notes/Cours` restent hors du filtre.

**Code.** [Filtre par chaîne](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/search.rs#L354-L360) · [Application du filtre](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/search.rs#L413-L431) · [Filtre sans terme textuel](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-queue/src/search.rs#L437-L457).

### VK-79 — Des types de fichiers choisis ensemble peuvent se remplacer

Le questionnaire permet de sélectionner plusieurs types de fichiers. Plusieurs options définissent `watchers.inbox.include`. Le générateur applique les effets dans l’ordre des options du fichier et assigne successivement le même champ. En sélectionnant Word ou LibreOffice avec Pages web, les motifs HTML peuvent rester seuls dans le profil.

**Impact.** Une source peut ignorer les formats sélectionnés avant le dernier effet appliqué.

**Travail à préparer.** Construire l’union des motifs des types sélectionnés et conserver le comportement de la catégorie qui accepte tous les formats.

**Acceptation.** Avec un dossier de test, sélectionner les types documents et pages web. Vérifier les motifs du profil et l’admission des deux familles indépendamment de l’ordre des clics. Vérifier aussi la sélection générique.

**Code.** [Options de formats](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/presets/questionnaire.yaml#L99-L113) · [Ordre d’application](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-onboarding/src/lib.rs#L175-L219) · [Écriture d’une valeur](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/crates/vk-onboarding/src/lib.rs#L321-L350).

### VK-80 — La détection de modèles peut écraser un brouillon déjà modifié

Le formulaire lance une détection asynchrone quand l’utilisateur choisit un type de fournisseur. Il ouvre la configuration avant la réponse. Quand celle-ci arrive, le code recrée le brouillon pour le type initial. Les champs et la navigation restent disponibles pendant l’attente, de sorte qu’une détection tardive peut effacer une saisie ou rétablir un type abandonné.

**Impact.** Les champs saisis ou le type de fournisseur choisi peuvent changer lorsqu’une ancienne détection aboutit.

**Travail à préparer.** Invalider les résultats associés à un ancien choix et préremplir uniquement les champs du brouillon courant qui sont restés intacts.

**Acceptation.** Retarder la détection IPC simulée, saisir l’URL et le modèle, puis vérifier leur conservation. Dans un second essai, revenir en arrière et sélectionner API avant le retour d’une détection locale. Le choix reste API.

**Code.** [Détection et résultat](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/llm/AddWizard.tsx#L30-L52) · [Navigation pendant la configuration](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/llm/AddWizard.tsx#L125-L145) · [Champs du brouillon](https://github.com/9Chrk/agent-brain/blob/dc88a1cbc254553a5eb7d708ad975a1c89aa2bdb/vault-keeper/app/ui/src/features/llm/AddWizard.tsx#L320-L359).

## 50. Troisième passe (sections inexplorées) et résolution — 1er décembre 2026

Toutes les hypothèses `VK-01` à `VK-80` ont été vérifiées dans le code source (79 confirmées intégralement, 1 partiellement confirmée avec écarts restants pour `VK-08`), puis corrigées avec tests de régression dédiés. Une passe d’audit complémentaire a ensuite exploré les composants restants (`vk-plugins`, convertisseurs et masquage `vk-ingest`, `vk-garden`, garde-fou réseau `vk-llm/egress.rs` et sélection `vk-llm/lib.rs`, garde `vk-cli/guard.rs`, `vk-system`, `vk-engine/{classify,prompts,tray,clip_url}`, commandes IPC Tauri restantes et écrans React `Settings`, `Destinations`, `Watchers`, `Vaults`, `Routing`, `Presets`), mettant au jour **28 constats supplémentaires (`VK-81` à `VK-108`)**, tous confirmés et corrigés dans la foulée.

| Réf. | Composant | Problème confirmé et corrigé | Priorité |
|---|---|---|---|
| VK-81 | `vk-llm/egress.rs` | Contournement SSRF et anti-DNS-rebinding via IPv6 mappé IPv4 (`::ffff:127.0.0.1`, `::ffff:169.254.169.254`, `::ffff:10.x`), IPv4-compatible, NAT64 `64:ff9b::/96` et plages spéciales (`0.0.0.0/8`, multicast, `198.18.0.0/15`, `240.0.0.0/4`, `fec0::/10`) | P0 |
| VK-82 | `vk-plugins` | Contournement du plafond mémoire WASM (`wasm_multi_memory` actif par défaut + `table_elements` illimité permettant un OOM depuis un module minuscule) | P1 |
| VK-83 | `vk-plugins`, `vk-engine` | Évasion par lien symbolique et divulgation de fichier local dans les erreurs WAT de `Plugin::load_dir`, plus acceptation d’un nom de plugin vide dans `load_plugin` | P2 |
| VK-84 | `vk-ingest/converters.rs` | Panique non interceptée dans `html2text::from_read` (`TooNarrow`) sur HTML/EML/EPUB avec citations imbriquées ou tableaux larges | P1 |
| VK-85 | `vk-ingest/converters.rs` | Bombe de décompression cumulative EPUB (chapitres répétés sans déduplication ni budget cumulatif sur l’archive) | P1 |
| VK-86 | `vk-ingest/redact.rs` | Contournements du masquage des secrets : clés JSON (`"password": "..."`), mots de passe avec caractères spéciaux, clés privées PGP, identifiants dans les URI DB, en-têtes `Authorization: Bearer` et clés AWS STS `ASIA...` | P1 |
| VK-87 | `vk-ingest/converters.rs` | Regex non appariée dans `HtmlConverter` supprimant le corps d’un article entre une balise vide `<embed>` et une balise fermante ultérieure | P1 |
| VK-88 | `vk-ingest/converters.rs` | Entités XML (`Event::GeneralRef`) ignorées en XLSX/ODS (`&amp;`, `&lt;`, `&#x20AC;`) et cellules vides `<table:table-cell/>` ignorées en ODS | P2 |
| VK-89 | `vk-garden` | `wikilinks()` analysait les blocs de code et le code en ligne (ex. `[[ -f x ]]` en Bash), générant de faux liens cassés et inhibant l’auto-liage | P1 |
| VK-90 | `vk-garden` | Parsing Markdown défaillant dans `strip_code_and_urls` et `duplicate_sections` (backticks multiples, clôtures `~~~`/` ``` ` mélangées, liens existants et lignes `#tag`) | P2 |
| VK-91 | `vk-garden` | Doublons d’opérations `AddLink` bidirectionnelles et dépassement de `max_links`, non-reconnaissance des liens `.md` existants et masquage des orphelins par auto-liens | P2 |
| VK-92 | `vk-cli/guard.rs` | Contournements d’accès aux secrets dans `vk guard` : `.env.production.local`, redirections shell `<`/`>`, dossier `.ssh` sans `/` final, traversée `.ssh/config/../<clé>`, échec ouvert sur stdin non UTF-8 | P1 |
| VK-93 | `vk-cli/guard.rs` | Contournements de commandes destructrices dans `vk guard` : drapeaux globaux `git -C`, drapeaux combinés/séparés (`git push -uf`, `git clean -f -d`), variantes `rm -r -f`, `--`, et cibles entre guillemets (`"$HOME"`) | P1 |
| VK-94 | `vk-engine/classify.rs` | Fuite des documents `ArchiveOnly` vers les classifieurs LLM et sensibilité d’`inbox_dir`/`archive_dir` ignorée (risque d’envoi cloud sur une boîte de réception `secret`) | P1 |
| VK-95 | `vk-llm/lib.rs` | Mettre en pause un fournisseur cloud/agent routé échouait définitivement les jobs (`VkError::Config`) au lieu de les mettre en pause (`VkError::Paused`) sous `local_fallback = true` sans fournisseur local | P1 |
| VK-96 | `vk-types`, `vk-llm`, `vk-agents`, `vk-engine` | Cadrage `<vk-document-{nonce}>` absent sur les fournisseurs HTTP (exposition à l’évasion `</document>`) et ré-expansion en chaîne des variables dans `prompts::render` et `capture.rs` | P1 |
| VK-97 | `vk-system` | Un seul échantillon CPU `NaN` empoisonnait durablement l’EMA du gouverneur thermique et figeait les bascules de Schmitt | P2 |
| VK-98 | `vk-engine/lib.rs` | Regex non appariée dans `Engine::clip_url` détruisant le contenu `<main>` en présence d’éléments personnalisés (`<header-bar>`), de balises auto-fermantes (`<header />`) ou de repères imbriqués | P1 |
| VK-99 | `vk-engine/tray.rs` | `tray_summary` omettait les jetons du jour des fournisseurs retirés/renommés et chargeait jusqu’à 10 000 jobs complets au lieu d’utiliser `counts()` | P2 |
| VK-100 | `app/src-tauri` | Panique d’underflow sur `Instant::now() - Duration::from_secs(60)` tuant `bridge_events` et `tray::install` lors d’un lancement dans les 60 s après démarrage système | P1 |
| VK-101 | `vk-config`, `Settings.tsx` | `Profile::parse("")` migrait un TOML vide vers un profil vide valide, permettant à l’écran Réglages d’effacer `profile.toml` avant chargement ou après erreur | P1 |
| VK-102 | `Destinations.tsx` | Dossier obsolète conservé dans un `<select>` désactivé lors d’un changement d’action/coffre (bloquant la sauvegarde), `inbox_dir` absent des options et valeur par défaut invalide sur `+ Règle` | P1 |
| VK-103 | `Watchers.tsx` | Collision d’identifiants non éditables après suppression d’une source, effacement de la virgule à la saisie de plusieurs motifs `include`/`exclude` et rejets de promesses silencieux | P1 |
| VK-104 | `app/src-tauri` | Raccourcis globaux OS jamais resynchronisés ni désenregistrés lors de la sauvegarde du profil | P2 |
| VK-105 | `vk-engine`, `app/src-tauri` | `add_vaults`, `remove_vault` et `apply_preset` contournaient `update_profile_retrying`, exposant à des pertes de mises à jour concurrentes | P2 |
| VK-106 | `app/src-tauri` | Appels `repair_profile` concurrents hors verrou pouvant lancer des runtimes/ponts d’événements en double | P2 |
| VK-107 | `vk-engine/lib.rs` | Le jardinage manuel (`Engine::garden`) ne réindexait pas les notes modifiées dans FTS5 | P2 |
| VK-108 | `Vaults.tsx`, `Routing.tsx`, `Presets.tsx` | Erreurs `lint`/`garden` silencieuses et sélection d’un coffre inexistant après échec d’ajout/renommage ; suppression de `review.model`, état des presets périmé après sauvegarde et blocage sur squelette en cas d’échec de `profileJson` | P2 |


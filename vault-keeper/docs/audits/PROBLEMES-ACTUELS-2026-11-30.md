# Vault Keeper — audit des problèmes actuels

Date de l’audit : 30 novembre 2026 · Base du dépôt inspectée : `main`, `64d80f9` · Incident macOS : 29 novembre 2026, heure de Bruxelles.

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

P0 signifie perte de disponibilité du produit. P1 couvre les problèmes qui affectent le traitement, la récupération ou le diagnostic. P2 couvre les cas dont l’impact dépend du profil ou de la charge. « Confirmé dans le code » décrit une propriété du chemin exécuté. Une mesure ou un rejet effectivement observé est signalé séparément.

## 2. Versions et méthode

- **Application installée lors de l’incident.** Vault Keeper 0.1.0, macOS ARM64. Le UUID de l’exécutable installé correspondait à celui des rapports de crash. Son SHA-256 correspondait au binaire release local examiné pendant l’investigation. Le profil de compilation commité à la base utilisait `lto = true`, `strip = true` et `panic = "abort"`.
- **Dépôt.** Le commit `17d598b` a remanié la reprise, les verrous, les budgets, les watchers et le traitement des événements. Le rejeu documenté du 28 novembre a exercé des scénarios isolés avec un faux Ollama. Le commit `64d80f9` concerne le rendu du résultat de sauvegarde.
- **Modifications locales présentes avant cet audit.** `Cargo.toml` contient déjà un essai avec `panic = "unwind"`. `scripts/check-boundaries.sh` contient le garde-fou associé et un exemple local sert de sonde PDF. Le code et le test de capture présentent un autre diff local. Le rejeu release après le changement de stratégie de panique n’a pas fourni de résultat exploitable dans les traces disponibles. Le statut du correctif reste « candidat à valider ».
- **Sources.** Rapport macOS fourni, trois rapports locaux comparés, journal et métadonnées SQLite consultés pendant l’investigation, sonde de conversion locale, puis relecture du code et des audits de novembre. Les extraits du document utilisateur, les chemins privés et les identifiants complets sont exclus de ce dossier.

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

Les constats VK-10 à VK-42 proviennent de la lecture du code et des contrats entre couches. La matrice prépare leur validation en environnement isolé. Elle ne constitue pas un relevé de tests exécutés sur le bundle installé.

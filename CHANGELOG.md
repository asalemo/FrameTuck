# FrameTuck

## 1.25.0

- Comparaison NVENC et AMF avant conversion à qualité fixe. Chaque encodeur affiche son réglage, sa taille estimée et son SSIM.
- Prédictions fondées sur au moins trois vidéos comparables aux mêmes réglages. Les anciens résultats sans mesures par encodeur sont écartés.
- Conservation des mesures simultanées dans un même processus et suppression du doublon dans les infobulles.

## 1.24.0

- L’option « Prédiction AMD » propose des réglages pour une vidéo encore inconnue à partir de comparaisons réalisées sur ce PC.
- En l’absence de données suffisantes ou en cas de désaccord, FrameTuck reprend la comparaison sur trois extraits. Les prédictions ne sont jamais réutilisées comme exemples mesurés.
- Le rapport distingue les prédictions, les mesures et les résultats déjà en cache.

## 1.23.0

- Nouveau choix « Taille et qualité » pour deux GPU en qualité manuelle. FrameTuck compare trois extraits avant de confier une vidéo à AMD et peut réutiliser cette décision localement.
- En mode double GPU avec décodage matériel, NVDEC vérifie aussi les sorties AMD compatibles avant remplacement. Le contrôle intégral sur CPU prend le relais en cas d’échec.
- En cas de forte charge système, les tâches secondaires attendent entre deux fichiers. La file continue à avancer.
- Le mode adaptatif du bureau conserve le choix des deux GPU.

## 1.22.0

- Décodage matériel automatique sur les conversions compatibles. Les profils personnalisés conservent leurs réglages.
- Avant remplacement avec NVENC, contrôle de la vidéo complète avec NVDEC si compatible et contrôle audio sur CPU. En cas d’échec matériel, le contrôle recommence sur CPU.
- Affichage des moteurs utilisés, de la charge CPU et des compteurs NVIDIA pendant les conversions.
- Estimation par volume avant le lancement. En cas de disque plein, libérez de la place puis cliquez sur Reprendre pour réessayer le fichier.
- Nouvelle tentative ciblée si deux horodatages DTS vidéo consécutifs sont identiques.

## 1.21.0

- Trois destinations après conversion, dont le remplacement définitif sans sauvegarde et le remplacement avec sauvegarde personnalisable.
- Sauvegardes facultativement envoyées à la corbeille après 7, 15 ou 30 jours au démarrage.
- Les nouveaux fichiers vont dans `_FrameTuck`. Les sauvegardes sous `_SqueezeVideo` restent compatibles.
- Chemins visibles avant confirmation, accès direct aux sauvegardes, libellés et bilans simplifiés.

## 1.20.0

- Deux sessions NVENC et une AMF en parallèle, tri des vidéos selon la charge estimée.
- Option Pipeline pour chevaucher encodage et vérification VMAF, avec une file bornée.
- Détail des temps par étape dans le studio et les rapports JSON.
- Calibration avec mesure de charge NVIDIA, essai de décodage CPU et exclusion des résultats instables. Le double GPU doit gagner au moins 5 %.

## 1.19.0

- Sous Linux, Quick Sync est essayé avant VA-API en mode automatique.
- VMAF équilibré sur une image sur cinq et deuxième essai prédictif ciblé sur la scène la plus difficile.
- Vérification VMAF intégrale en option et automatique lors du remplacement avec cible VMAF.
- Création des dossiers de sortie manquants pour compress et watch.

## 1.18.0

- H.264 V4L2 M2M sous Linux, essai matériel par encodage, mode éco avec surveillance thermique et sélection de métrique selon le moteur.
- Contrôle facultatif par OpenSSH depuis le studio. Images Linux ARM64 et x86-64, recette OCI locale sans publication.

## 1.17.0

- Répartition smart pilotée par le débit observé et la charge des deux encodeurs.
- Calibration locale réutilisable, capteurs CPU et NVIDIA, limitation des nouveaux départs et vitesses par encodeur.
- Optimisation VMAF lorsque la confiance et la marge permettent de conserver le même réglage.

## 1.16.3 · validation locale avant diffusion

- 1.16.0 — pilotage des lots, file SQLite, reprise par fichier, tri facultatif, veille et plages horaires.
- 1.16.1 — comparaison par fichier après conversion, économies par encodeur et suivi de progression.
- 1.16.2 — essai Linux Intel Arc en conteneur et préparation des paquets Windows.
- 1.16.3 — guides français et anglais, traduction des commandes et nouvelle présentation de 30 secondes.

Ces étapes sont regroupées dans une seule livraison locale.

## 1.15.0 · 19 décembre 2026

Analyse VMAF des extraits directement dans FFmpeg, sessions CUDA réutilisées par tâche, compteurs JSON et reprise automatique avec le traitement précédent. Le contrôle final reste indépendant.

## 1.14.0 · 19 décembre 2026

Répartition dynamique NVIDIA + AMD pour les lots VMAF, trois priorités et une option fixe. Calibration locale selon les caractéristiques de la source, avec seuil de confiance et correction limitée. Estimations des deux GPU et confiance dans le studio et les rapports JSON.

## 1.13.0 · 19 décembre 2026

Trois stratégies VMAF, sélection des extraits selon le mouvement et les transitions, interpolation de qualité, calibration locale facultative et calcul CUDA indépendant de l’encodeur. Studio et CLI partagent ces réglages. Le remplacement exige une vérification finale.

## 1.12.0 · 18 décembre 2026

- Cible VMAF facultative pour les vidéos SDR dans le studio, les profils et la CLI.
- Comparaison de plusieurs niveaux de qualité sur extraits, puis contrôle de la moyenne sur la durée complète par échantillonnage. La copie doit aussi respecter le gain minimal.
- Réglage par vidéo et par encodeur en double GPU. Les rapports indiquent les essais, leurs scores et leurs tailles.

## 1.11.0 · 18 décembre 2026

- En mode double GPU, les conversions les plus coûteuses démarrent en premier selon la résolution, la durée et la cadence.
- Test du débit par lots dans le studio et commande `benchmark`. Choix facultatif du nombre de tâches et comparaison NVENC, AMF et double GPU.
- Redimensionnement CUDA pour les conversions NVENC compatibles avec décodage matériel. Le rapport indique le filtre utilisé.

## 1.10.1 · 17 décembre 2026

- Windows avec deux GPU. Le décodage AMD cible le périphérique D3D11 du fournisseur AMD. NVENC utilise CUDA. Les conversions terminées affichent le chemin retenu, y compris un éventuel retour au CPU.
- Comparaison facultative sur la première vidéo sélectionnée. L’application classe les temps médians et laisse le choix de modifier les réglages.

## 1.10.0 · 16 décembre 2026

- Analyse continue des dossiers, aperçu des noms dès la découverte et cache persistant des métadonnées et miniatures.
- Commande `scan` pour mesurer les analyses et examiner les fichiers sans conversion.
- Vitesse réelle par conversion et décodage matériel facultatif pour les sources compatibles.

## 1.9.0 · 12 décembre 2026

- Ajout des profils WebM avec AV1 ou VP9 et Opus, MOV avec H.264 et AAC, et remux sans réencodage des pistes compatibles. Le studio et le terminal partagent douze profils.
- Prise en charge du YUV 4:2:0 10 bits, du HDR statique PQ et HLG sous conditions et des rotations par quarts de tour. Les aperçus HDR sont adaptés au SDR. Les signaux dynamiques détectés restent exclus.
- Réglages FFmpeg limités à trois options numériques vérifiées, y compris dans les profils importés.
- Configuration locale facultative dans FrameTuckData avec le marqueur portable.ini. Le stockage système reste le choix par défaut.
- Tests sur vidéos synthétiques avec contrôle des flux copiés, des métadonnées HDR, des sous-titres et des restaurations.

## 1.8.1 · 12 décembre 2026

- Windows utilise les sélecteurs natifs de l’Explorateur pour les fichiers et les dossiers. Dans le studio, Ctrl+L ou Cmd+L permet de saisir directement un chemin. L’accueil accepte aussi le collage d’un chemin de dossier, de fichier ou de partage réseau.
- La langue et le thème suivent le système par défaut. Les préférences explicites sont conservées.
- Le studio vérifie le moteur au lancement. Si un outil manque, il propose la page officielle de téléchargement, le choix du dossier et une nouvelle vérification. Une fois le moteur disponible, il reprend l’analyse demandée.
- Le guide de démarrage présente les premières actions. Le dossier des outils peut être mémorisé sur cet ordinateur.

## 1.8.0 · 12 décembre 2026

- Le studio et la CLI partagent un dossier de profils `.ftprofile`. La validation Rust signale les erreurs de saisie, les options incompatibles et les doublons. Les profils JSON complets de la version précédente restent lisibles.
- Le menu **Commande CLI** prépare une commande pour les fichiers cochés et les réglages courants, en conservant les originaux. **Premiers pas** réunit le contrôle des outils et le test matériel.
- Le ZIP portable contient le studio et la CLI. Les huit clips synthétiques et les deux lanceurs de démonstration sont dans une archive séparée.
- Présentation de 30 secondes créée avec HyperFrames à partir du studio et de mesures sur les exemples.

## 1.7.0 · 12 décembre 2026

- Une [CLI indépendante](CLI.md) partage le moteur de conversion, les profils, les contrôles de qualité et les sauvegardes avec le studio. Elle accepte également les profils JSON exportés.
- Les commandes `check`, `estimate`, `compress`, `watch` et `restore` fonctionnent sans interface graphique. Les scripts peuvent exploiter des rapports JSON et des codes de sortie.
- La surveillance oublie les chemins disparus entre deux passages. Une sortie vide ou un lien occupant le chemin de destination déclenche une erreur sans écrasement.
- Ajout des tests de bout en bout sur vidéos temporaires, d’une recette Docker et d’exemples pour PowerShell, cron et NAS. Le ZIP portable inclut la CLI dans le dossier `bin`.

## 1.6.0 · 12 décembre 2026

- Le studio et la liste gardent le fichier affiché, la position de lecture et les cases du lot lors d’un changement de vue. Les vignettes de la liste ouvrent directement le lecteur.
- Les réglages s’affichent à côté de la vidéo. La comparaison réutilise un aperçu déjà calculé pour la même image et les mêmes réglages.
- Les profils Archivage, Équilibré et Compact sont disponibles dans le studio, les réglages et le comparateur.
- La destination est accessible sous le lecteur. Après une conversion en mode copie, le bilan et le bouton d’accès aux copies restent dans le studio.
- Les nouveaux libellés sont intégrés aux dix langues. Les confirmations et sauvegardes des originaux restent en place.

## 1.5.0 · 12 décembre 2026

- Le studio devient la vue d’accueil. Il réunit le lecteur, les vignettes, trois profils de compression et la taille estimée du lot. Le nom du dossier ouvre la file détaillée.
- Comparaison de l’original et de l’encodage à l’instant choisi, lecture d’extraits muets et agrandissement du lecteur.
- Sélection des fichiers indépendante de la vignette affichée. Les réglages de sortie et les protections du remplacement sont partagés avec la file détaillée.
- Styles clair et sombre, commandes traduites dans les dix langues et ressources graphiques intégrées hors ligne.
- Deux lanceurs de démonstration dans le ZIP portable Windows, l’un pour les paysages fixes, l’autre pour les séquences animées.

## 1.4.0 · 12 décembre 2026

- Gestion des sauvegardes par lot et par volume, restauration groupée et mise à la corbeille sur sélection confirmée. Un fichier de récupération permet de rétablir un lien perdu après interruption.
- Distinction entre poids des originaux, copies, sauvegardes, gain potentiel et variation observée de l’espace libre.
- Contrôle avant conversion, exclusion des vidéos à risque et bilan après conversion pour les pistes, chapitres et métadonnées. Prise en compte des chapitres techniques du MP4.
- Assistant de comparaison sur des vidéos témoins. Estimations de taille et de durée sur les mêmes passages, accès au passage le moins bien noté et suivi du temps restant pondéré par le travail vidéo.
- Diagnostic JSON local sans chemins, notifications système optionnelles et vérification manuelle des versions stables sur un dépôt GitHub à renseigner.
- Nouvelles commandes dans les dix langues et tests de récupération, de stockage, de confidentialité, de comparaison et d’interface.

## 1.3.4 · 12 décembre 2026

- Remplacement facultatif après vérification de chaque vidéo, réservé aux lots manuels confirmés et aux résultats plus petits.
- Protection des noms déjà occupés, sauvegardes par source, restauration depuis l’historique avec contrôle SHA-256 des deux versions.
- La restauration conserve la vidéo convertie. Aucun nettoyage automatique des sauvegardes.

## 1.3.3 · 12 décembre 2026

Première livraison locale regroupant les étapes 1.3.0 à 1.3.3. Les archives sont destinées aux essais Windows x64. La 1.2 reste disponible séparément.

- **1.3.0** · Lecture A/B d’extraits, position, durée, zoom, indication de la plus petite estimation avec un SSIM minimal de 0,95. Menu enrichi, thèmes et interface simplifiée.
- **1.3.1** · Dépôts mixtes, ajout à la file, tri manuel, retrait sans suppression, reprise des échecs, budget disque, parallélisme et extinction facultative.
- **1.3.2** · AV1 matériel selon disponibilité, Quick Sync, VideoToolbox et VA-API. Choix après diagnostic, contrôle des threads CPU, VMAF facultatif et échanges de profils JSON.
- **1.3.3** · Sélection locale de FFmpeg, vérification des doublons et de la reprise, dix langues, tests de lecture et préparation des paquets. Licence MIT pour le code FrameTuck et inventaire des dépendances.

## 1.2.0

Comparaison sur image fixe de quatre profils, plafond en Mo ou Mio, MP4 de taille exacte, sortie personnalisée, cadence, recadrage et profondeur d’analyse réglable.

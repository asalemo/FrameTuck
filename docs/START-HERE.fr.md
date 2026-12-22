# FrameTuck 1.26.0 · Windows x64

**Depuis la version 1.26**, au premier démarrage, FrameTuck recherche FFmpeg et FFprobe sur votre ordinateur. Si les deux outils ne sont pas disponibles ensemble, l’application télécharge une archive depuis GitHub, vérifie son empreinte SHA-256 et teste les deux programmes. Ils restent dans le dossier de données de FrameTuck, ou dans `FrameTuckData/engine` en mode portable. Vos vidéos restent sur votre ordinateur. En cas d’échec, réessayez ou sélectionnez un dossier contenant les deux outils. La ligne de commande nécessite toujours une installation séparée ou l’option `--ffmpeg-dir`.

## Raspberry Pi et NAS

Dans **Paramètres de conversion**, choisissez **Basse consommation**. Sous Linux, sélectionnez H.264 puis V4L2 M2M pour une carte compatible. À Q27, FrameTuck demande 2 Mbit/s. Une valeur Q inférieure augmente le débit. Vérifiez la qualité sur une scène rapide. Conservez les originaux et un gain minimal de 10 %. Le bouton **Auto · VMAF / SSIM** choisit VMAF 92 ou SSIM 0,96 suivant les filtres locaux.

**Conversion distante · SSH** traite des fichiers déjà présents sur une machine Linux. Voir le [guide NAS et conteneurs](nas.md).

## Mesurer avant de choisir

Dans **Paramètres de conversion**, sélectionnez une vidéo représentative et cliquez sur **Tester les performances**. Le test compare jusqu’à quatre sessions et, sous Windows, NVENC + AMF. Il chronomètre trois fois quatre extraits de 150 images maximum, sans enregistrer de vidéo. Le studio applique la combinaison la moins parallèle qui conserve au moins 95 % du meilleur débit. Ce test à qualité fixe ne mesure pas le coût de VMAF. Le mode **Calibré** réutilise la recommandation locale pendant 30 jours pour les formats et dimensions correspondants. Recalibrez après un changement de carte ou de pilote.

En double GPU avec VMAF, **Auto · débit mesuré** démarre avec un travail par carte. Après deux succès par carte, le débit en pixels par seconde, le nombre de tâches en cours et une marge de 15 % déterminent les affectations suivantes. Les statistiques de débit repartent à zéro à chaque lot. Stockage conserve les essais comparatifs pour minimiser le poids.

La case CPU · NVIDIA affiche les capteurs disponibles, dont la puissance instantanée de la carte entière. Le studio peut suspendre les nouveaux départs des tâches secondaires entre fichiers en cas de forte charge (CPU Windows/Linux, NVIDIA si nvidia-smi est présent). Le premier travailleur continue. Manuel et Planifié ne régulent pas la charge. L’historique indique le débit moyen par encodeur.

## Prendre en main la 1.26.0

Ouvrez quelques vidéos et laissez le remplacement désactivé. Dans **Paramètres de conversion**, choisissez un objectif. Archivage, Économique et Espace disque proposent respectivement VMAF 96, 92 et 90 sur des extraits avec un moteur compatible. Ces scores ne garantissent pas la qualité de chaque scène. Compatibilité et Partage utilisent les profils mobile et 20 Mo.

1. Lancez **Estimer** puis le tri facultatif. Il décoche les doublons exacts (même taille puis SHA-256), les HEVC, AV1 ou VP9 à faible débit par pixel et les gains estimés sous 5 % pour les réglages courants. Vous pouvez recocher les fichiers. Sur un NAS, la lecture complète des candidats de même taille peut prendre du temps.
2. Choisissez **Silencieux** (une vidéo, deux threads demandés), **Équilibré** (deux vidéos, quatre threads) ou **Performance** (deux vidéos, threads automatiques). Ces réglages ne plafonnent pas le GPU. Le mode adaptatif Windows suspend les nouveaux départs pendant l’activité ou le plein écran détectés. Le mode planifié suit l’heure locale, y compris à cheval sur minuit. Gardez le studio ouvert. Les travaux en cours peuvent finir après la plage.
3. Lancez le lot. La température NVIDIA est indicative et suppose la présence de nvidia-smi. La veille et l’arrêt sont facultatifs, avec un décompte annulable de 60 secondes.
4. Utilisez **Comparer** dans le bilan pour confronter la copie et son original. L’historique détaille les économies et le temps cumulé par encodeur. Deux conversions simultanées peuvent cumuler davantage de temps que la durée du lot.

Le studio garde localement les chemins et réglages de reprise dans queue.sqlite3 (dossier de configuration, FrameTuckData en mode portable) et dans le stockage de la vue Web. Gardez ces données privées. Après interruption, vérifiez la sélection dans l’historique. La reprise se fait par fichier et un fichier interrompu repart du début. La CLI reste indépendante du planificateur du studio.

## Premier essai

1. Extrais toute l’archive portable et ouvre **FrameTuck.exe**. Le studio vérifie automatiquement le moteur vidéo. Si nécessaire, utilise le lien de téléchargement, puis choisis le dossier contenant ffmpeg et ffprobe. Coche **Mémoriser ce dossier sur cet ordinateur** pour conserver ce choix. WebView2 et les outils vidéo sont requis et restent externes.
2. Dépose une vidéo ou colle son chemin avec **Ctrl+L**. Essaie **Équilibré** et utilise **Estimer** puis **Comparer**. Le résultat varie selon la vidéo, le matériel et les réglages.
3. Vérifie la destination et choisis **Après conversion → Conserver l’original**. **Compresser** produit une copie dans `_FrameTuck`. Contrôle son image, son son et ses pistes avant de lancer un dossier entier.

La langue et le thème suivent le système sauf si tu as enregistré un choix. Par défaut, le studio portable conserve les préférences et l’historique dans le profil Windows de cet ordinateur.

Pour garder les réglages sur une clé USB, ferme FrameTuck et renomme **portable.ini.example** en **portable.ini** à côté de FrameTuck.exe. Un nouveau dossier privé **FrameTuckData** sera utilisé au prochain démarrage. Aucun ancien réglage n’est déplacé. Utilise un dossier de confiance accessible en écriture.

Essaie **Équilibré** sur tes vidéos 10 bits ou HDR statique. **WebM** propose AV1 ou VP9 avec Opus. **Remux** change de conteneur sans réencoder. Garde les originaux pendant les essais, surtout pour les vidéos HDR.

Dans **… → Profils personnalisés**, exporte un profil ou choisis un dossier partagé. Le bouton **Actualiser** recharge les profils. Dans **… → Commande CLI**, vérifie les chemins avant de coller la commande dans PowerShell. Le fichier [CLI.md](CLI.md) décrit les commandes utilisables avec `bin\frametuck.exe`.

Pour tester sans tes vidéos, extrais le ZIP facultatif **Examples** dans le même dossier que **FrameTuck.exe**. Ouvre **Tester FrameTuck.cmd** pour les mires animées ou **Essayer le studio.cmd** pour quatre paysages fixes. L’analyse démarre sans conversion.

## First run

Extract the entire portable ZIP. Open **FrameTuck.exe**. The app checks its tools automatically and offers setup if needed. Theme and language follow the system by default. Preferences and history stay in the Windows user profile by default. To use a separate FrameTuckData folder, close the app and rename portable.ini.example to portable.ini in a trusted, writable application directory. Existing data stays in place. WebView2, FFmpeg and FFprobe are required. Select a trusted folder with both media tools or place them on PATH. The archive does not include them.

Drop one video into the studio or paste a path using **Ctrl+L**. Start with **Balanced**, then **Estimate** and **Compare**. Keep **Replace originals** unchecked. Click **Compress** to create a copy under `_FrameTuck`. Check the image, audio and tracks in your player before running a full batch.

The top-right menu lets you manage shared presets or copy a PowerShell command for the selection. Run `bin\frametuck.exe --help` for CLI options. To try the optional **Examples** ZIP, extract it next to **FrameTuck.exe** and open **Tester FrameTuck.cmd** for moving test clips or **Essayer le studio.cmd** for still scenes.

## Analyse rapide

Le studio affiche les derniers noms détectés pendant le parcours, puis le nombre de résultats réutilisés et le temps écoulé. La vitesse de conversion est exprimée en durée vidéo par seconde réelle (2× pour deux secondes traitées en une seconde). Le temps restant est une estimation.

Le sous-dossier `scan-cache-v1` des réglages locaux peut contenir des titres et des miniatures JPEG, y compris dans FrameTuckData en mode portable. Fermez le studio et supprimez ce sous-dossier avant de partager une installation portable. Définissez `FRAMETUCK_NO_CACHE=1` avant le lancement pour éviter la lecture et l’écriture du cache. Un remplacement à chemin, taille et date identiques peut afficher des informations périmées. Le moteur réanalyse les sources issues du cache avant conversion.

Le décodage matériel est facultatif. Pour les sources compatibles, le moteur cible CUDA avec NVIDIA ou D3D11VA avec AMD sous Windows et peut reprendre en décodage logiciel après un échec précoce. L’option ne garantit aucun gain. Elle reste désactivée par défaut.

### Comparer les décodeurs

Après analyse, sélectionnez une vidéo 8 bits H.264, HEVC, AV1 ou VP9 sans rotation et gardez sa résolution sans filtres. Dans les réglages avancés, cliquez sur **Comparer les décodeurs**. La première vidéo cochée sert de source. Le studio compare le CPU et le décodeur de chaque GPU pris en charge avec NVENC ou AMF sous Windows, ou NVENC sous Linux.

Chaque ligne indique décodeur → encodeur. Le classement utilise le temps médian de trois essais sur les 150 premières images au maximum, démarrage inclus. Le test encode uniquement la vidéo à qualité fixe, sans cible de taille, optimisation SSIM ni fichier de sortie. La qualité et le poids peuvent varier entre encodeurs. **Utiliser** applique la combinaison choisie. Fermer le panneau conserve les réglages précédents.

## Régler le débit du lot

Sélectionnez un fichier 8 bits représentatif sans rotation puis ouvrez **Avancé → Comparer les vitesses de conversion**. Le test traite quatre copies virtuelles de l’extrait de la première vidéo cochée. Il peut solliciter les deux GPU pendant plusieurs minutes. **Arrêter** interrompt la mesure. Aucun fichier de sortie n’est créé.

Le studio mesure une à quatre tâches par encodeur disponible (NVENC, et AMF sous Windows), puis une tâche par GPU simultanément si les deux fonctionnent. Chaque essai traite les 150 premières images au maximum, sans audio ni écriture, avec la qualité manuelle et le réglage de décodage courants. Chaque ligne affiche le temps médian de trois passages. Une erreur écarte le réglage. Parmi les réglages qui conservent au moins 95 % du meilleur débit, le studio conseille le moins de tâches, puis le plus rapide. **Utiliser** applique le choix. Fermer sans choisir conserve vos réglages.

Un dossier réel peut donner un autre classement selon les durées, les codecs, le stockage et la charge du PC. En mode double GPU, le studio lance en priorité les vidéos qui cumulent le plus de pixels à traiter (résolution × cadence × durée). Chaque encodeur reprend ensuite le prochain fichier disponible. À qualité numérique identique, la taille et la fidélité peuvent varier. Pour une sortie homogène, choisissez un seul encodeur.

Avec NVENC et le décodage matériel activé, une réduction de résolution seule peut utiliser `scale_cuda`. Les autres filtres et les sources incompatibles conservent le chemin logiciel. Une erreur précoce permet une nouvelle tentative sur CPU pour le décodage et le redimensionnement.

## Cibler la qualité en VMAF

Dans les réglages avancés, choisissez **Optimisation → VMAF ≥ 92** et le gain minimal. Utilisez une source SDR, sans remux, plafond de taille ni seuil SSIM. La qualité manuelle donne le premier réglage Q.

- **Équilibré** teste deux réglages sur un à trois extraits de 48 images maximum. Il estime le Q adapté, vérifie la moyenne sur une image sur douze sur toute la vidéo et recommence uniquement si le seuil est manqué, dans la limite de quatre encodages.
- **Rapide** effectue un seul encodage. Le score marqué ≈ est une estimation sans garantie. Le remplacement des originaux impose le contrôle du mode Équilibré.
- **Archive** conserve la recherche de la 1.12 sur un à cinq extraits, puis jusqu’à quatre encodages complets. Il retient la plus petite copie conforme testée. Prévoyez la place pour deux copies temporaires par tâche.

**Auto** essaie le module CUDA fourni sur ce PC puis utilise le filtre libvmaf de FFmpeg en cas d’échec. **CUDA** exige le module et une source 8 bits compatible. **CPU** force le filtre FFmpeg. Ce choix est indépendant de l’encodeur. Les extraits sont évalués toutes les six images. Le gain minimal est toujours mesuré sur la copie réelle.

### Analyse des extraits en 1.15

Pendant l’estimation et la conversion par lot, FrameTuck tente de décoder les paquets de chaque essai directement dans le processus FFmpeg qui les encode (option `-dec`). Le contrôle du fichier final reste séparé. Le module CUDA conserve au plus une session d’analyse par tâche de la file. Il réinitialise le modèle et les données de mouvement pour chaque extrait, et renouvelle la session si la définition change. Les autres traitements, dont SSIM, conservent leur chemin habituel.

Aucun réglage supplémentaire n’est nécessaire. Si le décodage intégré ou la session échoue, la tâche reprend avec les processus séparés de la 1.14. Le choix CUDA forcé exige toujours un module CUDA fonctionnel. En mode Auto, FFmpeg avec libvmaf reste disponible en secours.

### Répartition des GPU et calibration

Dans Réglages, choisissez **NVIDIA + AMD** et une cible VMAF. Deux tâches peuvent s’exécuter simultanément. En répartition dynamique, FrameTuck encode un extrait de 48 images au maximum sur chaque carte. Il compare le score au Q initial et estime la taille à la cible ainsi que la durée d’encodage. La file attribue chaque nouveau fichier selon les estimations et les tâches actives. Les deux tâches peuvent revenir au même GPU. Le surcoût des essais peut être important sur les petites vidéos.

- **Performance** privilégie le temps estimé en tenant compte de la charge des tâches FrameTuck.
- **Équilibré** privilégie la taille tout en tenant compte du temps.
- **Stockage** privilégie la plus petite estimation à la cible.
- **Fixe** (par défaut) conserve une tâche par GPU et évite les essais comparatifs. Sans cible VMAF, la répartition reste fixe.

Le survol d’un résultat affiche les estimations par carte, les essais et, lorsqu’il existe des exemples proches, la confiance et la correction VMAF. Une estimation peut différer du résultat final. Utilisez le contrôle de qualité Équilibré ou Archive pour valider la copie.

La calibration facultative associe le mouvement, les changements de plan, le détail, le bruit estimé dans les zones uniformes et les bits par pixel à chaque erreur de prédiction. Elle compare jusqu’à 12 exemples proches pour le même encodeur, les mêmes codecs source et sortie, la même définition de sortie, la même vitesse et la même cible. Il faut trois autres exemples au minimum et une confiance de 30 %. La correction est limitée à un point. L’indice de confiance mesure la proximité et la cohérence des exemples, sans garantie statistique.

Le fichier local `calibration-v2.json` conserve au maximum 512 observations sans nom de fichier ni image. La 1.14 laisse intact le fichier de la 1.13 et démarre un nouvel historique, car les anciens enregistrements ne contiennent pas les caractéristiques requises. Décochez l’apprentissage pour suspendre les lectures et écritures.

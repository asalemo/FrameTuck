# FrameTuck 1.25.1 · Ligne de commande

## Débit et charge · 1.20

```sh
frametuck benchmark /videos/extrait.mp4 --codec hevc --limit 0 --min-vmaf 92 --threads 2 --json
frametuck compress /videos --gpu dual --jobs 3 --gpu-policy fixed --min-vmaf 92 --json
frametuck compress /videos --gpu dual --jobs 3 --gpu-policy pipeline --min-vmaf 92 --json
```

Avec trois tâches, deux sessions NVENC et une AMF prennent les prochains fichiers disponibles. Les sources sont classées par coût estimé à partir du nombre de pixels, de la fréquence, de la durée, du débit apparent et de la profondeur de couleur. Les stratégies dynamiques restent réservées à deux tâches. Le débit apparent inclut les autres pistes.

Le mode `pipeline` libère une session d’encodage pendant le contrôle VMAF final. Une seule vérification finale à la fois, au maximum un fichier supplémentaire en attente par session. Pour le remplacement, les estimations, le mode rapide sans contrôle et les petits lots, le traitement reste séquentiel par session. Le booléen `result.pipeline` confirme son activation.

Dans `result.stageSeconds`, `analysis` comprend les essais, `decodeFilterEncode` chronomètre la commande FFmpeg complète, `vmaf` cumule les vérifications et `queueWait` mesure les attentes entre ces étapes. Les étapes de plusieurs vidéos peuvent se chevaucher. La somme des temps individuels ne donne donc pas la durée du lot. Le décodage et l’encodage se chevauchent dans FFmpeg. Pour les isoler, le benchmark ajoute une mesure séparée `decodeCpuMs` sur les 150 premières images sans encodage, avec deux threads CPU. Ne pas la soustraire au temps de conversion.

La commande benchmark échantillonne la charge NVIDIA avant le test (`baseline`, carte 0). Le studio ne sauvegarde pas la calibration si les capteurs manquent ou indiquent une forte activité. Les configurations dont les temps varient de plus de 25 % de la médiane sont écartées. Le double GPU doit réduire le temps d’au moins 5 % face à la meilleure médiane stable sur une seule carte. Son passage le plus lent doit aussi être plus rapide que le meilleur passage de cette carte. Sinon, le gain reste incertain et le double GPU est écarté de la recommandation. Avec une cible VMAF hors mode rapide, le test mesure aussi le contrôle final de chaque extrait temporaire (champ verifyVmaf). La qualité reste fixe, sans analyse prédictive ni nouvel encodage correctif. Le test court ne mesure pas la charge d’autres applications pendant le lot. Pour comparer deux versions, utiliser les mêmes vidéos sur le même PC au repos, avec les mêmes limites de ressources et répéter les passages en inversant l’ordre.

## Linux et serveurs

`frametuck check --probe --json` essaie les encodeurs H.264. `--eco` choisit une tâche, deux threads demandés et le préréglage rapide. Sur Linux, la CLI attend entre les fichiers si la température SoC atteint 78 °C et reprend sous 70 °C. `--auto-metric` sélectionne VMAF 92 ou SSIM 0,96 selon le moteur. Ces métriques mesurent des propriétés différentes. Un seuil explicite est prioritaire en restant incompatible avec cette option. Voir le [guide NAS](nas.md).

```sh
frametuck compress /videos --gpu v4l2m2m --codec h264 --eco --quality 27 --min-gain 10 --format mp4 --json
```

## Répartition automatique

Avec `--gpu dual --jobs 2 --min-vmaf 92 --gpu-policy smart`, deux tâches démarrent sur NVENC et AMF. Après deux succès par carte, le moteur tient compte du débit réel et des tâches actives. Les comparaisons d’extraits entre cartes sont évitées dans ce mode. Les contrôles de qualité restent actifs. `--gpu-policy storage` privilégie la taille. La CLI ne dépend ni du profil de charge ni des capteurs du studio. Le JSON indique wallSeconds par fichier et les compteurs dans routing.

La CLI fonctionne sans fenêtre, session graphique ou serveur. FFmpeg et FFprobe doivent être accessibles sur la machine. Dans les ZIP Windows, **bin/frametuck.exe** est le programme en ligne de commande. **FrameTuck.exe** à la racine du portable ouvre le studio. L’installateur du studio reste indépendant.

## Cible VMAF

```powershell
bin/frametuck.exe estimate "D:/Films" --gpu dual --jobs 2 --min-vmaf 92 --min-gain 10 --json
bin/frametuck.exe compress "D:/Films" --gpu dual --jobs 2 --min-vmaf 92 --min-gain 10 --json
```

`--min-vmaf` accepte un entier de 80 à 99 pour une source SDR. Le mode CPU nécessite libvmaf dans FFmpeg. Le champ `transform.min_vmaf` du profil a le même effet. Le seuil exclut remux, cible de taille et seuil SSIM. Avec `--smart`, la sélection automatique reste active mais le seuil SSIM implicite est désactivé.

Les estimations indiquent `metric`, `score` et `trials` (qualité, score prévisionnel, octets estimés). En conversion, `analysis` conserve cette estimation. Les décisions finales se fondent sur `checks` (taille et VMAF par tentative complète), `quality` et `vmaf`. Le moteur vérifie une image sur douze, après application des transformations à la référence. Une estimation de poids pessimiste ne bloque pas la conversion. Il peut y avoir quatre encodages complets. Les motifs `min_vmaf` et `min_gain` signalent une copie écartée. Les rapports SSIM restent sur une échelle de 0 à 1 et les rapports VMAF sur 100.

Options de `compress` et `estimate` dans les profils ou en ligne de commande

- `--vmaf-mode balanced|fast|archive|full` (`transform.vmaf_mode`). En mode fast sans remplacement, `checks` est vide, `vmaf` est nul et `analysis.score` reste une estimation. Avec une cible VMAF, le mode full et tout remplacement contrôlent chaque image en fin de conversion. Le mode balanced échantillonne une image sur cinq et ne garantit pas la moyenne intégrale. Sous Linux, la sélection automatique essaie Quick Sync avant VA-API.
- `--vmaf-device auto|cuda|cpu` (`transform.vmaf_device`). Le champ `device` des contrôles indique le moteur réel.
- `--no-learning` (`transform.no_learning` à true).

Dans les réglages avancés, choisissez **Optimisation → VMAF ≥ 92** et le gain minimal. Utilisez une source SDR, sans remux, plafond de taille ni seuil SSIM. La qualité manuelle donne le premier réglage Q.

- **Équilibré** teste deux réglages sur un à trois extraits de 48 images maximum. Il estime le Q adapté, vérifie la moyenne sur une image sur douze sur toute la vidéo et recommence uniquement si le seuil est manqué, dans la limite de quatre encodages.
- **Rapide** effectue un seul encodage. Le score marqué ≈ est une estimation sans garantie. Le remplacement des originaux impose le contrôle du mode Équilibré.
- **Archive** conserve la recherche de la 1.12 sur un à cinq extraits, puis jusqu’à quatre encodages complets. Il retient la plus petite copie conforme testée. Prévoyez la place pour deux copies temporaires par tâche.

**Auto** essaie le module CUDA fourni sur ce PC puis utilise le filtre libvmaf de FFmpeg en cas d’échec. **CUDA** exige le module et une source 8 bits compatible. **CPU** force le filtre FFmpeg. Ce choix est indépendant de l’encodeur. Les extraits sont évalués toutes les six images. Le gain minimal est toujours mesuré sur la copie réelle.

- `--gpu dual --jobs 2 --min-vmaf 92 --gpu-policy balanced` active la répartition dynamique. Le profil enregistre `transform.gpu_policy` avec `performance`, `balanced`, `storage` ou `fixed`. Le résultat JSON contient `routing.trials`, `routing.selected`, `analysis.neighbors`, `analysis.confidence` et `analysis.bias` lors des conversions dynamiques réussies. Les durées et tailles des essais sont des projections. La variable `FRAMETUCK_FREEZE_LEARNING=1` permet de lire la calibration sans l’actualiser durant une comparaison reproductible.

### Analyse des extraits en 1.15

Pendant l’estimation et la conversion par lot, FrameTuck tente de décoder les paquets de chaque essai directement dans le processus FFmpeg qui les encode (option `-dec`). Le contrôle du fichier final reste séparé. Le module CUDA conserve au plus une session d’analyse par tâche de la file. Il réinitialise le modèle et les données de mouvement pour chaque extrait, et renouvelle la session si la définition change. Les autres traitements, dont SSIM, conservent leur chemin habituel.

Aucun réglage supplémentaire n’est nécessaire. Si le décodage intégré ou la session échoue, la tâche reprend avec les processus séparés de la 1.14. Le choix CUDA forcé exige toujours un module CUDA fonctionnel. En mode Auto, FFmpeg avec libvmaf reste disponible en secours.

Le rapport JSON de chaque fichier VMAF expose `analysisRuntime.loopbackSamples` (extraits analysés directement), `cudaSessions` (démarrages de session demandés) et `fallbacks` (abandons du traitement intégré). Ces compteurs ne comprennent pas les vérifications finales.

### Répartition des GPU et calibration

Dans Réglages, choisissez **NVIDIA + AMD** et une cible VMAF. Deux tâches peuvent s’exécuter simultanément, ou trois en mode fixe ou pipeline avec deux sessions NVENC et une AMF. En répartition dynamique, FrameTuck encode un extrait de 48 images au maximum sur chaque carte. Il compare le score au Q initial et estime la taille à la cible ainsi que la durée d’encodage. La file attribue chaque nouveau fichier selon les estimations et les tâches actives. Les deux tâches peuvent revenir au même GPU. Le surcoût des essais peut être important sur les petites vidéos.

- **Performance** privilégie le temps estimé en tenant compte de la charge des tâches FrameTuck.
- **Équilibré** privilégie la taille tout en tenant compte du temps.
- **Stockage** privilégie la plus petite estimation à la cible.
- **Fixe** (par défaut) conserve une tâche par GPU et évite les essais comparatifs. Sans cible VMAF, la répartition reste fixe.

Le survol d’un résultat affiche les estimations par carte, les essais et, lorsqu’il existe des exemples proches, la confiance et la correction VMAF. Une estimation peut différer du résultat final. Utilisez le contrôle de qualité Équilibré ou Archive pour valider la copie.

La calibration facultative associe le mouvement, les changements de plan, le détail, le bruit estimé dans les zones uniformes et les bits par pixel à chaque erreur de prédiction. Elle compare jusqu’à 12 exemples proches pour le même encodeur, les mêmes codecs source et sortie, la même définition de sortie, la même vitesse et la même cible. Il faut trois autres exemples au minimum et une confiance de 30 %. La correction est limitée à un point. L’indice de confiance mesure la proximité et la cohérence des exemples, sans garantie statistique.

Le fichier local `calibration-v2.json` conserve au maximum 512 observations sans nom de fichier ni image. La 1.14 laisse intact le fichier de la 1.13 et démarre un nouvel historique, car les anciens enregistrements ne contiennent pas les caractéristiques requises. Décochez l’apprentissage pour suspendre les lectures et écritures.

## Mesurer le débit

```powershell
bin/frametuck.exe benchmark "D:/Films/extrait.mp4" --codec hevc --limit 0 --quality 27 --json
bin/frametuck.exe compress "D:/Films" --gpu dual --jobs 2 --codec hevc --limit 0 --quality 27
```

La première commande teste un fichier 8 bits sans rotation. Elle essaie NVENC, AMF sous Windows et les deux ensemble. Le test applique le même réglage de décodage à tous les essais. Répétez avec `--hw-decode` pour comparer. Les options de réglage sont `--limit`, `--quality`, `--codec` et `--speed`. Chaque lot simule quatre copies du même extrait de 150 images au plus, sans sortie persistante ni audio. Dans `results`, `samples` contient trois durées en millisecondes et `ms` leur médiane. `recommended` indique le couple `mode` et `jobs` offrant au moins 95 % du débit maximal avec le moins de tâches. Contrôlez les erreurs avant de lancer une conversion. La deuxième commande illustre un choix manuel, indépendant du test.

### Prédiction AMD

```sh
frametuck compress videos --gpu dual --gpu-policy predict --jobs 2 --quality 27 --codec hevc --json
```

Le mode `predict` reprend les limites de `matched`. Il s’applique aux candidats AMD en SDR à partir de six secondes. FrameTuck vérifie le cache exact, puis examine environ trois secondes de la vidéo réduite à 160 × 90 pixels. Il compare le mouvement, les changements de plan, le détail, le bruit et le débit par pixel avec des vidéos aux réglages compatibles. Entre trois et cinq voisins sont nécessaires. Au moins deux tiers doivent recommander le même encodeur. Pour AMF, la médiane des réglages sert de point de départ si leur étendue ne dépasse pas deux niveaux. Sinon, le programme compare trois extraits.

Les modes `matched` et `predict` alimentent le même fichier local de mesures. Les anciennes entrées 1.23 et 1.24 ne contiennent pas les caractéristiques nécessaires et sont recalculées. Aucune prédiction ne devient une mesure. `--no-learning` désactive la lecture et l’écriture du cache. Les champs `calibration.predicted`, `calibration.neighbors` et `calibration.cached` distinguent une estimation par similarité, son nombre de voisins et un résultat exact en cache. En cas de prédiction, le ratio de poids et l’écart SSIM sont des estimations issues des voisins. Aucun seuil de qualité n’est garanti.

Pour comparer avant conversion, lancez `frametuck estimate videos --gpu dual --gpu-policy predict --jobs 2 --quality 27 --codec hevc --json`. Les objets `calibration.forecasts.nvenc` et `calibration.forecasts.amf` donnent chacun le réglage `quality`, les octets estimés `estimated` (pistes annexes comprises) et le score `ssim`. Le ratio de décision porte uniquement sur la vidéo. Un Q AMF affiché peut avoir été refusé. Dans ce cas, `calibration.quality` vaut null.

La prédiction exige au moins trois mesures compatibles au même Q par encodeur. Le poids vidéo moyen par image et le SSIM sont pondérés par similarité. La durée et la cadence de sortie servent à extrapoler la taille. Si les prévisions contredisent un vote favorable à AMF, FrameTuck refait les essais. Lors de la conversion, seules les tâches proposées à AMF passent cette comparaison.

### Deux GPU à qualité manuelle

```sh
frametuck compress videos --gpu dual --jobs 2 --codec hevc --quality 27 --gpu-policy matched --json
```

Le réglage `matched` prend NVENC à la qualité choisie comme référence. Le second travailleur compare trois extraits SDR de 48 images au maximum, à 12 %, 48 % et 83 % de la durée environ. Les essais AMF sont limités à trois valeurs de Q, entre Q−2 et Q+1 dans la plage 16–36. Un écart de taille de 10 % au maximum sur les extraits et une perte SSIM moyenne de 0,003 au maximum permettent de conserver AMF. Sinon, NVENC reprend le fichier. Les clips de moins de six secondes et les sources HDR vont directement à NVENC. Le rapport par fichier expose `calibration` (ratio AMF/NVENC, écart SSIM, Q accepté ou nul, utilisation du cache) et `calibrationError`.

Ces comparaisons ne garantissent pas le poids ou le VMAF final. Pour imposer un seuil VMAF, sélectionnez à la place une politique VMAF. Ce mode est incompatible avec une taille imposée, les seuils de qualité et trois tâches. Le cache local `dual-samples.json` conserve au plus 512 décisions, indexées par empreinte partielle du contenu et paramètres vidéo. Il ne contient ni chemins ni images. Utilisez `--no-learning` pour ignorer le cache, notamment après un changement de carte ou de pilote.

En double GPU, les sorties AMF compatibles peuvent aussi être vérifiées intégralement par NVDEC avant remplacement. Les options `--cpu-verify` et `--cpu-decode` restent prioritaires. Hors pipeline, si les compteurs CPU sont disponibles, le troisième travailleur attend à partir de 80 % et le deuxième à partir de 93 % entre les fichiers. Chacun repart quand la charge redescend de 12 points sous son seuil. Aucune conversion déjà commencée n’est interrompue.

Avec les profils intégrés de conversion, le décodage matériel est automatique sur les chemins compatibles en mode auto, NVENC, AMF ou dual, hors mode éco. Les profils externes conservent leur préférence. Utilisez `--cpu-decode` pour désactiver le décodage matériel et la vérification matérielle, ou `--cpu-verify` pour imposer uniquement le contrôle final sur CPU. Le test `benchmark` conserve le décodage logiciel par défaut.

Avant remplacement, le contrôle intégral concerne la vidéo et les pistes audio. Le rapport indique `decoder`, `mode`, `verifier`, `stageSeconds.integrity` et `timestampsFixed`. Le temps du contrôle est distinct du VMAF. En cas de disque plein, la CLI interrompt la file avec une erreur pour éviter une attente sans surveillance.

Lors d’une conversion compatible, `--hw-decode --gpu nvenc --limit 1080` permet le redimensionnement CUDA. Le résultat `cudaResize` confirme son utilisation.

## Inventaire sans conversion

```powershell
bin/frametuck.exe scan "D:/Films" --recursive --json
```

Le rapport contient les fichiers (`files`), les erreurs (`failed`), le nombre de résultats réutilisés (`cached`) et la durée du parcours et de l’analyse (`elapsedMs`, hors démarrage et miniatures). Répéter la commande pour mesurer le second passage. Voir les [précautions de confidentialité](../README.md#analyse-rapide).

Pour la conversion, `--hw-decode` demande une accélération sur les sources 8 bits H.264, HEVC, AV1 et VP9 compatibles sans rotation ni filtrage incompatible, avec encodeur matériel. Le champ `hwDecodeRequested` indique la demande sur la tentative réussie. Il ne prouve pas que le pilote a servi. Le champ `decoder` du résultat de conversion indique `CPU`, `D3D11VA` (AMD sous Windows), `CUDA` (NVENC), ou `Auto · FFmpeg` lorsque le choix reste délégué et inconnu. Le remux exclut cette option.

## Premier essai sous PowerShell

Extrais le ZIP **Examples** à côté de **FrameTuck.exe**. Depuis le dossier portable extrait, vérifie les outils puis mesure les vidéos de démonstration. L’estimation encode uniquement des extraits temporaires.

```powershell
$ft = (Resolve-Path .\bin\frametuck.exe).Path
& $ft check
& $ft estimate .\Essai --recursive --smart
& $ft compress ".\Essai\01 - Mouvement.mp4" --min-ssim 0.96 --min-gain 20 --gpu auto
```

Le ZIP CLI seul contient le programme et la documentation. Remplace `Essai` par un chemin local si tu utilises cette édition. Avec `--ffmpeg-dir "D:\Outils\ffmpeg\bin"`, tu peux désigner un dossier de confiance contenant les deux programmes. `check` indique les versions et la présence des filtres SSIM et VMAF. Il ne valide pas les pilotes GPU.

## Commandes

| Commande | Effet |
| --- | --- |
| `frametuck estimate VIDEO_OU_DOSSIER...` | Mesure les extraits, le score, le temps et la taille estimée. Aucune copie permanente. |
| `frametuck compress VIDEO_OU_DOSSIER...` | Traite les fichiers et vérifie les copies avant de les publier. |
| `frametuck watch DOSSIER` | Ignore les vidéos déjà présentes, puis convertit les arrivées stables. |
| `frametuck restore DOSSIER_DE_SAUVEGARDE` | Vérifie les deux empreintes et restaure un original. Conserve la conversion. |
| `frametuck check` | Teste FFmpeg et FFprobe. |
| `frametuck --help` | Liste les options et leurs plages de valeurs. |

Les chemins Unicode relatifs et absolus sont acceptés. Place `--` avant un chemin qui commence par un tiret. Les dossiers sont limités à la racine par défaut. Ajoute `--recursive` pour parcourir les sous-dossiers. Le programme ignore les répertoires `_FrameTuck`. Il accepte le YUV 4:2:0 8 ou 10 bits et les rotations par multiples de 90°. Il écarte notamment les vidéos entrelacées, les pochettes intégrées et les flux vidéo multiples. Un fichier incompatible est signalé en erreur.

## Choisir les réglages

```sh
frametuck estimate /media/videos --recursive --smart --json > estimation.json
frametuck compress /media/videos --recursive --smart --output /media/copies
frametuck compress film.mov --target-size 20MB
frametuck compress film.mov --profile discord --target-size 10MiB
frametuck compress "clip 1.mp4" "clip 2.mp4" --profile archive --gpu cpu --jobs 2
frametuck compress film.mov --profile mon-profil.json --gpu auto
```

- Les douze profils du studio sont `balanced` par défaut, `archive`, `compact`, `share`, `mobile`, `discord`, `av1`, `convert`, `webm`, `vp9`, `mov` et `remux`. Pour réutiliser tes réglages, exporte un fichier `.ftprofile` depuis le studio. Les options de la commande ont priorité. Le fichier ne peut imposer ni dossier de sortie ni remplacement.
- `--smart` sélectionne dans les dossiers les vidéos d’au moins 2,5 Mbit/s hors HEVC, VP9 et AV1. Les fichiers nommés explicitement restent sélectionnés. Il active un seuil SSIM de 0,95 sauf si le profil ou `--min-ssim` en définit un. L’encodeur essaie jusqu’à deux qualités. Le score retenu est la plus faible moyenne des extraits à la résolution de sortie. Le reste de la vidéo peut avoir une qualité différente.
- `--min-ssim 0.96` active la mesure adaptative sans filtrer les codecs d’entrée. `--min-gain 20` exige une réduction de 20 % sur la copie finale. Le profil équilibré exige 10 %. La valeur -1 autorise une copie plus grande. Un remplacement exige toujours une réduction.
- `--target-size 20MB` limite chaque fichier à 20 000 000 octets. `20MiB` correspond à 20 971 520 octets. Sans profil ni format précisé, le plafond utilise `convert` en MP4 H.264 et AAC. Les profils `convert` et `discord` autorisent une copie plus grande que la source. Un plafond bas peut dégrader fortement l’image ou échouer. La taille cible exclut le SSIM adaptatif et une qualité explicite.
- `--gpu auto` essaie les encodeurs disponibles puis le CPU. Selon le système et le codec, tu peux choisir `cpu`, `nvenc`, `amf`, `qsv`, `vaapi` ou `videotoolbox`. `--gpu dual` affecte deux vidéos distinctes à NVENC et AMF. Il requiert les deux encodeurs. La conversion commence par les vidéos ayant le plus de pixels à traiter sur leur durée. `--jobs 1` à `--jobs 4` règle le nombre de vidéos simultanées. Deux sont imposées en mode dual. `--threads` limite les threads CPU par encodeur.
- `--format mkv|mp4|mov|webm`, `--codec hevc|h264|av1|vp9|copy`, `--quality 16…36`, `--speed fast|standard|thorough` et `--limit 0|480|720|1080|1440|2160` permettent de modifier le profil. Une valeur de qualité plus basse favorise la fidélité.

### Choisir le format et garder les 10 bits

```sh
frametuck compress telephone.mp4 --profile webm
frametuck compress source.mkv --profile vp9 --audio opus192
frametuck compress portrait.mp4 --profile mov --ffmpeg-options "-g 120 -bf 2"
frametuck compress source.mp4 --remux --format mov
frametuck compress hdr10.mkv --profile balanced --gpu cpu
```

- Les profils `webm` et `vp9` utilisent AV1 ou VP9 et Opus stéréo à 128 kbit/s. WebM accepte les pistes audio Opus et Vorbis en copie. Les sous-titres texte sont convertis en WebVTT pendant un encodage. Le profil `mov` utilise H.264 et AAC stéréo. Les formats MOV et MP4 convertissent les sous-titres texte en mov_text. Le conteneur peut refuser des pistes incompatibles.
- `--audio copy|aac128|aac192|opus128|opus192` modifie le traitement du son. `--ffmpeg-options` accepte seulement les paires numériques `-g 1…1000`, `-bf 0…8` et `-refs 1…16`, chacune une fois. Les deux dernières sont réservées au H.264 et au H.265. Le champ facultatif est `options.transform.extra` dans un profil.
- `--remux` choisit le profil de copie sans réencodage, avec MKV par défaut. Il exclut les autres profils, la sélection d’encodeur, la qualité, le redimensionnement, le plafond et le SSIM. L’estimation utilise la taille source, sans score d’image. Pour conserver la rotation signalée, choisis MP4 ou MOV. Un encodage normal applique la rotation aux pixels.
- Le mode automatique utilise le CPU pour les sources 10 bits. Les transferts PQ et HLG exigent du BT.2020 non constant sur 10 bits. Choisis H.265 pour les métadonnées HDR statiques. Le contrôle porte sur le flux et les images des six premiers paquets vidéo. Dolby Vision et HDR10+ sont refusés quand ils sont détectés. Garde les originaux si les métadonnées peuvent changer pendant la vidéo.
- Sans profil explicite, `--format webm` et `--format mov` prennent le profil du même nom. Pour autoriser une sortie plus grande, ajoute `--min-gain -1`. Le remplacement des originaux exige toujours un gain.

### Configuration autonome

Ferme l’application et renomme `portable.ini.example` en `portable.ini` dans le dossier du programme ou à la racine du ZIP extrait qui contient `bin`. Le marqueur fait utiliser le dossier privé `FrameTuckData` pour les fichiers de configuration. Vérifie le champ `portable` de `frametuck check --json`. La CLI lit le dossier de profils associé, mais cherche ses outils avec `--ffmpeg-dir` ou le PATH. Les chemins absolus peuvent changer d’un ordinateur à l’autre. Retire le marqueur pour revenir au profil système.

### Un profil sur deux ordinateurs

Le fichier [Archive 96](../docs/examples/profiles/archive-96.json) définit du HEVC en MKV avec un seuil SSIM de 0,96 sur les extraits et une réduction minimale de 20 %. Son moteur `auto` laisse chaque poste choisir un encodeur disponible. Le studio peut importer ce fichier et la CLI le lit directement.

```sh
frametuck estimate film.mp4 --profile docs/examples/profiles/archive-96.json
```

Une importation copie le profil dans le studio local. Pour l’utiliser sur plusieurs postes, associe un dossier dans **… → Profils personnalisés**, puis utilise **Enregistrer dans le dossier**. Au démarrage, le studio lit les fichiers `.ftprofile` à la racine de ce dossier. **Actualiser** recharge la liste sans changer les réglages du lot. Sélectionne à nouveau le profil pour prendre en compte une modification. **Dissocier** conserve les fichiers sur le disque. La CLI relit le profil au démarrage de chaque commande.

```sh
frametuck estimate film.mp4 --profile "Archive 96" --profiles-dir /mnt/profils
frametuck compress film.mp4 --profile /mnt/profils/archive.ftprofile --gpu auto
```

- Pour essayer la première commande, copie `docs/examples/profiles/archive-96.json` dans le dossier partagé en le renommant `archive.ftprofile`. Le nom de profil est celui du champ `name`. Un chemin explicite se termine par `.ftprofile` ou `.json`.
- Les douze identifiants intégrés sont réservés. Évite aussi un nom de profil partagé commençant par `--` ou se terminant par `.json` ou `.ftprofile`. Le chemin du fichier permet de le lire directement, même si son nom interne est réservé. Pour un autre nom, le dossier est choisi dans l’ordre `--profiles-dir`, variable d’environnement `FRAMETUCK_PROFILES`, puis dossier enregistré par le studio pour le même utilisateur. La variable d’environnement verrouille ce choix dans le studio. Sur un NAS, monte le dossier et passe son chemin **dans** le conteneur. Aucune synchronisation externe n’est lancée.
- Un profil est un fichier JSON UTF-8 de 16 Kio maximum, de type `FrameTuck/1`. Le moteur vérifie les champs obligatoires, les valeurs et les combinaisons. Il refuse les clés inconnues ou répétées, y compris dans les réglages avancés. Le dossier accepte jusqu’à 512 fichiers de profil. Les noms en double, sans distinction de casse, sont écartés. Les autres profils valides restent utilisables. Les fichiers JSON ordinaires ne sont jamais découverts automatiquement.

### Reprendre la sélection du studio

Dans **… → Commande CLI**, la commande proposée exécute `compress` avec les vidéos cochées, le dossier de destination éventuel et un instantané des réglages. Le remplacement des originaux est toujours désactivé. La commande inclut des chemins locaux, à vérifier avant de la partager. Pour simuler le traitement, remplace `compress` par `estimate`. Les fichiers choisis sont énumérés explicitement. Pour automatiser un dossier évolutif, utilise son chemin et éventuellement `--recursive` ou `watch`.

Le studio cherche la CLI dans `bin`, puis à côté de son exécutable et enfin via `frametuck` sur le PATH. Avec l’installateur seul, installe la CLI séparément. Les instantanés sont enregistrés dans le sous-dossier `commands` du répertoire FrameTuck de configuration utilisateur (%APPDATA% sur Windows, ~/Library/Application Support sur macOS, $XDG_CONFIG_HOME ou ~/.config sur Linux). Les supprimer invalide les commandes associées.

## Copies, reprise et originaux

Par défaut, les copies sont enregistrées sous `_FrameTuck` à la racine analysée ou à côté du fichier explicite. `--output` désigne le dossier où créer cette arborescence. Les commandes compress et watch créent les dossiers manquants. Pour plusieurs racines et une sortie commune, un sous-dossier par origine distingue les fichiers homonymes.

Ctrl+C demande un arrêt propre. Relance la même commande de **copie** pour continuer le lot. Un fichier de sortie ordinaire non vide déjà présent est ignoré sans nouvel encodage ni contrôle du contenu. Une copie remplacée manuellement ou devenue obsolète doit être vérifiée séparément. Utilise une autre destination si les sources ont changé. Une vidéo interrompue repart du début. Évite les exécutions concurrentes sur les mêmes chemins.

**Seul `compress --replace-originals` autorise le remplacement.** Ce choix est incompatible avec une sortie personnalisée et la surveillance. Le programme vérifie les conflits avant de commencer, décode la copie et calcule les empreintes des deux fichiers. Chaque remplacement est indépendant. Une erreur ultérieure ne revient pas sur les fichiers déjà traités. Évite ce mode pour une tâche récurrente, car une nouvelle exécution pourrait recompresser un fichier remplacé.

Options pour `compress --replace-originals` uniquement, mutuellement exclusives :

- `--no-backup` remplace définitivement la vidéo après vérification. Ni sauvegarde, ni corbeille, ni restauration possible. Le résultat JSON contient `permanent: true` et `replacement: null`.
- `--backup-dir DOSSIER` désigne un dossier existant pouvant se trouver sur un autre disque. La sauvegarde est vérifiée avant le remplacement. Son journal enregistre le dossier source.
- Sans ces options, une sauvegarde est conservée à côté de la vidéo.

L’original sauvegardé reste dans `_FrameTuck/Originals/FrameTuck-…` près de la source. Le gain de taille affiché ne correspond donc pas à de l’espace libre récupéré. Garde le journal et les deux fichiers intacts. Pour restaurer un original, passe le **dossier** contenant sa sauvegarde et le journal à la commande suivante.

```powershell
& $ft restore "D:\Videos\_FrameTuck\Originals\FrameTuck-ABC123"
```

La conversion déplacée reste dans `_FrameTuck/Conversions`. Les changements d’extension et certaines sauvegardes nécessitent des liens physiques. Privilégie les copies sur un NAS.

## Automatiser

`--json` écrit un objet UTF-8 sur la sortie standard pour une commande ponctuelle. En surveillance, chaque ligne est un objet distinct, avec un premier événement `status=ready` puis un rapport par lot. Les rapports contiennent les chemins locaux. Garde-les privés ou masque les chemins avant de les partager.

| Code | Signification |
| --- | --- |
| 0 | Traitement réussi, sélection vide ou vidéos volontairement ignorées |
| 1 | Échec de traitement, même partiel, ou chemin inaccessible |
| 2 | Arguments ou profil invalides |
| 3 | FFmpeg ou FFprobe indisponible |
| 130 | Arrêt demandé |

Les rapports de lot comportent `exitCode`, `converted`, `estimated`, `skipped`, `failed`, `stopped`, `savingBytes` et `files`. Chaque fichier a un `status` stable parmi `converted`, `estimated`, `skipped`, `error` et `stopped`. Pour une estimation, consulte `result.accepted`, `result.estimated` en octets et `result.score`. Pour une copie, consulte `result.output` et `result.saved`. Les causes d’exclusion sont dans `result.reason`. Les erreurs générales possèdent un champ `error` et peuvent ne pas avoir de liste de fichiers.

### PowerShell et Planificateur de tâches

Exemple de script PowerShell 7 à lancer avec le compte qui a accès aux vidéos. Crée les dossiers de destination et de rapports avant le premier passage. Configure la tâche pour empêcher le chevauchement de deux exécutions.

```powershell
$ft = 'C:\Outils\FrameTuck\bin\frametuck.exe'
$rapport = & $ft compress 'D:\Imports' --recursive --smart --output 'E:\Copies' --json
$code = $LASTEXITCODE
$rapport | Set-Content -Encoding utf8 -LiteralPath 'E:\Rapports\dernier-lot.json'
exit $code
```

### Cron et NAS

Exemple d’une ligne de crontab à 2 h. Utilise un chemin absolu et un compte disposant des droits de lecture sur les sources et d’écriture sur la destination. Si FFmpeg est absent du PATH de cron, ajoute `--ffmpeg-dir`.

```cron
0 2 * * * /usr/local/bin/frametuck compress /mnt/videos --smart --recursive --gpu cpu --output /mnt/copies --json > /mnt/rapports/dernier-lot.json
```

### Surveillance continue

```sh
frametuck watch /mnt/imports --recursive --profile archive --output /mnt/copies --json
```

Un nouveau fichier doit rester non vide, de taille et de date de modification inchangées pendant 25 secondes. Pour les transferts susceptibles de faire une pause, utilise une extension temporaire puis renomme le fichier terminé. Chaque lot contient au plus 25 arrivées. `--once` quitte après le premier lot. En mode continu, une erreur de vidéo apparaît dans son rapport et la surveillance continue. Les vidéos déjà présentes au redémarrage sont ignorées. Utilise `compress` pour rattraper les arrivées pendant une interruption.

### Docker en mode CPU

Depuis la racine des sources, construis l’image et monte le dossier des vidéos en lecture seule. Cet exemple pour Linux suppose que les deux dossiers existent et que ton utilisateur peut écrire dans `/mnt/copies`.

```sh
docker build -t frametuck:1.8 .
docker run --rm --network none --user "$(id -u):$(id -g)" \
  -v /mnt/videos:/input:ro -v /mnt/copies:/output \
  frametuck:1.8 compress /input --output /output --recursive --smart --gpu cpu --json
```

L’image utilise FFmpeg fourni par Debian. Elle n’embarque pas l’interface graphique. Avec la version 1.7, sa construction et une conversion sur CPU ont réussi avec Podman sous Bazzite. Docker Engine reste à vérifier. Pour les GPU Intel, voir les [essais sur Arc A770](linux-intel.md) et la variante facultative `packaging/Dockerfile.intel`.

## Compiler sans le studio

```sh
cargo build --locked --release -p frametuck
cargo test --locked -p frametuck
```

Le binaire est `target/release/frametuck` avec l’extension `.exe` sur Windows. Aucun paquet Node, WebView ou Tauri n’est requis pour cette compilation. Pour le test de bout en bout avec Node et FFmpeg, exécute `npm run test:cli`. Définis la variable d’environnement `TEST_WATCH=1` pour inclure une arrivée réelle après le délai de stabilité.

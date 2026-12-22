## 1.18.0 · Raspberry Pi 4, ARM64

12 fichiers H.264 720p24 sans audio, 432,67 s, 505,60 Mo. FrameTuck exécuté sous Raspberry Pi OS avec FFmpeg 7.1.5+rpt2. Deux cœurs par affinité, un travail à la fois. SSIM mesuré hors chronomètre sur les fichiers terminés. Les profils ne visent pas tous la même qualité.

| Essai | Durée | Copies | Taille utile | SSIM moyen des copies |
| --- | ---: | ---: | ---: | ---: |
| 1.17 HEVC CPU | 1 806,97 s | 12 | 61,53 Mo | 0,9800 |
| 1.18 HEVC CPU éco | 1 812,67 s | 12 | 61,53 Mo | 0,9800 |
| FFmpeg H.264 V4L2 seul | 137,77 s | 12 | 113,71 Mo | 0,9615 |
| 1.18 H.264 V4L2 Q27 | 153,78 s | 12 | 113,60 Mo | 0,9619 |
| 1.18 H.264 automatique, gain 10 % | 153,38 s | 7 | 97,74 Mo | non mesuré |
| 1.18 H.264 V4L2, SSIM 0,96 et gain 10 % | 428,60 s | 4 | 319,97 Mo | 0,9851 |

Taille utile = copies retenues + sources des fichiers écartés. Aucun original remplacé. Le lot FFmpeg seul additionne les durées des lancements par fichier, le lot FrameTuck inclut le scan. Cinq copies grossissent si le gain minimal est désactivé. En H.264 Q27 deux vidéos passent sous 0,90. Le mode SSIM corrigé compare les images par rang pour éviter les décalages d’horodatage des extraits.

Conteneurs ARM64 Docker et AMD64 Podman vérifiés par conversion CPU. Sur ce Pi, les essais V4L2 en conteneur ont rencontré une erreur de multiplexage puis un blocage du pilote. Après redémarrage, la conversion matérielle native a réussi. Le support en conteneur du matériel du Pi reste expérimental. Le panneau SSH a été testé avec un transport simulé, les commandes d’estimation sur le Pi via la connexion de maintenance.

## 1.17.0 · Windows x64, RTX 3090 et AMD

16 lots de 12 vidéos, 505,60 Mo, 720p24. HEVC MP4, cible VMAF 92, CUDA, apprentissage figé et plafond CPU de 20 %. 192 copies vérifiées (codec, résolution, nombre d’images et empreintes des flux vidéo). Aucun repli CUDA signalé. Onze lots avec le candidat ou la référence, puis cinq avec le paquet final ou la référence. Comparaisons CLI sans la régulation du studio.

| Passage de fin de série | Secondes | Mo | VMAF moyen |
| --- | ---: | ---: | ---: |
| 1.16.3 Stockage | 111,57 | 71,00 | 93,50 |
| 1.17 Stockage | 111,60 | 71,00 | 93,50 |
| 1.16.3 Fixe | 99,20 | 82,80 | 93,78 |
| 1.17 Auto | 96,81 | 74,76 | 93,50 |
| 1.16.3 NVENC ×2 | 97,15 | 71,61 | 94,15 |
| 1.17 NVENC ×2 | 107,23 | 71,61 | 94,16 |

Sur trois essais, Auto varie de 96,81 à 104,94 s et de 74,76 à 80,99 Mo. Le premier essai Stockage 1.16.3 a pris 152,05 s. Les autres applications et la charge GPU ne sont pas contrôlées. Aucune accélération générale démontrée. La calibration à qualité fixe sur une vidéo recommande deux tâches en double GPU. Les mesures de puissance NVIDIA incluent les autres processus, sans mesure électrique AMD.

## 1.16.3 · Linux Intel

Bazzite, Podman, Intel Arc A770, VA-API, FFmpeg 8.0.1. Conversion HEVC de 4 secondes de mire H.264 en 640 × 360. Entrée de 1 957 546 octets, copie de 419 906 octets. Ce test vérifie la chaîne matérielle, sans mesurer la qualité sur des vidéos réelles. SSIM disponible, VMAF absent de cette image. Docker sur Synology et macOS restent à vérifier.

# FrameTuck 1.14.0 · validation locale du 19 décembre 2026

Douze fichiers distincts, 432,67 s et 505,60 Mo. Sources locales de démonstration des Dolomites, vidéos [Blender](https://download.blender.org/demo/movies/) et [Samplelib](https://samplelib.com/sample-mp4.html), préparées en H.264 720p24 sans audio. Huit autres extraits provenant de quatre films ont servi à la calibration, une fois par carte (55,07 s pour la RTX, 58,30 s pour l’AMD). Les mesures calibrées utilisent ces seize observations figées. Aucun fichier de test ne contribue à cette base.

CLI, HEVC standard Q27, VMAF CUDA 92 Équilibré, deux tâches et deux threads, décodage CPU, plafond CPU du lanceur à 20 %, croissance des fichiers autorisée. Temps mesuré du lancement au rapport, essais des GPU inclus. Les mesures de la 1.13 proviennent du binaire précédent exécuté sur le même lot. Chaque passe est un chronométrage individuel. La charge du PC a varié et les mesures de temps ne permettent pas d’isoler un gain causal.

| Répartition | Historique | Temps (s) | Mo | VMAF moyen | Fichiers AMD | Encodages complets |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1.13 fixe | non | 170,46 | 71,69 | 93,37 | 5 | 14 |
| 1.14 fixe | non | 156,45 | 72,38 | 93,21 | 8 | 13 |
| 1.14 fixe, contrôle | non | 273,00 | 84,55 | 94,02 | 4 | 12 |
| 1.14 fixe | oui | 120,07 | 79,43 | 93,45 | 8 | 13 |
| Équilibré | non | 387,61 | 71,65 | 93,17 | 7 | 13 |
| Équilibré | oui | 228,22 | 79,13 | 93,66 | 7 | 13 |
| Performance | oui | 137,69 | 72,38 | 93,22 | 8 | 13 |
| Stockage | oui | 138,58 | 71,00 | 93,50 | 5 | 13 |
| RTX seule | non | 251,30 | 71,61 | 94,16 | 0 | 12 |
| RTX seule | oui | 118,58 | 71,61 | 94,16 | 0 | 12 |

Chaque moyenne donne le même poids aux douze fichiers. Les 120 sorties ont conservé la définition et le nombre d’images et passé le seuil mesuré une image sur douze. Le minimum observé est 92,115. Les deux lots RTX ont des empreintes de flux identiques fichier par fichier malgré la variation des durées. Une seule correction a été appliquée sur les 60 conversions de test avec historique, sans changer Q. Les affectations des GPU ont varié selon le moment où chaque tâche se libérait. Aucun bénéfice de la calibration sur ce lot n’est établi. La répartition fixe reste le choix par défaut.

## Historique 1.13.0 · validation locale du 19 décembre 2026

Les deux mêmes sources sans audio (Big Buck Bunny 117,67 s en 1080p et Tears of Steel 119 s en 1920 × 800) totalisent 110,20 Mo. HEVC standard, départ Q27, 2 tâches, 2 threads par tâche, décodage CPU, plafond CPU du lanceur à 20 %. Seuil moyen 92, gain minimal de 10 % en double GPU, croissance autorisée sur encodeur unique. Un chronométrage par configuration, du lancement de la CLI au rapport. Les temps de référence viennent des rapports 1.12 conservés. Une calibration désigne le deuxième passage après apprentissage sur les deux mêmes sources.

| Encodeur | 1.12 | 1.13 Équilibré sans historique | 1.13 avec historique | VMAF par vidéo à flux identiques |
| --- | --- | --- | --- | --- |
| RTX 3090 | 133,27 s · 42,97 Mo | 53,68 s · 52,72 Mo | 53,43 s · 42,97 Mo | 92,225 / 92,722 |
| RTX + Radeon | 155,03 s · 56,41 Mo | 47,24 s · 63,06 Mo | 48,15 s · 56,41 Mo | 92,225 / 93,630 |
| Radeon | 205,02 s · 71,79 Mo | 55,72 s · 71,79 Mo | non mesuré | 93,424 / 93,630 |

Les empreintes SHA-256 des paquets vidéo correspondent aux sorties 1.12 pour la RTX et le duo après calibration, et pour Radeon dès le premier passage. Avec la RTX sans historique, les scores CPU sont de 93,957 et 93,542. En double GPU sans historique, ils sont de 93,957 et 93,630. La Radeon produit 39,09 Mo pour l’animation de 37,03 Mo. Cette copie serait refusée avec un gain minimal positif.

La RTX calcule VMAF CUDA même pour l’encodeur AMD. Pendant les essais avant correction de l’arrondi, sur les mêmes flux Q29 et Q30 avec NVENC, le lot a pris 70,94 s avec calcul CPU, 53,57 s avec CUDA et 34,19 s en Rapide avec CUDA sans contrôle final. Ces durées incluent les étapes communes. Vérification indépendante hors chronométrage par libvmaf CPU une image sur douze et SSIM sur toutes les images, avec réutilisation des mesures par empreinte. Écart absolu CUDA/CPU inférieur à 0,01 point ici. Les résultats ne prédisent ni les performances hors plafond CPU ni celles de nouveaux films. Voir [le module CUDA](vmaf-cuda.md).

## Historique 1.12.0 · validation locale du 18 décembre 2026

## Périmètre

| Plateforme | Livraison | Vérification |
| --- | --- | --- |
| Windows x64 | Studio portable, CLI et installateur NSIS non signés | Moteur, WebView2, FFmpeg et paquet extrait vérifiés sur le PC de développement. Installation et désinstallation complètes à tester sur un profil propre. |
| macOS | Configuration Tauri pour .app et .dmg | Construction et exécution natives à réaliser. Aucune signature ni notarisation. |
| Linux x86-64 | CLI 1.7 de test et images Podman | [Intel Arc A770 sous Bazzite](linux-intel.md) avec H.264, HEVC et AV1 sur Quick Sync et VA-API. Bureau Tauri et paquet .deb à vérifier. |

L’application utilise le sélecteur natif IFileOpenDialog de Windows, osascript sur macOS ou Zenity sur Linux. La saisie du chemin absolu reste disponible. L’ouverture des copies nécessite Explorer, open ou xdg-open. Sur macOS, la recherche de FFmpeg et FFprobe couvre aussi /opt/homebrew/bin, /usr/local/bin et /opt/local/bin.

## Résultats sur Windows

Configuration de cette vérification avec Rust 1.100.1, Node 25.9.0, Tauri 2.13.0 et FFmpeg 8.1. Les médias d’essai sont synthétiques. Aucune bibliothèque personnelle n’a servi aux tests.

- 36 tests Rust réussis, avec `TEST_GPU=1`, `TEST_HDR=1` et `TEST_VMAF=1`. Ils couvrent l’exclusion mutuelle des lots, les options invalides, les conversions et annulations, les formats et plafonds, l’estimation SSIM et le cache, les pistes, la stabilité des arrivées et les lots imbriqués. Ils contrôlent aussi les sorties existantes, les sources modifiées et la conservation des octets des originaux.
- Les nouveaux tests couvrent les fichiers seuls, les doublons, les chemins de dossiers différents, la protection des sorties, les anciens profils, les niveaux d’effort et une conversion qui augmente le poids. Les paramètres rapide, standard, approfondi utilisent respectivement p3/p5/p7 pour NVENC, speed/balanced/quality pour AMF, veryfast/fast/slow pour x264 et x265 et CPU-used 8/6/4 pour libaom. À effort standard, le réglage AMF et celui d’AV1 changent par rapport à la 1.0. Les sorties déjà présentes restent protégées.
- Le test de volume utilise 53 vidéos compatibles, un fichier illisible, quatre sous-dossiers de sortie à ignorer et un fichier sans extension vidéo. Après constitution de la référence avec une vidéo, les 53 arrivées suivantes, fichier invalide compris, sont réparties en groupes de 25, 25 et 3. Les identifiants sont vérifiés après chaque passage.
- Des conversions réelles ont utilisé NVENC et AMF, séparément et simultanément. H.264 et HEVC ont été testés sur ces GPU et sur processeur, AV1 sur processeur. Les tests de pistes contrôlent notamment le nombre de canaux AAC, la langue conservée, le sous-titre MP4 et l’extraction.
- Formatage et Clippy sans avertissement. L’interface sous Edge sans fenêtre utilise un pont Tauri simulé, en 1160 × 760 et 900 × 600. Les vérifications portent notamment sur la sélection, la reprise, les profils, les dix langues et le sens de lecture, les pistes et la surveillance avec ou sans lancement automatique.
- Dans une WebView2 masquée avec un profil isolé, le test natif utilise le moteur réel. Le test envoie un événement de dépôt Tauri depuis Rust avec un fichier synthétique, vérifie que lui seul est chargé et que la surveillance est indisponible, puis passe en mode dossier. Il ouvre la surveillance, vérifie le changement de langue, les encodeurs, l’estimation, l’aperçu et le lot en parallèle. Avec H.264, Q24 et SSIM ≥ 0,93, un extrait a mesuré 0,979 et l’autre 0,916. Le premier fichier a produit une copie 21,1 Mio plus petite, le second a été écarté. Ces valeurs dépendent des sources et des pilotes.
- La commande `--check` de la version portable et de l’exécutable extrait de NSIS a réussi. Le contenu extrait correspond au portable après prise en compte des trois octets du marqueur de paquet Tauri, UNK pour le portable et NSS pour NSIS.

## Cible VMAF 92 de la 1.12.0

Même lot que le comparatif de qualité précédent. Deux extraits vidéo seuls de Big Buck Bunny (117,67 s, H.264 1920 × 1080) et Tears of Steel (119 s, VP8 1920 × 800), 110,20 Mo au total. CLI Windows locale, budget CPU 20 %, décodage CPU, HEVC MP4, vitesse standard, départ Q27, dimensions inchangées. Un passage chronométré par configuration, incluant le démarrage, les extraits, toutes les tentatives et la vérification. Double GPU avec gain minimal de 10 %. Les configurations à un seul GPU autorisent les copies plus grandes pour rendre leur coût mesurable. Ces mesures concernent ce lot et ne comparent pas les pilotes à qualité strictement identique.

| Encodeurs | Tâches | Temps du lot | Taille totale | Gain |
|---|---:|---:|---:|---:|
| NVENC | 1 | 164,42 s | 42,97 Mo | 61,0 % |
| NVENC | 2 | 133,27 s | 42,97 Mo | 61,0 % |
| AMF | 1 | 214,93 s | 71,79 Mo | 34,8 % |
| AMF | 2 | 205,02 s | 71,79 Mo | 34,8 % |
| NVENC + AMF | 2 | 155,03 s | 56,41 Mo | 48,8 % |

NVENC a retenu Q31 pour les deux films, avec 92,22 et 92,72. AMF a retenu Q25 puis Q27, avec 93,42 et 93,63. Le lot double a affecté l’animation à NVENC et le film à AMF. La copie AMF de l’animation a dépassé l’original, 39,09 Mo contre 37,03 Mo. Le seuil de gain par défaut l’écarte. Avec la cible à 92, Q26 sur AMF donnait 91,962 et a été écarté sans arrondir.

Les estimations sur extraits peuvent diverger sensiblement du fichier complet. Le contrôle final l’emporte. Le test CPU de `tests/test-formats.mjs` vérifie la qualité mesurée, le gain minimal et la conservation de la source lorsque libvmaf est disponible. Les tests CLI et les profils couvrent les combinaisons incompatibles et le profil partagé.

## Débit Windows de la 1.11.0

Mesure de référence sur le moteur de lot de la 1.10.1, avant ajout du comparateur. Quatre fichiers de 20 secondes en local, deux H.264 1080p et deux HEVC 2160p obtenus en répétant deux fois les clips de démonstration décrits ci-dessous. Le 2160p est agrandi. Conversion HEVC Q27 sans filtre, `--limit 0 --threads 2 --min-gain -1`, budget CPU 20 %. Trois passages, ordre inversé au deuxième. Les 144 conversions ont rendu une sortie. Médianes en secondes, démarrage et écriture compris.

| Encodeur et tâches | Décodage CPU | Décodage GPU |
|---|---:|---:|
| NVENC × 1 | 20,773 | 20,156 |
| NVENC × 2 | 19,371 | 18,871 |
| NVENC × 3 | 18,921 | 18,944 |
| NVENC × 4 | 19,016 | 19,114 |
| AMF × 1 | 17,709 | 29,132 |
| NVENC + AMF | 13,453 | 14,821 |

Avec CUDA, deux tâches occupent en moyenne 96 % de NVENC et 23 % de NVDEC contre 95 % et 22 % avec quatre tâches. Le pic médian de mémoire occupée sur la carte passe de 5 088 à 5 879 Mio. Relevés globaux NVIDIA toutes les 350 ms, autres activités du PC comprises. Un premier essai CPU → NVENC à 36,798 s est inclus dans la médiane. Le mode double GPU affecte une tâche à chaque carte puis distribue le reste selon les disponibilités. La répartition et le poids total peuvent varier. Ce lot court ne prédit pas les performances sur un NAS ou sur une source 4K native.

### Contrôles de la 1.11

Sur le même lot de 80 secondes avec la file finale de la 1.11, trois essais par réglage ont donné les médianes suivantes. Les deux cartes commencent par les fichiers au coût estimé le plus élevé. Elles se partagent les fichiers suivants selon leur disponibilité.

| Réglage | Durée médiane |
|---|---:|
| NVENC × 2, CUDA | 19,123 s |
| AMF × 4, décodage CPU | 17,737 s |
| NVENC + AMF, décodage CPU | 14,865 s |
| NVENC + AMF, décodage matériel | 13,496 s |

Le dernier réglage a pris 13,496 s, 13,653 s et 12,963 s. Sur ce lot, il économise 24 % de temps par rapport à AMF × 4 et 29 % par rapport à NVENC × 2. La médiane avec décodage CPU a augmenté par rapport à la série de référence. L’ordre ne garantit donc pas un gain dans tous les cas.

La commande `benchmark` appliquée à Mouvement (H.264 1080p, HEVC Q27 en sortie, décodage CPU) a recommandé le mode double GPU en 1 507 ms pour quatre extraits virtuels. À quatre tâches, AMF a pris 1 892 ms et NVENC 2 306 ms. L’extrait réduit ne mesure pas les entrées et sorties d’un dossier entier.

Sur le clip HEVC 2160p réduit à 1080p, NVENC Q27, médiane de trois essais, le décodage et la réduction CUDA ont pris 1,554 s contre 3,335 s sur CPU avec le même encodeur. Fichier de 7 833 626 contre 7 627 607 octets. SSIM sur les 300 images de chaque résultat face à une référence réduite par le filtre logiciel de FFmpeg, 0,981365 et 0,982163 respectivement. Cette référence favorise le filtre logiciel. Le test modifie à la fois le décodage et la réduction.

## Vérifications de la 1.10.1

Sur Windows avec les exemples et les deux GPU, exécuter `cargo test --locked --bin squeeze-video dual_decoder_benchmark -- --ignored --nocapture` pour contrôler les quatre chemins et le redimensionnement CUDA et le refus des filtres combinés. Test matériel facultatif.

Médianes de trois conversions CLI par combinaison, en secondes, lancement et écriture compris. Source de dix secondes à 30 i/s, exemple Mouvement et sa copie agrandie en HEVC 4K. Sortie HEVC Q27 sans redimensionnement, une tâche, budget CPU 20 %. Pilotes Radeon 32.0.13066.12 et RTX 3090 32.0.16.2140.

| Entrée | CPU → AMF | D3D11VA → AMF | CPU → NVENC | CUDA → NVENC |
|---|---:|---:|---:|---:|
| H.264 1080p | 1,456 | 1,960 | 1,440 | 1,487 |
| HEVC 2160p | 3,557 | 5,717 | 4,203 | 4,186 |

Ces durées dépendent des pilotes, du contenu et des réglages. Elles ne mesurent pas la qualité à débit égal. Les deux sources diffèrent aussi par leur codec.

## Vérifications de la 1.10.0

Exécuter `node tests/test-scan.mjs bin/frametuck.exe` sur Windows. Le test isole les réglages, vérifie le premier passage, la réutilisation, une modification, une entrée endommagée et la désactivation du cache. Le temps moteur exclut le lancement, les miniatures et le rendu. Les essais CPU ne valident pas les pilotes de décodage matériel.

## Vérifications de la 1.9.0

- `node tests/test-formats.mjs bin/frametuck.exe` produit ses propres sources temporaires. FFmpeg décode les sorties. Le test vérifie AV1 et VP9 avec Opus, la conversion SubRip vers WebVTT, MOV, une vidéo portrait avec et sans réencodage et la restauration octet par octet après remplacement en WebM ou MOV. Les empreintes des flux H.264 et AAC d’un remux MP4 vers MOV sont comparées séparément.
- Les sources SDR, PQ et HLG en 10 bits sont converties en HEVC sur CPU. FFprobe contrôle format de pixel, primaires, matrice et transfert sur image décodée, ainsi que les valeurs de mastering et de luminosité de la source HDR10. Le test Rust avec `TEST_HDR=1` ouvre la miniature, les images de comparaison et les deux extraits vidéo SDR.
- Trois rotations (90°, 180°, 270°) ont été contrôlées avec le profil MOV sur processeur. La comparaison SSIM des images affichées de ce motif synthétique donne respectivement 0,9938, 0,9935 et 0,9936. Un fichier avec des métadonnées de mastering sans transfert HDR reconnu est refusé.
- Le studio Windows lancé dans un dossier de test avec `portable.ini` crée son stockage local sous `FrameTuckData/WebView/EBWebView`. La CLI dans un sous-dossier `bin` lit un profil partagé via le marqueur et le dossier FrameTuckData. Les tests d’interface passent d’un format à l’autre et contrôlent les réglages désactivés et les options numériques.
- Les sources synthétiques vérifient le traitement des signaux et la structure des fichiers. Les écrans HDR, les enregistrements de téléphones réels et les métadonnées qui changent au-delà des premiers paquets nécessitent encore des tests. Aucune exécution native Linux ou macOS de cette version.

## Vérifications de la 1.8.1

- Le test Windows crée les deux sélecteurs COM sans les afficher. Il contrôle les options fichier et dossier, la sélection d’un chemin de système de fichiers et la conservation du dossier courant. La navigation manuelle dans l’Explorateur reste à confirmer.
- Le test de démarrage en WebView2 a détecté le français de Windows et un moteur opérationnel. L’analyse, la conversion puis la restauration d’un original synthétique ont réussi dans un profil de test distinct.
- Les essais sous Edge simulent un premier lancement en portugais, une préférence système arabe et une préférence personnelle française. Ils couvrent le changement de thème à chaud, les chemins avec guillemets, le collage d’un chemin réseau, l’annulation sans analyse, les outils manquants, un mauvais dossier et la reprise de l’analyse après configuration. Aucune installation externe n’est lancée pendant ces essais.
- Le test de persistance du dossier des outils utilise un répertoire temporaire, sans modifier la configuration personnelle.

## Vérifications de la 1.8.0

- Tests Rust répartis entre le bureau (24), la bibliothèque partagée (7) et la CLI (1). Les tests de profil couvrent les fautes de frappe, doublons, champs de remplacement ou de destination, versions incompatibles, limites et collisions avec les identifiants intégrés. Un fichier invalide n’empêche pas d’utiliser ses voisins valides.
- Le test de la CLI compare les chargements par nom, chemin `.ftprofile` et ancien fichier JSON. Le test du studio couvre les contrôles de premier lancement, l’ajout et le retrait d’un dossier partagé, la préparation d’une commande et la sélection. La WebView native vérifie également le rejet d’un profil erroné et la génération d’une commande en mode copie avec un instantané isolé.
- Un essai avec un répertoire de configuration temporaire a chargé **Archive 96** par son nom dans la CLI. Un second essai a utilisé le fichier de réglages créé dans la WebView pour compresser **01 - Mouvement.mp4** avec NVENC. Le décodage intégral de la copie a réussi et le SHA-256 de la source est resté identique.
- Le paquet Windows est construit avec des chemins de compilation remappés. Le contrôle local recherche le nom de l’utilisateur, son dossier personnel et le répertoire du projet dans le portable, la CLI et le programme extrait de l’installateur. Les rapports d’activité JSON peuvent contenir des chemins locaux.
- La [présentation HyperFrames](../packaging/film/README.md) utilise les quatre plans fixes de démonstration. La piste vidéo contient 900 images à 30 images/s en 1 920 × 1 080. Le son original est en AAC stéréo à 48 kHz. Le décodage complet du MP4 a réussi.
- Sur Windows, `cargo check` vérifie la CLI pour les deux cibles macOS. Les résultats Linux documentés concernent la 1.7. Aucun essai de la 1.8 sur un NAS ou sur un système macOS natif.

## Vérifications de la 1.7.0

- Tests Rust répartis entre le binaire desktop (23), la bibliothèque partagée (4) et la CLI (1). Le test de surveillance vérifie également une disparition suivie d’une nouvelle arrivée au même chemin.
- Le test `tests/test-cli.mjs` utilise une mire H.264 temporaire et un fichier illisible. Il vérifie la sortie JSON, les erreurs, le filtrage des sous-dossiers, l’estimation SSIM, deux conversions simultanées, le saut des copies présentes, une destination vide, la limite de 1 Mo, les profils importés et la restauration octet par octet. Avec `TEST_WATCH=1`, la CLI de diffusion a traité une nouvelle vidéo après le délai de stabilité.
- Sur les vidéos de démonstration, `estimate Essai --recursive --smart --json` a estimé trois vidéos et ignoré la mire compacte. Un autre lot en H.264 avec `--gpu dual --min-gain 0` a traité Mouvement avec NVENC et Couleurs avec AMF. Les deux copies ont passé un décodage complet. Leur taille cumulée était inférieure de 27 155 705 octets à celle des deux sources. Les empreintes des sources sont restées identiques.
- Un événement Windows Ctrl+Pause envoyé au groupe d’un encodage CPU en cours a produit le code 130 et aucun fichier partiel. La relance en mode copie se base sur les chemins des sorties ordinaires non vides. Elle ne vérifie pas le contenu d’une ancienne copie.
- L’arbre Cargo de `frametuck` compilé seul exclut Tauri et la WebView. `cargo check` a réussi pour les cibles macOS Intel et Apple Silicon depuis Windows. La CLI Linux et les images CPU et Intel ont ensuite été vérifiées sous Podman sur un second poste. L’exécution native sur Mac et les essais avec Docker Engine restent à réaliser.

## Ajouts vérifiés pour la 1.6.0

- [Parcours illustré](../design-qa.md). Le test initial sur la 1.5 revenait au premier fichier après le passage par la liste. La suite actuelle conserve l’identifiant, l’instant et l’aperçu. Elle vérifie aussi que le choix d’une autre vidéo dans la liste ne modifie pas les cases cochées.
- Le test d’interface ouvre les réglages, vérifie que le lecteur est utilisable, compare un deuxième profil et applique le résultat. Un compteur contrôle la réutilisation de la paire d’images lorsque la vidéo, la position et les paramètres sont identiques.
- Le pont de test simule la sélection d’une destination et l’ouverture du dossier de sortie. Il vérifie la désactivation du remplacement en présence d’une destination personnalisée et le retour à la destination par défaut. Le gestionnaire de fichiers réel reste à vérifier sur chaque système.
- La fenêtre native Windows vérifie le passage Studio → Liste → Studio, l’ouverture du comparateur avec un véritable échantillon FFmpeg et la lecture. Les tests de conversion et de restauration ont été rejoués sur les vidéos synthétiques. Le journal du dernier lot indique une copie et une vidéo écartée. 22,14 Mo et 21,1 Mio expriment le même gain potentiel arrondi dans deux unités différentes.

## Ajouts vérifiés pour la 1.5.0

- [Comparaison visuelle de la 1.5](vision/side.png) sur le studio à 1 487 × 1 058, 1 200 × 800 et 920 × 620. Les captures utilisent des données simulées pour conserver la même composition. Les deux thèmes et les dix langues font partie des contrôles d’interface.
- Les tests du studio couvrent les vignettes, la sélection indépendante, les trois profils, le changement de position, l’invalidation d’une estimation, les paramètres de sortie, le retour à la file et le signalement d’une taille incorrecte.
- Le test natif Windows utilise FFmpeg pour encoder un aperçu H.264 sur processeur, revenir à l’original et lire un extrait dans WebView2. La suite vérifie ensuite la comparaison de profils, l’encodage, le remplacement et la restauration dans un répertoire temporaire.
- Les quatre vidéos du dossier Dolomites contiennent des images fixes. Elles servent à examiner l’interface et ne conviennent pas pour mesurer une compression représentative de vidéos en mouvement. Les essais de conversion utilisent les séquences synthétiques animées du dossier Essai.

## Ajouts vérifiés pour la 1.4.0

- Tests Rust sur vidéos synthétiques. Le même jeu de passages est utilisé avec deux réglages CPU. Les mesures de luminance et variation temporelle, le temps mesuré, le minimum SSIM et l’ouverture de l’aperçu à l’instant demandé sont contrôlés. Les tests de pistes couvrent les effets attendus et constatés. Un aller-retour MKV → MP4 → MKV vérifie la conservation d’un chapitre nommé.
- Les erreurs « disque plein » et « liens physiques indisponibles » sont injectées au moment de publier le fichier. Les deux modes de changement de nom conservent les octets initiaux. Un test ignore volontairement le reçu d’historique après le renommage, reconstruit le lien depuis le journal, refuse une version modifiée puis restaure l’original. Ce scénario ne reproduit pas une coupure de courant physique.
- Les tests du rapport vérifient l’absence des chemins, des erreurs brutes et des noms de médias injectés. La détection des versions compare localement des étiquettes valides, identiques, invalides ou de préversion. Le test de navigateur couvre la vérification à la demande sur une réponse simulée, sans appel au service distant.
- L’interface de test simule la sélection par lot, une sauvegarde absente, une corbeille indisponible, une restauration partielle, la reconnexion, les relevés d’espace, les notifications, l’exclusion des cas risqués, le diagnostic et l’accès au passage le plus faible. Les tests Rust et WebView ne placent aucun fichier dans la corbeille réelle et n’émettent aucune notification sur le bureau.
- Sous WebView2, le scénario natif vérifie l’aperçu du diagnostic, deux profils sur un témoin, les relevés du volume, le remplacement, la relecture du journal et la restauration par le gestionnaire. Les quatre captures du guide illustrent des données synthétiques.
- Les interfaces du système restent à tester manuellement sur des fichiers jetables. Windows utilise [IFileOperation](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags) et Windows PowerShell, macOS utilise Foundation et osascript, Linux utilise [GIO](https://docs.gtk.org/gio/method.File.trash.html) et notify-send. curl sert uniquement à la vérification manuelle. Aucune publication GitHub réelle n’a servi aux tests.

## Ajouts vérifiés pour la 1.3.4

- Cinq tests Rust couvrent la récupération octet pour octet, le changement de conteneur, les collisions avant et pendant l’opération, la modification du fichier ou de la sauvegarde, l’annulation avant remplacement, un fichier temporaire invalide et l’absence de gain. Un profil désérialisé ne peut pas activer le remplacement.
- L’interface de test vérifie l’option initialement décochée, la destination personnalisée incompatible, l’estimation sans remplacement, l’annulation du bilan, la confirmation, le rechargement puis la restauration. Le test WebView Windows remplace une vidéo temporaire de l’essai, change son extension de MKV à MP4, restaure l’original et conserve la conversion.
- Les remplacements utilisent des liens physiques et des renommages sur le même système de fichiers. Un changement d’extension comporte plusieurs opérations. Une panne peut laisser les deux noms présents. Pour les sauvegardes créées en 1.3.4, une interruption avant l’écriture de l’historique peut demander une récupération manuelle dans `_SqueezeVideo/Originals`. Les fichiers sur volumes réseau et la coupure de courant restent à tester. Évite les écritures concurrentes sur les mêmes vidéos.

## Ajouts vérifiés pour la 1.3.3

- Deux dossiers de même nom, deux chemins identiques dans la sélection et deux fichiers homonymes. Le test utilise deux encodages concurrents vers une destination commune, contrôle les deux copies et vérifie que la deuxième exécution les laisse intactes.
- Deux aperçus MP4 sont décodés intégralement. Le contrôle porte sur les cinq dernières secondes d’une mire de six secondes, avec recadrage carré et réduction à 12 images/s du second extrait. Le calcul facultatif VMAF fonctionne avec le binaire FFmpeg de Chocolatey sur cet ordinateur.
- La WebView Windows masquée charge deux vidéos de comparaison, vérifie les pistes de lecture puis termine un lot NVIDIA + AMD. Les essais de lecture sont muets. L’alignement temporel repose sur la lecture synchronisée et une correction de dérive, sans garantie d’affichage à l’image près.
- Les essais AV1 de 30 images ont échoué sur NVENC, AMF et Quick Sync sur cet ordinateur. L’encodage AV1 logiciel et le repli automatique ont fonctionné. Quick Sync, VA-API et AV1 matériel ont ensuite été vérifiés sur l’Arc A770 sous Linux. VideoToolbox reste à valider sur Mac.
- L’interface de test simule la sélection et l’échange de profils JSON, la réorganisation, le retrait, les préférences persistantes, les alertes d’espace disque et la reprise ciblée. Le test d’annulation du compte à rebours utilise un pont simulé. Les versions de test bloquent l’extinction réelle.
- Les captures de la documentation montrent des données d’interface synthétiques. Les chiffres affichés par ces captures ne constituent pas un banc d’essai.

## Ajouts vérifiés pour la 1.2

- Le test de profondeur compare l’analyse locale et récursive, puis vérifie qu’une nouvelle vidéo située dans un sous-dossier est ignorée en surveillance de la racine seule. Il contrôle la destination externe, l’arborescence et la conservation de la source.
- Une source synthétique de 640 × 360 à 30 images/s est recadrée en 360 × 360 à 15 images/s. Le résultat et l’aperçu ont les dimensions attendues. Un plafond de 60 images/s n’augmente pas la cadence.
- Le mode MP4 exact a produit un fichier de 1 000 000 octets. FFmpeg a décodé la totalité de la copie sans erreur. Le test vérifie aussi le plafond décimal, un format incompatible avec le mode exact et un conflit avec le gain minimal.
- Le test natif compare deux profils, applique Discord, vérifie le bilan sur deux fichiers et rétablit les réglages du lot de contrôle. Les tests de navigateur ajoutent un troisième profil, permutent les sélecteurs A/B, vérifient l’absence de lancement automatique, l’alerte de faible débit et la reprise de la destination.
- L’avertissement de débit est une heuristique sous 0,045 bit par pixel et par image après transformation. Le débit visé réserve 7 % de marge et soustrait les autres pistes. Le type de scène et le codec peuvent changer la qualité réelle. Les cadences variables sont traitées selon la moyenne indiquée par FFprobe.

## Reconstruire localement

Depuis le répertoire contenant Cargo.toml, avec Rust stable récent et les composants rustfmt et clippy, Node 22, npm, FFmpeg et FFprobe. Les tests CPU requièrent notamment libx264, libx265, libaom-av1, AAC, lavfi et le filtre SSIM. Prévoir les outils de compilation de la plateforme.

- Windows utilise les outils C++ MSVC, le SDK Windows et WebView2.
- macOS utilise les outils développeur Xcode et la WebView du système.
- Sous Ubuntu 24.04, prévoir notamment build-essential, pkg-config, libwebkit2gtk-4.1-dev, libayatana-appindicator3-dev, librsvg2-dev, patchelf, libssl-dev, ffmpeg et zenity.

```sh
npm ci
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features smoke -- -D warnings
cargo test --workspace --locked
npm run test:cli
npm run build:cli
npm test
npm run build
```

Le test d’interface attend Edge. Définir la variable d’environnement `BROWSER_CHANNEL=chrome` pour utiliser Chrome installé. Le test démarre un serveur temporaire sur la boucle locale et l’arrête à la fin. L’application livrée embarque son interface. Elle ne nécessite pas ce serveur.

Sous Windows, `.\packaging\verify.ps1 -Native -Gpu` regroupe les contrôles avec les deux GPU. Omettre `-Gpu` sur une machine sans NVENC et AMF fonctionnels. La fonction de test `smoke` est réservée à l’intégration. Le script utilise un profil WebView distinct et écrit la trace dans `target/integration.log`. Revenir à `cargo build --locked` pour un exécutable de développement normal. La commande `node packaging/demo.mjs` génère les quatre exemples manquants sans écraser ceux déjà présents.

`npm run test:formats` construit la CLI et exécute les essais de formats avec FFmpeg, FFprobe, libx264, libx265, libvpx, libaom et libopus. Pour inclure les aperçus HDR dans les tests Rust, définir `TEST_HDR=1` avec les filtres zscale et tonemap disponibles.

`npm run build` appelle le CLI Tauri du projet et produit un paquet local pour l’hôte dans `target/release/bundle`. Le premier passage peut télécharger des outils de construction. Le workflow [desktop.yml](../.github/workflows/desktop.yml) prépare des contrôles sur les trois systèmes si le projet est ultérieurement hébergé. Il s’applique aux propositions de modifications, aux envois sur main ou master et aux lancements manuels. Les archives CI sont réservées au lancement manuel. Il n’a pas été exécuté à distance. Il ne crée aucune publication GitHub.

## Former les archives Windows

Après les deux constructions, copier `target/release/squeeze-video.exe` vers `FrameTuck.exe` et `target/release/frametuck.exe` vers `bin/frametuck.exe`. Conserver une copie de la version précédente. Placer l’installateur et le film dans `releases` sous les noms `FrameTuck-1.12.0-Windows-x64-Setup.exe` et `FrameTuck-1.8.0-Presentation.mp4`. La recette complète nécessite également les clips et lanceurs du paquet Examples, extraits à la racine du projet. Les quatre paysages ne sont pas inclus dans les sources.

Sous PowerShell 7, exécuter `.\packaging\package-windows.ps1 -MediaVersion 1.8.0`. Le film et le ZIP Examples de la version 1.8.0 sont réutilisés tels quels depuis `releases`. Le script reconstruit les ZIP de la version courante, contrôle chaque entrée par SHA-256, vérifie les programmes extraits et estime les vidéos du lot Essai. Le fichier d’empreintes couvre les quatre ZIP, le film et l’installateur.

## Vérifier les livrables

Dans le dossier `releases`, comparer les empreintes des fichiers avec `SHA256SUMS-1.12.0.txt`. Sous PowerShell, utiliser `Get-FileHash -Algorithm SHA256 -LiteralPath 'nom-du-fichier'`. Le portable se lance une fois l’archive extraite. Pour contrôler un installateur reconstruit, extraire son fichier `squeeze-video.exe` avec 7-Zip, puis exécuter `node packaging/check-installer.mjs chemin/vers/squeeze-video.exe` depuis la racine du projet. Ce contrôle compare le programme avec le binaire compilé dans `target/release` et appelle les deux programmes avec `--check`.

## Contrôles encore manuels

Vérifier le geste de glisser-déposer depuis l’explorateur de chaque système et les sélecteurs natifs. L’injection d’un événement dans la WebView vérifie le traitement du dépôt par l’application. Elle ne reproduit pas l’action physique dans le gestionnaire de fichiers. Le test d’interface vérifie la présence des traductions et le changement de langue. Une relecture par des locuteurs natifs reste utile, surtout pour les termes techniques. Les erreurs brutes de FFmpeg ou du système restent dans leur langue d’origine.

## Mentions et redistribution

Le fichier [LICENSE](../LICENSE) couvre le code de FrameTuck. Les paquets Windows ne contiennent ni FFmpeg ni FFprobe. La recette Docker installe le paquet FFmpeg de Debian pendant la construction de l’image. Leurs conditions dépendent de la compilation utilisée. Voir les [informations de FFmpeg](https://ffmpeg.org/legal.html).

Le script `node packaging/notices.mjs` rassemble les textes fournis par les dépendances Rust du système hôte, y compris les outils de compilation, avec les liens vers leurs distributions de sources. Le script de construction régénère cet inventaire avant l’empaquetage. Pour Windows, cinq archives demandent une vérification complémentaire dans les projets d’origine, car aucun texte de licence distinct n’a été trouvé à leur racine. Il s’agit de alloc-stdlib, selectors, webview2-com, webview2-com-macros et webview2-com-sys. Cette collecte ne remplace pas un contrôle de redistribution.

## Avant une diffusion publique

Évaluer des enregistrements réels sur plusieurs lecteurs. Vérifier les langues et sous-titres, la qualité des scènes sombres ou rapides, les chemins longs, les grands volumes, les disques presque pleins, les interruptions réseau et les redémarrages. Tester installation, mise à niveau et désinstallation sur des environnements propres pour chaque plateforme. Confirmer le nom, les licences de redistribution, la signature et la procédure de mise à jour. Aucun dépôt ni paquet n’a été publié.

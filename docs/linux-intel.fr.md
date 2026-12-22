## 1.16.3 · Linux Intel

Bazzite, Podman, Intel Arc A770, VA-API, FFmpeg 8.0.1. Conversion HEVC de 4 secondes de mire H.264 en 640 × 360. Entrée de 1 957 546 octets, copie de 419 906 octets. Ce test vérifie la chaîne matérielle, sans mesurer la qualité sur des vidéos réelles. SSIM disponible, VMAF absent de cette image. Docker sur Synology et macOS restent à vérifier.

# FrameTuck 1.7.0 sur Linux x86-64

Vérification du 12 décembre 2026 sur un PC Bazzite équipé d’une Intel Arc A770 (DG2). Le binaire de la CLI est compilé avec Rust 1.100.1 dans un conteneur, puis exécuté directement sur le PC, sans interface graphique. FFmpeg et FFprobe 9.0.2 utilisent le pilote Intel iHD 26.4.0 et le périphérique `/dev/dri/renderD128`. SSIM et VMAF sont détectés sur l’hôte. Seul SSIM est mesuré pendant cette série.

## Résultats en exécution native

Mire synthétique de 5 secondes en H.264, 1 280 × 720, 30 images/s et AAC. La source pèse 10 311 491 octets. Profil `balanced`, qualité 24, seuil de gain fixé à 0 pour comparer les six sorties MKV.

| API Intel | Codec | Taille de la copie en octets | Gain | SSIM de l’extrait |
| --- | --- | ---: | ---: | ---: |
| Quick Sync | H.264 | 2 605 006 | 74,74 % | 0,99715 |
| Quick Sync | HEVC | 1 707 774 | 83,44 % | 0,99377 |
| Quick Sync | AV1 | 2 425 202 | 76,48 % | 0,99702 |
| VA-API | H.264 | 2 440 659 | 76,33 % | 0,99654 |
| VA-API | HEVC | 2 545 583 | 75,31 % | 0,99727 |
| VA-API | AV1 | 4 791 187 | 53,54 % | 0,99954 |

Chaque copie a été contrôlée avec FFprobe (codec, résolution, durée, son AAC) et décodée intégralement avec FFmpeg, vidéo et audio. Une seconde exécution a reconnu les six copies déjà présentes. L’empreinte de la source est restée identique. Le SSIM vient d’une estimation distincte sur extrait. Les qualités numériques ne sont pas équivalentes entre les encodeurs. Cette mire très peu compressée ne permet pas de prédire le gain sur une vidéothèque.

- Avec `--target-size 2MB`, la sortie MP4 pèse 1 974 746 octets sous Quick Sync et 1 811 736 sous VA-API. Le mode automatique a choisi VA-API. Chaque fichier a été décodé intégralement.
- Avec `--smart --min-ssim 0.96 --min-gain 20 --gpu auto`, le moteur a choisi VA-API et produit une copie plus petite de 8 372 807 octets.
- Le [profil Archive 96](../docs/examples/profiles/archive-96.json) a été accepté par le code d’import du studio, lu par la CLI Windows avec NVENC et transféré à l’identique sur Bazzite. Sous Linux, la CLI a utilisé VA-API. La vidéo obtenue a passé le décodage complet. Le choix du GPU est automatique et le transfert du fichier reste manuel.
- Les tests du catalogue Rust et la suite `tests/test-cli.mjs` avec `TEST_WATCH=1` ont réussi sous Linux. Ils couvrent notamment l’estimation, la récursivité, les erreurs, les profils importés, les copies existantes, la surveillance et la restauration octet par octet d’un original temporaire.

## Reproduire sur des médias synthétiques

Depuis la racine du projet, avec Cargo, FFmpeg et FFprobe installés, exécuter les commandes suivantes dans Bash. Les fichiers de test sont conservés dans le répertoire temporaire indiqué.

```bash
set -eu
ft="$PWD/target/release/frametuck"
cargo build --locked --release -p frametuck
"$ft" check --json
work=$(mktemp -d)
echo "$work"
ffmpeg -v error -nostdin -f lavfi -i testsrc2=s=1280x720:r=30:d=5 \
  -f lavfi -i sine=frequency=440:duration=5 -c:v libx264 -preset ultrafast \
  -crf 6 -pix_fmt yuv420p -c:a aac "$work/source.mkv"
sha256sum "$work/source.mkv" > "$work/source.sha256"
for api in qsv vaapi; do
  for codec in h264 hevc av1; do
    "$ft" compress "$work/source.mkv" --gpu "$api" --codec "$codec" --min-gain 0 --json
    "$ft" estimate "$work/source.mkv" --gpu "$api" --codec "$codec" --min-gain 0 --json
  done
done
for copy in "$work"/_FrameTuck/*.mkv; do
  ffmpeg -v error -nostdin -xerror -i "$copy" -map 0:v:0 -map 0:a -f null -
done
sha256sum -c "$work/source.sha256"
"$ft" estimate "$work/source.mkv" --profile docs/examples/profiles/archive-96.json
```

## Conteneurs sous Podman

Essais avec Podman 6.2.1 sans privilèges sur Bazzite, avec le réseau désactivé pendant les conversions, un dossier d’entrée en lecture seule et un autre en écriture. L’hôte a décodé les copies avec FFmpeg. Docker Engine et le bureau Tauri sous Linux restent à tester.

| Construction | Résultat observé |
| --- | --- |
| `Dockerfile` standard, Debian 12, FFmpeg 5.1.9 | Conversion CPU H.264 et SSIM réussis. L’image standard ne contient pas le pilote Intel. |
| Debian 12 avec le pilote VA-API ajouté pour le diagnostic | Échecs VA-API et Quick Sync, encodeurs AV1 Intel absents. |
| Debian 13, FFmpeg 7.1.6, pilote iHD 25.2.3 | Cinq combinaisons réussies. HEVC Quick Sync échoue aussi en appelant directement FFmpeg. |
| [packaging/Dockerfile.intel](../packaging/Dockerfile.intel), Ubuntu 26.04, FFmpeg 8.0.1, pilote `intel-media-va-driver` | VA-API fonctionne pour les trois codecs, Quick Sync pour H.264 et AV1. Le mode auto choisit VA-API. HEVC Quick Sync renvoie `Invalid FrameType:0`. |
| Même image Ubuntu avec `intel-media-va-driver-non-free` en option | Les six combinaisons passent, y compris le décodage intégral avec audio. Le mode automatique avec SSIM choisit VA-API. |

### Construire et essayer la variante Intel

Le pilote par défaut suffit aux trois codecs via VA-API sur ce PC. Pour reproduire le test complet avec les deux API, ajouter `--build-arg INTEL_DRIVER=intel-media-va-driver-non-free` à la commande de construction. Cette option installe la variante du dépôt Ubuntu dans l’image uniquement. Aucun pilote n’est livré dans la CLI.

```bash
podman build -f packaging/Dockerfile.intel -t localhost/frametuck-intel:1.7 .
podman run --rm --network none localhost/frametuck-intel:1.7 check --json
```

Utiliser le répertoire temporaire créé plus haut. Les montages `:Z` appliquent une étiquette SELinux privée aux deux répertoires de test. Utiliser uniquement des dossiers dédiés, particulièrement sur un poste où d’autres services partagent les médias.

```bash
mkdir -p "$work/in" "$work/out"
cp "$work/source.mkv" "$work/in/arc.mkv"
podman run --rm --network none --userns=keep-id:uid=1000,gid=1000 \
  --device /dev/dri/renderD128 \
  -v "$work/in:/input:ro,Z" -v "$work/out:/output:rw,Z" \
  localhost/frametuck-intel:1.7 compress /input/arc.mkv \
  --output /output --gpu auto --smart --json
```

Sur cette configuration, SSIM est disponible dans les images et VMAF uniquement sur l’hôte. Le chemin du périphérique de rendu peut différer sur une autre machine. Le moteur VA-API de FrameTuck 1.7 utilise `/dev/dri/renderD128`.

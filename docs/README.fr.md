# FrameTuck

**Depuis la version 1.26**, au premier démarrage, FrameTuck recherche FFmpeg et FFprobe sur votre ordinateur. Si les deux outils ne sont pas disponibles ensemble, l’application télécharge une archive depuis GitHub, vérifie son empreinte SHA-256 et teste les deux programmes. Ils restent dans le dossier de données de FrameTuck, ou dans `FrameTuckData/engine` en mode portable. Vos vidéos restent sur votre ordinateur. En cas d’échec, réessayez ou sélectionnez un dossier contenant les deux outils. La ligne de commande nécessite toujours une installation séparée ou l’option `--ffmpeg-dir`.

[English](../README.md) · [Télécharger la version 1.27.0](https://github.com/asalemo/FrameTuck/releases/tag/v1.27.0) · [Historique](../CHANGELOG.md)

FrameTuck est né d’un besoin simple. Mes vidéos prenaient trop de place sur mon serveur et je voulais pouvoir les compresser sans vérifier à la main des centaines de fichiers.

L’application s’appuie sur FFmpeg. On peut déposer une vidéo ou un dossier, comparer plusieurs réglages sur des extraits et décider du gain d’espace qui justifie une conversion. Tout fonctionne en local, sans compte. La ligne de commande permet d’automatiser le même travail sur un serveur ou un NAS.

## Premier essai sous Windows

1. Sur la [page de téléchargement](https://github.com/asalemo/FrameTuck/releases/latest), choisissez **Setup** pour installer l’application ou **Portable** pour l’essayer dans un dossier. Les deux versions sont pour Windows x64. L’archive **CLI** est destinée aux scripts.
2. Ouvrez FrameTuck. Si le moteur vidéo manque, indiquez le dossier contenant [FFmpeg et FFprobe](https://ffmpeg.org/download.html). L’interface nécessite aussi WebView2.
3. Déposez quelques vidéos, choisissez un profil et lancez une estimation. Vérifiez une scène en mouvement et les pistes audio avant de traiter tout le dossier.

**Pour le premier lot, conservez les originaux.** Le remplacement définitif supprime la source sans copie de secours. Une sauvegarde sur le même disque consomme encore de la place.

## Quel encodeur choisir ?

Avec une carte NVIDIA et un GPU AMD compatibles, sélectionnez le mode double GPU, une qualité fixe et **Prédiction AMD**. La version 1.25 affiche pour chaque encodeur la taille prévue et le SSIM, un indice de ressemblance avec la source. Plus il est proche de 1, plus les images comparées se ressemblent.

FrameTuck compare trois extraits si les mesures locales de vidéos similaires ne suffisent pas. Une scène atypique ou du grain peuvent fausser l’estimation. Le résultat ne garantit ni un poids maximal ni une qualité uniforme.

## Docker et NAS

[Installation sur Synology](SYNOLOGY.fr.md) · [Exemple Compose](../docker-compose.yml)

Les images AMD64 et ARM64 incluent FFmpeg et FFprobe. Le premier lancement analyse le dossier en lecture seule. La conversion est une étape distincte.

## Pour aller plus loin

- [Commandes, profils et automatisation](CLI.fr.md)
- [NAS, Docker et Raspberry Pi](nas.fr.md) · [Intel sous Linux](linux-intel.fr.md)
- [Contribuer](../CONTRIBUTING.md) · [Licence MIT](../LICENSE) · [Composants tiers](../THIRD-PARTY-NOTICES.txt)

Le projet utilise Rust et Tauri. Cette publication fournit des exécutables Windows x64. Des paquets Linux x64 et macOS Apple Silicon sont également disponibles.

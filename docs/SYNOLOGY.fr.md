# FrameTuck sur Synology DSM

[English](SYNOLOGY.md) · [Modèles compatibles](https://www.synology.com/fr-fr/dsm/packages/ContainerManager) · [Projets DSM](https://kb.synology.com/fr-fr/DSM/help/ContainerManager/docker_project)

FrameTuck exécute une tâche puis s’arrête. Cette version ne propose ni interface Web ni surveillance automatique. Vérifiez que le NAS accepte Container Manager et dispose d’un processeur AMD64 (Intel ou AMD x64) ou ARM64. Si SSH est déjà disponible, `uname -m` indique respectivement `x86_64` ou `aarch64`. Sinon, consultez la fiche du modèle. En cas d’incompatibilité, utilisez FrameTuck depuis un ordinateur ayant accès au partage réseau.

## Première analyse

1. Installez Container Manager depuis le Centre de paquets. Dans File Station, créez un dossier de projet, par exemple `/volume1/docker/frametuck`, puis deux sous-dossiers distincts `input` et `output`. Placez une copie d’une courte vidéo directement dans `input`.
2. Donnez à un compte dédié la lecture sur `input` et l’écriture sur `output`. Demandez ses identifiants numériques UID et GID à votre administrateur ou utilisez `id nom_utilisateur` dans une session SSH existante. Ne donnez pas de droits administrateur au conteneur.
3. Récupérez [docker-compose.yml](../docker-compose.yml) dans la [version 1.27.0](https://github.com/asalemo/FrameTuck/releases/tag/v1.27.0). Remplacez `1000:1000` par ces deux nombres séparés par un deux-points. Conservez `/in:ro`. Vous pouvez remplacer les chemins relatifs par les chemins absolus sur le NAS.
4. L’image prévue est `ghcr.io/asalemo/frametuck:1.27.0`. Pour une installation hors ligne ou si le téléchargement échoue, récupérez le fichier `.docker.tar.gz` de votre architecture dans la même version. Vérifiez son SHA-256, décompressez la couche gzip et importez le fichier tar dans la section Image de Container Manager. Gardez le nom et la version de l’image. Le ZIP du code source ne convient pas.
5. Dans **Projet → Créer**, indiquez le dossier du projet et importez ou collez le YAML modifié. Laissez le portail Web désactivé. Démarrez le projet et consultez le journal du conteneur. Un arrêt avec le code 0 est normal. L’analyse ne modifie aucune vidéo.

## Conversion

Remplacez la ligne `command` active par la commande de compression en commentaire, appliquez la nouvelle configuration du projet et relancez-le. Seule la racine est traitée. Ajoutez `"--recursive"` à la liste des arguments pour les sous-dossiers. La conversion utilise le CPU, une vidéo à la fois, en HEVC dans un MP4, avec un gain minimal de 10 %. Vérifiez l’image, le son et les sous-titres dans `output/_FrameTuck`. Une vidéo déjà compacte peut être ignorée.

L’exemple limite le conteneur à un cœur, 1 Gio de mémoire et 256 Mio de stockage temporaire. Aucun GPU n’est exposé. Si DSM affiche le code 137, vérifiez la mémoire et les limites. En cas de refus d’accès, contrôlez les identifiants, les permissions du partage et les chemins. En cas d’erreur d’architecture, vérifiez le fichier importé. Si DSM ne peut pas appliquer les limites, essayez sur un autre ordinateur.

En ligne de commande, depuis le dossier du projet, utilisez `docker compose run --rm frametuck check --json` pour vérifier le moteur, puis `docker compose run --rm frametuck` pour lancer la tâche. Sur les autres NAS, adaptez les chemins et les permissions. [Guide CLI](CLI.fr.md)

# FrameTuck 1.27.0 · Linux, Raspberry Pi et NAS

[Synology DSM](SYNOLOGY.fr.md) · [Docker Compose](../docker-compose.yml)

## Choisir un moteur

Exécutez `frametuck check --probe --json` sur la machine de conversion. Le test encode 30 images H.264 en 720p. Le champ `hardware` signale les réussites. Pour V4L2, le contrôle produit un MP4 et vérifie que les 30 images se décodent. La présence d’un encodeur dans FFmpeg seule ne suffit pas. Le test est spécifique à H.264. Vérifiez le codec de sortie, les pistes et la lecture sur vos appareils avant de remplacer quoi que ce soit.

- Sur un Raspberry Pi 4 compatible, utilisez `--codec h264 --gpu v4l2m2m` pour exiger le matériel ou `--codec h264 --gpu auto` pour autoriser les autres moteurs. Q27 demande 2 Mbit/s, Q21 demande 4 Mbit/s. Ce réglage n’est pas un CRF. Le pilote peut dépasser la cible. Utilisez MP4. Le moteur limite V4L2 à une tâche et interrompt un encodage matériel qui ne progresse plus depuis 45 secondes. En cas de blocage, vérifiez le pilote avant de relancer. Sur le Pi testé, le noyau a signalé « bcm2835-codec: Mutex fail » pendant les essais Docker. La conversion native avait fonctionné, mais le pilote est ensuite devenu indisponible. Préférez le CPU dans le conteneur jusqu’à validation de votre pilote.
- Pour HEVC logiciel, utilisez `--codec hevc --gpu cpu --quality 27 --eco`. Prévoyez plus de temps.
- `--eco` demande une vidéo, deux threads à l’encodeur, la vitesse rapide et une pause entre les fichiers à partir de 78 °C sur un capteur CPU ou SoC Linux reconnu. La reprise se fait sous 70 °C. `socC: null` indique l’absence de mesure. Le réglage ne limite pas tous les threads FFmpeg. Pour une limite ferme, utilisez aussi les quotas du conteneur.
- `--auto-metric` sélectionne VMAF 92 s’il est disponible, sinon SSIM 0,96. La CLI renvoie une erreur si les deux manquent. SSIM fonctionne sur extraits. Il ne garantit pas chaque scène. N’ajoutez pas un autre seuil ou une taille cible.

## Conteneur

Construisez sur l’hôte Linux depuis la racine du code source. Le même Dockerfile cible les processeurs ARM64 et x86-64. La commande suivante utilise l’architecture native.

```sh
docker build -t frametuck:1.27.0 .
docker run --network none --rm frametuck:1.27.0 check --json
```

Exemple Raspberry Pi 4. Adaptez les deux répertoires et le périphérique d’encodage aux chemins de l’hôte. Vérifiez les permissions. Le montage des sources est en lecture seule. La sortie doit être accessible en écriture à l’utilisateur du conteneur.

```sh
mkdir -p "$HOME/frametuck-out"
docker run --rm --network none --cpus=1.5 --memory=1g \
  --user "$(id -u):$(id -g)" \
  -v "$HOME/videos:/in:ro" -v "$HOME/frametuck-out:/out" \
  frametuck:1.27.0 compress /in --output /out --eco --codec hevc \
  --gpu cpu --quality 27 --min-gain 10 --format mp4 --json
```

Pour tester V4L2 dans Docker, ajoutez les options --device /dev/video11 et --group-add avec le GID vidéo de votre hôte, puis utilisez --codec h264 --gpu v4l2m2m. Le noyau du Pi testé ignore la limite mémoire Docker. Pour Intel, voir [VA-API](linux-intel.md). Les réglages dans /tmp sont éphémères. Pour conserver le cache, montez des dossiers privés et accessibles en écriture sur /tmp/frametuck-config et /tmp/frametuck-cache. Ne donnez pas au conteneur un accès privilégié.

Archive locale multiarchitecture avec un constructeur Buildx disposant des deux plateformes ou de leur émulation. Le workflow manuel container.yml produit aussi une archive OCI, sans envoi à un registre.

```sh
docker buildx build --platform linux/amd64,linux/arm64 --output type=oci,dest=frametuck.oci.tar .
```

## Conversion distante depuis le studio

Utilisez une machine Linux de confiance avec OpenSSH et la CLI 1.27.0 dans le PATH de session non interactive ou ~/.local/bin/frametuck. Configurez un alias OpenSSH sur le poste du studio. Vérifiez d’abord l’identité du serveur et l’authentification sans interaction depuis ce poste.

```sh
ssh -o BatchMode=yes -o StrictHostKeyChecking=yes pi 'frametuck check --json'
```

Dans **Paramètres de conversion → Conversion distante · SSH**, entrez l’alias (par exemple pi), cliquez sur **Tester**, indiquez un chemin absolu Linux, puis choisissez **Estimer** ou **Convertir**. Les vidéos doivent déjà être sur le serveur. Le studio ne transfère aucun média et n’enregistre aucun mot de passe. Il demande des copies MP4 dans _FrameTuck, en mode éco Q27, gain minimal 10 %, sans récursion ni remplacement. Un dossier de test court est préférable. Le bilan s’affiche à la fin. Si la connexion tombe, vérifiez les fichiers sur le serveur avant de relancer. Fermer le panneau ne garantit pas l’arrêt du traitement distant.

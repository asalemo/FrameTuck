# FrameTuck 1.18.0 · état avant diffusion

## Raspberry Pi et NAS

Dans **Pilotage du lot**, choisissez **Basse consommation**. Sous Linux, sélectionnez H.264 puis V4L2 M2M pour une carte compatible. À Q27, FrameTuck demande 2 Mbit/s. Une valeur Q inférieure augmente le débit. Vérifiez la qualité sur une scène rapide. Conservez les originaux et un gain minimal de 10 %. Le bouton **Auto · VMAF / SSIM** choisit VMAF 92 ou SSIM 0,96 suivant les filtres locaux.

**Conversion distante · SSH** traite des fichiers déjà présents sur une machine Linux. Voir le [guide NAS et conteneurs](docs/nas.md).

## Mesurer avant de choisir

Dans **Pilotage du lot**, sélectionnez une vidéo représentative et cliquez sur **Calibrer les GPU**. Le test compare jusqu’à quatre sessions et, sous Windows, NVENC + AMF. Il chronomètre trois fois quatre extraits de 150 images maximum, sans enregistrer de vidéo. Le studio applique la combinaison la moins parallèle qui conserve au moins 95 % du meilleur débit. Ce test à qualité fixe ne mesure pas le coût de VMAF. Le mode **Calibré** réutilise la recommandation locale pendant 30 jours pour les formats et dimensions correspondants. Recalibrez après un changement de carte ou de pilote.

En double GPU avec VMAF, **Auto · débit mesuré** démarre avec un travail par carte. Après deux succès par carte, le débit en pixels par seconde, le nombre de tâches en cours et une marge de 15 % déterminent les affectations suivantes. Les statistiques de débit repartent à zéro à chaque lot. Stockage conserve les essais comparatifs pour minimiser le poids.

La case CPU · NVIDIA affiche les capteurs disponibles, dont la puissance instantanée de la carte entière. Le studio peut suspendre les nouveaux départs des tâches secondaires entre fichiers en cas de forte charge (CPU Windows/Linux, NVIDIA si nvidia-smi est présent). Le premier travailleur continue. Manuel et Planifié ne régulent pas la charge. L’historique indique le débit moyen par encodeur.

## Prendre en main la 1.18.0

Ouvrez quelques vidéos et laissez le remplacement désactivé. Dans **Pilotage du lot**, choisissez un objectif. Archivage, Économique et Espace disque proposent respectivement VMAF 96, 92 et 90 sur des extraits avec un moteur compatible. Ces scores ne garantissent pas la qualité de chaque scène. Compatibilité et Partage utilisent les profils mobile et 20 Mo.

1. Lancez **Estimer** puis le tri facultatif. Il décoche les doublons exacts (même taille puis SHA-256), les HEVC, AV1 ou VP9 à faible débit par pixel et les gains estimés sous 5 % pour les réglages courants. Vous pouvez recocher les fichiers. Sur un NAS, la lecture complète des candidats de même taille peut prendre du temps.
2. Choisissez **Silencieux** (une vidéo, deux threads demandés), **Équilibré** (deux vidéos, quatre threads) ou **Performance** (deux vidéos, threads automatiques). Ces réglages ne plafonnent pas le GPU. Le mode adaptatif Windows suspend les nouveaux départs pendant l’activité ou le plein écran détectés. Le mode planifié suit l’heure locale, y compris à cheval sur minuit. Gardez le studio ouvert. Les travaux en cours peuvent finir après la plage.
3. Lancez le lot. La température NVIDIA est indicative et suppose la présence de nvidia-smi. La veille et l’arrêt sont facultatifs, avec un décompte annulable de 60 secondes.
4. Utilisez **Comparer** dans le bilan pour confronter la copie et son original. L’historique détaille les économies et le temps cumulé par encodeur. Deux conversions simultanées peuvent cumuler davantage de temps que la durée du lot.

Le studio garde localement les chemins et réglages de reprise dans queue.sqlite3 (dossier de configuration, FrameTuckData en mode portable) et dans le stockage de la vue Web. Gardez ces données privées. Après interruption, vérifiez la sélection dans l’historique. La reprise se fait par fichier et un fichier interrompu repart du début. La CLI reste indépendante du planificateur du studio.

La version locale 1.18.0 partage les profils entre le studio et la [ligne de commande](CLI.md). Les contrôles effectués et leurs limites figurent dans [VALIDATION.md](VALIDATION.md).

| Fonction | Accès |
| --- | --- |
| Vérification des outils et des encodeurs | … → Moteur vidéo ou Premiers pas |
| Import, export et dossier partagé | … → Profils personnalisés |
| Reprendre la sélection dans un terminal | … → Commande CLI |
| Conversion automatisée et estimation sans interface | `frametuck compress` et `frametuck estimate` |
| Surveillance des nouvelles vidéos et restauration | `frametuck watch` et `frametuck restore` |
| Comparaison de plusieurs profils sur la vidéo active | Studio → Comparer |
| Destination des copies | Studio → Sortie |
| Résultat de la conversion | Studio → Bilan ou Voir les copies |
| Image source ou encodée à un instant choisi | Studio → Original ou Aperçu |
| Estimation sur toute la sélection | Taille du lot → Estimer |
| Format, qualité, pistes et GPU | Réglages |
| VMAF, calibration et calcul CUDA | Réglages avancés → Optimisation → VMAF |
| Sauvegardes par lot et par disque | … → Espace et sauvegardes |
| Gain potentiel et relevés réels du volume | … → Espace et sauvegardes |
| Détection des pertes et exclusion des cas à risque | Compresser, puis Changements constatés dans l’historique |
| Comparaison automatique de profils | Assistant, au-dessus des vidéos cochées |
| Durées mesurées sur le matériel | Assistant, Estimer et suivi du lot |
| Export JSON sans chemins | … → Diagnostic local |
| Avis de fin de lot ou d’intervention | … → Notifications système |
| Vérification des publications stables, sur demande | … → Mises à jour |

Les douze profils incluent WebM avec AV1 ou VP9, MOV et le remux. Le studio et la CLI gèrent les rotations par quarts de tour, le 10 bits et le HDR statique sous les [conditions décrites dans le guide](README.md). Le mode autonome s’active avec `portable.ini`.

## Avant publication

- Recueillir les retours sur le ZIP portable et sur des copies de vidéos réelles. Préserver la version 1.8.1 pour comparaison.
- Exécuter la CLI sur macOS, vérifier Docker Engine et tester les autorisations du NAS. La CLI et les conteneurs 1.7 ont passé les [essais Linux sur Intel Arc](docs/linux-intel.md) sous Podman avec les sources en lecture seule.
- Vérifier les sélecteurs, le geste de dépôt, les notifications, la corbeille et la reprise sur des installations propres de Windows, macOS et Linux. Tester installation, mise à niveau et désinstallation.
- Compléter les tests de panne sur des volumes jetables, y compris les déconnexions réseau. Vérifier la lisibilité et la terminologie des dix langues avec des locuteurs natifs.
- Valider le nom, les notices de dépendances, la stratégie de signature et le dépôt officiel. Relire le contenu de l’archive source et les empreintes des paquets destinés à la diffusion.
- Attendre le feu vert du propriétaire avant toute mise en ligne. Tester ensuite la correspondance entre le tag stable, la version intégrée et le lien proposé dans l’application.

## Débit par lots

La 1.11 propose une recommandation locale et le redimensionnement CUDA. Les [mesures Windows](VALIDATION.md) utilisent des extraits de démonstration. Valider aussi sur des prises de vue 4K natives et de longs lots sur NAS. Contrôler le débit, la qualité à poids égal et la réactivité du poste.

## Pistes pour la suite

Mesurer séparément le coût du décodage et de l’encodage sur un NAS, puis comparer les résultats avec et sans accélération. Le transcodage à la volée pour un lecteur multimédia reste une piste distincte. La version 1.11 traite les fichiers par lots.

Tester des enregistrements HDR de téléphones sur plusieurs écrans. Mesurer le coût d’une inspection intégrale des métadonnées dynamiques et vérifier le rendu des sous-titres stylisés sur les lecteurs cibles.

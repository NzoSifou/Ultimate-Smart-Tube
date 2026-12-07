# Ultimate Smart Tube : l'appli Android TV

Client YouTube pour Android TV, écrit en Rust (rendu OpenGL ES maison, lecteur vidéo sur les décodeurs
matériels) avec une petite couche Java. Il reprend l'interface de l'appli YouTube TV, en plus rapide, et
s'appuie sur le serveur [Ultimate Agent Tube](../ultimate-agent-tube/README.md) du réseau local.

← [Retour au README général](../README.md)

## Installation

### Avec Downloader (le plus simple)

1. Sur la TV, installer **Downloader** (by AFTVnews) depuis le Play Store.
2. Ouvrir Downloader et saisir le code : **`9680117`**
3. Accepter l'installation (autoriser Downloader à installer des applis inconnues si Android le demande).

Le code pointe toujours vers le dernier APK publié.

### Lien direct

- Dernier APK : <https://github.com/NzoSifou/Ultimate-Smart-Tube/releases/latest/download/UltimateSmartTube.apk>
- Toutes les versions : <https://github.com/NzoSifou/Ultimate-Smart-Tube/releases>

L'APK est **universel** (ARM 32 et 64 bits, x86, x86_64) et demande **Android 10 ou plus**.

### Premier lancement

1. L'appli propose l'adresse du serveur (`ultimate-agent-tube.local` par défaut). Il suffit de la tester puis de
   continuer, ou de saisir l'adresse de votre serveur Ultimate Agent Tube.
2. Ajouter un compte YouTube : un code et un QR code s'affichent, à valider sur `google.com/device` depuis un
   téléphone ou un ordinateur. On peut aussi regarder en invité, sans compte.
3. Facultatif : lier la session web (Paramètres › Compte et historique › Lier la session web) pour que les
   vidéos regardées remontent dans l'historique YouTube du compte.

### Accès depuis l'extérieur (sans VPN)

Si le serveur est publié en HTTPS (voir [l'accès public par clé](../ultimate-agent-tube/README.md#accès-public-par-clé-famille-amis-sans-vpn)) :
Paramètres › Système › Serveur (ou premier lancement), saisir l'adresse `https://…` et Tester. Hors du réseau
local, le bouton devient **Demander l'accès** : indiquer son prénom ou pseudo, puis attendre que l'administrateur du
serveur accepte la demande dans son panneau. La TV se connecte alors toute seule. Un serveur du réseau local
(adresse privée ou nom `.local`) ne demande rien.

### Mises à jour

Le serveur propose automatiquement les nouvelles versions. Un point rouge apparaît sur « Mise à jour » dans le
menu de gauche, et un bouton installe la nouvelle version.

## Fonctions

- **Interface de l'appli YouTube TV** :
  - accueil, Shorts, Abonnements, Bibliothèque ;
  - rubriques (Jeux vidéo, Podcasts, En direct, Musique, Actualités, Sport) ;
  - Historique, À regarder plus tard, Playlists ;
  - recherche (aussi à la voix), pages et onglets de chaîne.
- **Lecteur rapide** :
  - formats : AV1, VP9 et H.264, HDR, jusqu'à la 4K ;
  - reprise de lecture, chapitres, « les plus regardés » ;
  - sous-titres personnalisables, vitesse, mode audio seul, minuteur.
- **Aperçus vidéo** au survol des cartes. Les **Shorts** ont leur propre lecteur, avec le Short suivant préchargé.
- **SponsorBlock** (passages à sauter, moment fort, couleurs), **DeArrow**, **Return YouTube Dislike**.
- **Plusieurs comptes**, avec code de verrouillage et mode invité.
- **Personnalisation** :
  - filtres de contenu et liste noire ;
  - couleur d'accent, nombre de cartes par rangée, taille du texte ;
  - qualité des miniatures, horloge, économiseur d'écran.
- **Cast** depuis l'appli YouTube du téléphone (compatibilité limitée, voir plus bas).

## Problèmes connus

- **Cast** : compatibilité limitée. La boucle, la qualité et le volume stable ne fonctionnent pas, et la
  connexion est parfois instable.
- **Erreurs 403 et historique non enregistré** sur certains comptes, à cause de l'anti-robot de Google (le
  jeton PO n'est pas géré).

## Compiler l'appli

L'APK se construit sans Gradle, avec `build.sh` (Git Bash sous Windows), dans cet ordre : cargo, javac, d8,
aapt2, zipalign puis apksigner.

Prérequis :
- Rust avec les cibles Android :
  `rustup target add armv7-linux-androideabi aarch64-linux-android x86_64-linux-android i686-linux-android` ;
- le SDK Android : build-tools 36.1.0 et platform android-29 ;
- le NDK 30, dont les chemins sont dans `.cargo/config.toml` ;
- un JDK et Python 3.

| Commande | Résultat |
| --- | --- |
| `./build.sh` | APK de test (ARM 32 bits) dans `build/ut.apk`, à installer avec `adb install -r build/ut.apk` |
| `./build.sh publish` | Version de développement (`A.B.C.D-dev.MMJJ.HHMM`) copiée dans `dist/`, proposée aux TV par le serveur |
| `./build.sh release` | Version officielle (numéro du fichier `VERSION`) : APK universel, release GitHub `vA.B.C.D` avec `UltimateSmartTube.apk` et les notes de `NOTES.md` |

Les versions suivent le format **A.B.C.D** :

| Chiffre | Quand il change |
| --- | --- |
| A | refonte complète |
| B | grosse nouveauté |
| C | petit changement |
| D | correction |

## Organisation du code

| Fichier | Rôle |
| --- | --- |
| `src/lib.rs` | points d'entrée JNI, touches, démarrage |
| `src/ui.rs`, `src/ui_yt.rs` | interface (état, dessin, navigation) |
| `src/gl.rs` | rendu OpenGL ES (lots de quads, atlas de glyphes) |
| `src/play.rs` | lecteur (téléchargement, démultiplexage MP4 / WebM, MediaCodec, AAudio) |
| `src/net.rs` | requêtes au serveur et à YouTube |
| `src/cast.rs` | découverte DIAL pour le cast |
| `java/u/t/` | activité Android (surface, clavier, micro, installation des mises à jour) |
| `assets/`, `fonts/`, `res/` | logos, polices et icônes, icône et bannière Android TV |

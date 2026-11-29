# Ultimate Agent Tube : le serveur

Serveur HTTP écrit en Rust, à installer sur le réseau local. Les TV équipées
d'[Ultimate Smart Tube](../ultimate-smart-tube/README.md) lui demandent tout ce qui n'est pas le flux vidéo lui-même.

← [Retour au README général](../README.md)

## Ce qu'il fait

- **Pages de l'appli YouTube TV** (accueil, rubriques, Bibliothèque, chaînes, recherche, suggestions), mises au
  format texte simple que la TV lit sans analyseur JSON.
- **Lecture** : il choisit les formats selon les capacités de chaque TV (AV1 / VP9 / H.264, HDR, 4K) et donne
  les adresses des flux. Il peut aussi précharger « À regarder plus tard » pour un démarrage depuis le réseau
  local.
- **Comptes** : plusieurs comptes Google (connexion par code sur `google.com/device`), plusieurs TV par compte,
  mode invité.
- **Abonnements** : liste des chaînes par l'API YouTube Data, nouvelles vidéos par les flux RSS (sans quota),
  rafraîchies en tâche de fond.
- **Historique YouTube** : les vidéos regardées sur la TV sont déclarées à YouTube avec la session web du compte.
  La session est liée depuis la page du serveur (code ou QR code), puis renouvelée automatiquement.
- **SponsorBlock, DeArrow, Return YouTube Dislike**, chapitres de la communauté. Ces services ne voient que des
  préfixes de hachage, jamais l'identifiant des vidéos regardées.
- **Miniatures** préparées d'avance et gardées en cache, **avatars**, **sous-titres**, **commentaires**,
  **chat des directs**.
- **Cast** depuis l'appli YouTube du téléphone (protocole Lounge), relayé vers la TV.
- **Home Assistant** : état de lecture envoyé à un webhook, et commandes des TV (pause, lecture…) par une URL.
- **Mises à jour de l'appli TV** : il sert `dist/ut.apk`, son numéro de version et ses notes. Les TV proposent
  la mise à jour d'elles-mêmes.
- **Administration depuis la TV** (Paramètres › Système › Administration du serveur), selon les droits
  définis dans `data/admins.txt`.

## Installation

Le serveur se lance **depuis la racine du dépôt**. C'est là qu'il lit `secrets/`, `data/` et `dist/`.

```bash
cargo run --release          # écoute sur le port 47820 (variable SERVER_PORT pour en changer)
```

Sur Pelican (ou tout autre hébergeur de conteneurs) : un egg Rust générique qui clone le dépôt (`GIT_ADDRESS`)
et lance `cargo run --release` suffit. Le `Cargo.toml` de la racine ne contient que ce serveur, l'appli TV se
compile à part.

### Secrets (jamais dans Git)

| Fichier | Contenu |
| --- | --- |
| `secrets/google_oauth.json` | JSON du client OAuth Google Cloud de type **« TV et appareils à saisie limitée »**, avec l'API YouTube Data v3 activée. Il sert à connecter les comptes. |
| `secrets/api_key.txt` | Clé d'API du même projet Google Cloud. Elle sert aux commentaires et à la liste des abonnements. |

### Variables d'environnement

| Variable | Rôle |
| --- | --- |
| `SERVER_PORT` | Port d'écoute (47820 par défaut). |
| `UT_PUBLIC_URL` | Adresse de la page de liaison affichée par les TV (`http://ultimate-smart-tube.local` par défaut). |
| `GIT_ADDRESS`, `ACCESS_TOKEN` | Dépôt et jeton GitHub. Ils servent à récupérer les notes de la release officielle affichées par les TV. |

### Nom local `ultimate-smart-tube.local`

Les TV cherchent le serveur à `ultimate-smart-tube.local`. Le dossier [`deploy/`](../deploy) contient :
- `ut-mdns.service` : service systemd qui publie ce nom en mDNS avec Avahi ;
- `ultimate-smart-tube.local.conf` : un site nginx qui redirige le port 80 vers le serveur, limité au réseau local.

À défaut, on peut saisir l'adresse IP et le port du serveur dans l'appli.

## Fichiers de données (`data/`)

| Fichier | Contenu |
| --- | --- |
| `accounts.json` | comptes Google connectés et TV associées |
| `web_<compte>.txt` | session web liée de chaque compte (historique) |
| `prefs/` | réglages de chaque compte, synchronisés entre ses TV |
| `tvs.json`, `tvs.txt` | TV connues : nom de code, comptes, version de l'appli |
| `admins.txt` | droits d'administration : quel compte, sur quelles TV (fichier commenté, créé au premier démarrage) |
| `server.txt` | réglages du serveur, modifiables depuis la TV par un administrateur ou à la main |
| `push_token.txt` | jeton du pont [Ultimate Firefox Tube](../ultimate-firefox/README.md), affiché dans la console au démarrage |
| `preload/` | vidéos « À regarder plus tard » préchargées |

Réglages de `server.txt` :
- `feed_refresh`, `home_cache`, `guest` ;
- `preload`, `preload_q`, `preload_gb` ;
- `notify` ;
- `ha_url`, `ha_webhook`, `ha_key`, pour Home Assistant.

## Jetons PO (facultatif)

Les jetons PO peuvent éviter les erreurs 403 sur les flux vidéo et rétablir la déclaration de lecture dans
l'historique YouTube. Le générateur bgutil tourne dans un conteneur séparé. Sur le serveur, lancez :

```sh
docker run -d --name bgutil --restart unless-stopped -p 4416:4416 brainicism/bgutil-ytdlp-pot-provider --host 0.0.0.0
```

Ajoutez ensuite dans `data/server.txt` l'adresse accessible depuis Ultimate Agent Tube :

```text
pot_url = http://127.0.0.1:4416
```

Adaptez l'adresse si le conteneur est sur une autre machine. Sans `pot_url`, cette fonction reste désactivée.

## API (résumé)

Les réponses sont du texte simple, une ligne par élément, et une erreur commence par `e `. Chaque TV s'identifie
par `dev=<id>`.

| Route | Rôle |
| --- | --- |
| `/health` | état |
| `/v1/home`, `/v1/browse`, `/v1/search`, `/v1/channel`, `/v1/next`, `/v1/shorts`, `/v1/subs` | pages et listes |
| `/v1/play` | formats et adresses d'une vidéo |
| `/v1/thumb`, `/v1/avatar`, `/v1/img` | images (JPEG, en cache) |
| `/v1/login/start`, `/v1/login/status`, `/v1/logout` | comptes |
| `/v1/skip`, `/v1/sb`, `/v1/cc`, `/v1/comments`, `/v1/chat` | SponsorBlock, storyboard, sous-titres, commentaires, chat |
| `/v1/cast/*`, `/v1/ha` | cast, Home Assistant |
| `/v1/app/version`, `/v1/app/apk`, `/v1/app/changelog` | mises à jour de l'appli TV |
| `/`, `/lier` | page de liaison de la session web, sur un ordinateur ou un téléphone |

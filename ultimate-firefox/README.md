# Ultimate Firefox Tube : la liaison de la session YouTube

Conteneur facultatif qui simplifie la liaison de l'historique YouTube d'un compte au serveur
[Ultimate Agent Tube](../ultimate-agent-tube/README.md). La personne se connecte à Google dans un **Firefox
privé affiché dans une page web** (noVNC), depuis n'importe quel ordinateur ou téléphone du réseau. Elle n'a pas
besoin d'exporter elle-même ses cookies.

← [Retour au README général](../README.md)

## Fonctionnement

1. Sur la TV : Paramètres › Compte et historique › Lier la session web. Un code et un QR code s'affichent.
2. Sur un ordinateur ou un téléphone, on ouvre la page du serveur (`http://ultimate-agent-tube.local`), on saisit
   le code et on choisit la connexion avec Firefox.
3. Le contrôleur (`controller.py`), qui interroge le serveur toutes les 2 s, ouvre pour cette personne :
   - un écran virtuel (TigerVNC) ;
   - un **Firefox ESR sur un profil neuf**, comme une navigation privée ;
   - une vue web noVNC protégée par un mot de passe propre à la session.
4. Dès que les cookies `youtube.com` d'un compte connecté apparaissent, ils sont envoyés au serveur
   (`/v1/web/push`). Firefox est alors fermé et son profil effacé. Le serveur garde ensuite la session et la
   renouvelle lui-même.

Plusieurs liaisons peuvent se faire en même temps, chacune avec son propre Firefox. **Au repos, seuls le
contrôleur et websockify tournent.**

## Installation (Pelican)

L'egg [`egg-ultimate-firefox-tube.json`](egg-ultimate-firefox-tube.json) utilise l'image
`ghcr.io/nzosifou/ultimate-firefox:latest`, construite à partir du [`Dockerfile`](Dockerfile) (Debian bookworm,
utilisateur non root `container`).

| Variable | Rôle |
| --- | --- |
| `UT_SERVER` | Adresse du serveur Ultimate Agent Tube (ex. `http://192.168.1.124:47820`). |
| `UT_TOKEN` | Jeton du pont : il s'affiche dans la console du serveur au démarrage, sur la ligne « pont Firefox : jeton … ». Il est aussi gardé dans `data/push_token.txt`. |
| `UT_VIEW` | Adresse de cette instance vue depuis le réseau : IP et port de son allocation (ex. `http://192.168.1.124:47822`). |
| `SCREEN` | Taille de départ de l'écran de chaque Firefox (`1280x800`). Il prend ensuite la taille de l'onglet. |
| `SERVER_PORT` | Port de la vue web (noVNC / websockify), donné par l'allocation Pelican. |

Sans Pelican, il suffit de lancer l'image avec ces variables et le port publié. `entrypoint.sh` exécute la
commande `STARTUP`, qui vaut `/opt/ut/start.sh` par défaut.

## Fichiers

| Fichier | Rôle |
| --- | --- |
| `Dockerfile`, `entrypoint.sh`, `start.sh` | image et démarrage (websockify, puis le contrôleur, relancé s'il s'arrête) |
| `controller.py` | ouvre et ferme les Firefox, récupère la session et l'envoie au serveur |
| `user.js` | préférences de Firefox (français, sans télémétrie, page YouTube au démarrage) |
| `kbd/` | petite extension Firefox qui signale à la vue web quand un champ de saisie est actif (clavier du téléphone) |
| `ut.html` | page noVNC adaptée (plein écran, clavier, mot de passe de la session) |

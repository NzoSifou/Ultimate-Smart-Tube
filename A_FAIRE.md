# Ultimate Smart Tube — ce qui est prévu (à relire)

Liste tenue à jour au fil du travail : rien de ce qui est prévu ne doit se perdre. Les points cochés sont
faits ; une fois faits, on les retire au bout d'un moment.

## Important

- [ ] **Historique YouTube** : ce qui est regardé dans l'appli doit remonter dans l'historique du compte
  (et la reprise sur les autres appareils). Le lecteur du client TV répond UNPLAYABLE (jeton d'intégrité de
  l'appli officielle exigé) et les URL de suivi visiteur ne sont pas attribuées au compte (code retiré,
  commit 2f21380). On ne contourne pas la protection d'intégrité. Piste : une session web (cookies) par
  compte, gardée dans le stockage privé de l'appli sur la TV (pas dans `secrets/`), idéalement obtenue
  au moment de la connexion sur la TV, et transmise au serveur à chaque appel.

## Lecteur

- [ ] **Avance rapide en maintenant la touche** : pas qui grandit avec la durée de l'appui (10 s, puis 30 s,
  1 min…), comme l'appli YouTube ; vaut aussi pour remonter loin dans un direct (1 h = 360 appuis aujourd'hui).
- [ ] Direct : miniatures de l'avance rapide (pas de planches pour un direct : image clé du segment visé ?).
- [ ] Direct : vitesse de lecture quand on est en retard sur le direct (bloquée en direct aujourd'hui).
- [ ] Direct : tester une longue pause (plusieurs minutes) puis la reprise.
- [ ] Shorts : bouton Remix ; fond un peu plus varié (YouTube varie la couleur).
- [ ] Assombrissement du bas de l'image un peu plus fort chez YouTube.

## Serveur

- [ ] Retirer le journal de diagnostic `direct : isLiveDvrEnabled = …` (yt.rs) à la prochaine mise à jour.
- [ ] Très grandes playlists : chargées jusqu'à 165 vidéos seulement.
- [ ] **Configuration du serveur depuis la TV** (compte administrateur protégé par un mot de passe) :
  réglages du serveur (DNS du serveur, durée des caches, comptes…) modifiables depuis une page de l'appli.

## Interface

- [x] Retour depuis une rubrique (Jeux vidéo, Podcasts…) : le menu s'ouvrait sur Bibliothèque (corrigé le 18 nov., à vérifier).
- [ ] Écran de choix du compte au retour dans l'appli (multi-comptes).

## Paramètres (demandés le 18 nov. 2026, façon SmartTube)

- [x] DNS de la TV : système, Google (8.8.8.8), Cloudflare (1.1.1.1) — toujours IPv4 (pas d'option IPv6 :
  les adresses googlevideo sont liées à l'IPv4 publique du serveur).
- [x] Page Sections : ordre du menu, sections masquées, section au démarrage.
- [x] Couleur de la barre de lecture.
- [x] Touche OK pendant la lecture : commandes, pause, ou pause + commandes.
- [x] Retour : 1 ou 2 appuis pour quitter une vidéo ; 1 ou 2 appuis pour quitter l'appli.
- [ ] Barre verte : les passages SponsorBlock « sponsor » sont verts aussi (les distinguer, par ex. liseré).
- [ ] DNS : plusieurs connexions simultanées résolvent le même nom en parallèle (fusionner les requêtes).
- [ ] DNS chiffré (DNS over HTTPS) si un opérateur intercepte le port 53 (plus lent : une poignée de main TLS).
- [ ] Pile réseau : pas de réglage (pile Rust maison, déjà au débit maximal de l'Ethernet 100 Mbit/s de la TV) ;
  à reconsidérer seulement si une instabilité apparaît (HTTP/2 ou QUIC vers googlevideo).
- [ ] Ensuite : les réglages plus simples que l'utilisateur donnera.

## À faire tester par l'utilisateur (fait, mais pas encore vérifié par lui)

- Menu d'options : À regarder plus tard, Masquer, ajout à une playlist (actions qui écrivent sur le compte).
- Lecture d'une playlist dans l'ordre jusqu'au bout.
- Multi-comptes avec un deuxième compte Google.
- Recherche par l'Assistant Google au-delà du premier essai.
- HDR : rendu à l'écran.
- Son aux différentes vitesses.
- Quitter une vidéo en deux appuis sur Retour (réglage fait, pas essayé sur la TV).

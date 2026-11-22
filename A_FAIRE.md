# Ultimate Smart Tube — ce qui est prévu (à relire)

Liste tenue à jour au fil du travail : rien de ce qui est prévu ne doit se perdre. Les points cochés sont
faits ; une fois faits, on les retire au bout d'un moment.

## Important

- [x] **Historique YouTube** (fait le 19 nov.) : la session web du compte (cookies youtube.com) est collée
  depuis un ordinateur sur une page servie par la TV (Paramètres → Historique YouTube → Lier la session web),
  gardée dans le stockage privé de l'appli (un fichier par compte), envoyée au serveur dans le corps de chaque
  requête et jamais enregistrée sur le serveur. Le serveur déclare la lecture comme le lecteur web : ajout à
  l'historique au démarrage, puis temps regardé (pause/reprise, toutes les 60 s, arrêt).
- [x] Historique : validé le 19 nov. avec la session de NzoSifou (vidéo ajoutée, progression 10 % → 100 % après
  183 s sur 213 s : YouTube la considère terminée au-delà d'environ 85 %).
- [x] Historique dans l'autre sens (vidéo entamée sur le PC → barre rouge sur la TV) : l'accueil restait en cache
  jusqu'à 10 min et le fil « Tous » des abonnements n'avait aucune progression. Corrigé le 19 nov. : accueil
  redemandé à YouTube au démarrage et au retour dans l'appli, part regardée ajoutée au fil d'après l'historique.
- [ ] Historique : vérifier une reprise en cours de vidéo de la TV vers le téléphone (arrêt vers le milieu).
- [x] Historique : session renouvelée automatiquement (accounts.google.com/RotateCookies, cookies « 1P »,
  au plus une fois par heure, au démarrage et toutes les heures), la TV garde le cookie neuf ; session expirée
  signalée à l'écran et dans les Paramètres. Page de liaison : fichier cookies.txt accepté.
- [ ] Historique : la session liée le 19 nov. à 21 h 01 a cessé de fonctionner le 20 nov. avant 17 h 23
  (moins de 20 h), peu après le premier renouvellement automatique (seul __Secure-1PSIDTS renouvelé).
  Renouvellement désactivé le 21 nov. ; session reliée le 21 nov. 2026 à 13 h 44 (heure de Paris), sans
  renouvellement : vérifier dans `docker logs` la première « erreur /v1/history/check » pour connaître sa durée.
  Si elle reste courte : plan B (navigateur sur le serveur) ou renouvellement des deux cookies 1P/3P.
  Mesuré : dernière vérification réussie le 21 nov. à 14 h 42, expirée à 19 h 06 (moins de 4 h 30, sans
  renouvellement). Piste : les cookies copiés depuis un navigateur resté ouvert sont renouvelés par ce
  navigateur, ce qui invalide la copie. Méthode yt-dlp à essayer : fenêtre de navigation privée, connexion,
  export des cookies, puis fermer la fenêtre sans se déconnecter.
- [x] Historique : renouvellement remis en place le 21 nov. au soir, côté serveur et 24 h/24 : le serveur garde
  une copie de la session (data/web_<dev>.txt, droits 600) et appelle accounts.youtube.com/RotateCookies toutes
  les 9 min (comme le cadre RotateCookiesPage de youtube.com ; l'ancien appelait accounts.google.com, une fois
  par heure et seulement TV allumée). Nouvelle liaison détectée par un autre __Secure-3PSID.
- [ ] Historique : session reliée le 21 nov. 2026 à 19 h 40 (Paris), renouvelée par le serveur (réponse HTTP 200 avec
  SIDCC ; PSIDTS ne revient qu'à échéance). Vérifier dans `docker logs` qu'un renouvellement avec
  __Secure-1PSIDTS/3PSIDTS a lieu, puis que la session tient plus de 24 h (« erreur /v1/history » absente).
  Si elle meurt quand même : essayer accounts.google.com en plus, ou plan B (navigateur sur le serveur).
- [x] Liaison de la session web sur la page du serveur (22 nov.) : http://192.168.1.124:47820 ; la TV affiche un code
  (6 caractères, 10 min, usage unique), la page le demande avec cookies.txt ; session gardée par compte
  (data/web_<compte>.txt), partagée par toutes les TV du compte. Plus de page web ni de cookies sur la TV.
- [x] .local installé par l'utilisateur le 22 nov. (avahi + ut-mdns + nginx) : publié et résolu sur NzoServer.
  Le PC de l'utilisateur ne résout aucun .local à cause de Tailscale (règle NRPT « . » -> 100.100.100.100) :
  désactiver « Use Tailscale DNS » sur ce PC, ou passer par l'IP.
- [ ] (ancienne note) Nom local http://ultimate-smart-tube.local (22 nov.) : fichiers prêts dans deploy/ (avahi-publish en service
  ut-mdns + site nginx limité à 192.168.0.0/16, proxy vers :47820). À installer sur NzoServer par l'utilisateur
  (installation refusée par l'outil de Claude). La TV affiche le nom et l'IP en secours.
- [ ] Renouvellement de la session (22 nov.) : la session liée le 21 à 20 h 40 est morte le 22 à 1 h 01 malgré
  34 renouvellements (corps factice [000,"-000…"] : YouTube ne renvoyait que SIDCC, jamais PSIDTS). Corrigé : flux
  du navigateur (GET RotateCookiesPage -> jeton init('…') -> POST RotateCookies [m,"jeton",o,l]), intervalle conseillé
  par YouTube (600 s), vérification « encore connectée ? » chaque heure dans les logs. VÉRIFIÉ le 22 nov. à 3 h 02 :
  session liée par Ultimate Firefox Tube à 2 h 50, premier renouvellement « avec un nouveau PSIDTS », session
  toujours valide ensuite. Reste à voir qu'elle tient plus de 24 h (logs : pas de « SESSION WEB EXPIRÉE »). Si PSIDTS ne revient
  jamais : cookies exportés de Chrome liés à l'appareil (DBSC) -> relier depuis Firefox.
- [ ] Ultimate Firefox (22 nov., version « un seul conteneur ») : au repos, contrôleur + websockify seulement ;
  « Ouvrir la connexion Google » sur la page -> Firefox temporaire (profil neuf, écran, VNC à mot de passe et jeton
  propres) -> cookies youtube.com envoyés à /v1/web/push -> Firefox fermé, le serveur renouvelle la session.
  Image ghcr.io/nzosifou/ultimate-firefox:latest (GitHub Actions), egg ultimate-firefox/egg-ultimate-firefox-tube.json (« Ultimate Firefox Tube »).
  L'utilisateur importe l'egg et crée le serveur ; puis vérifier une liaison complète et deux en même temps.
- [x] Ultimate Firefox Tube (22 nov.) : vue sans barre noVNC, Firefox en kiosque, pavé numérique et collage (texte
  tapé), touches répétées, écran qui suit la taille de l'onglet en temps réel (TigerVNC + matchbox) : validé.
- [x] Page de liaison en 3 étapes (22 nov.) : code (un seul champ sous 6 cases) -> TV reconnue (nom Android,
  marque + modèle, compte) -> onglets Automatique (Firefox) / Manuel (cookies.txt) -> « Session liée » + pseudo.
  Nom commercial introuvable : Android ne donne que « MiTV-MOOQ1 » (renommer la TV dans ses réglages Android).
- [ ] Ultimate Firefox Tube : fermeture manuelle de l'onglet Firefox toujours pas détectée (testé le 22 nov. :
  surveillance de la fenêtre par la page + sendBeacon de la vue au pagehide -> /v1/web/ff/cancel). Le chemin
  serveur marche (état « s cancel », Firefox fermé) ; c'est le signal du navigateur qui n'arrive pas. Pistes :
  déconnexion du websocket vue par websockify/le contrôleur, ou signal de vie de la vue (ping toutes les 2 s).
- [ ] Historique, plan B si la session expire malgré tout : un navigateur sur le serveur (conteneur Firefox
  sur le home lab) où l'on se connecte une seule fois ; il garde la session vivante de lui-même.
- [ ] Historique : la liaison directement depuis la TV (connexion Google dans une page web) est impossible :
  Google refuse la connexion dans les vues web intégrées aux applis. D'où le passage par un ordinateur.

## Lecteur

- [ ] **Avance rapide en maintenant la touche** : pas qui grandit avec la durée de l'appui (10 s, puis 30 s,
  1 min…), comme l'appli YouTube ; vaut aussi pour remonter loin dans un direct (1 h = 360 appuis aujourd'hui).
- [ ] Direct : miniatures de l'avance rapide (pas de planches pour un direct : image clé du segment visé ?).
- [ ] Direct : vitesse de lecture quand on est en retard sur le direct (bloquée en direct aujourd'hui).
- [ ] Direct : tester une longue pause (plusieurs minutes) puis la reprise.
- [ ] Shorts : bouton Remix ; fond un peu plus varié (YouTube varie la couleur).
- [ ] Assombrissement du bas de l'image un peu plus fort chez YouTube.

## Serveur

- [x] Retirer le journal de diagnostic `direct : isLiveDvrEnabled = …` (yt.rs).
- [ ] Très grandes playlists : chargées jusqu'à 165 vidéos seulement.
- [ ] **Configuration du serveur depuis la TV** (compte administrateur protégé par un mot de passe) :
  réglages du serveur (DNS du serveur, durée des caches, comptes…) modifiables depuis une page de l'appli.

## Interface

- [x] Retour depuis une rubrique (Jeux vidéo, Podcasts…) : le menu s'ouvrait sur Bibliothèque (corrigé le 18 nov., à vérifier).
- [x] Retour sur le menu : « Qui regarde ? » en plein écran, Retour y ferme l'appli (fait le 21 nov.).
- [x] Corrigés le 21 nov. (signalés par l'utilisateur) : haut depuis la 1re rangée de l'accueil → micro / barre
  de recherche ; recherche ouverte depuis l'accueil : bouton ← (gauche), plus de menu invisible ; recherche
  ouverte depuis le menu : menu de gauche visible ; compte dans le menu : « Qui regarde ? » à droite (panneau),
  droite pour y entrer, gauche pour revenir.
- [ ] Écarts restants avec l'appli TV : « Qui regarde ? » plein écran (YouTube : comptes alignés à gauche,
  @identifiant, roue des réglages du compte, « Regarder en tant qu'invité ») ; recherche ouverte depuis le menu :
  le contenu ne glisse pas quand le menu s'ouvre ; pages des rubriques sans barre de recherche en haut.
- [x] Audit du lecteur, de la page de chaîne et de la recherche de chaîne (21 nov.) : corrigés le titre absent
  (vidéo hors des rangées, cast), « il y a 207 mois » → « il y a 17 ans », libellé « J'aime / Je n'aime pas »
  coupé, résultats de recherche masqués et cadre de sélection resté sur une carte avec le bouton ←.
- [x] Fluidité (21 nov.) : la section survolée dans le menu s'affiche à droite sans OK (160 ms d'arrêt ;
  Shorts exclu, c'est un lecteur), OK replie simplement le menu ; plus d'écran « Chargement… » plein écran :
  page normale (menu, barre) et squelette gris qui pulse seulement si le chargement dépasse 0,35 s ; pages des
  rubriques gardées 5 min ; recherche ouverte depuis le menu : la page glisse avec le menu ; « Qui regarde ? » :
  animation pile de pièces (la pile arrive de derrière le menu, chaque compte sort de derrière le précédent).
- [x] Section « Historique » dans le menu (21 nov.) : page FEhistory avec son titre, réorganisable comme les autres
  (ajoutée en fin de liste pour les réglages déjà enregistrés).
- [x] Historique par jour (21 nov.) : avec la session web, une rangée par jour (Aujourd'hui, Hier, nom du jour sur
  la semaine, puis « 14 novembre », « 1er janvier », année si ce n'est pas l'année en cours), la plus récente à
  gauche, jours suivants chargés en descendant ; barre micro + « Rechercher dans l'historique » (recherche
  limitée à l'historique, résultats par jour). Sans session web : ancienne grille de l'appli TV.
- [x] Historique par jour vérifié le 21 nov. au soir : Aujourd'hui … Dimanche, puis « 14 novembre » ; jours suivants
  chargés en descendant (11 → 7 nov., puis jusqu'au 27 oct.) ; recherche « gta » : 20 vidéos de l'historique,
  par jour jusqu'au « 18 mai 2025 ».
- [ ] Recherche dans l'historique : seulement la première page de résultats (20) ; charger la suite en descendant.
- [x] Recherche comme l'appli officielle (21 nov.) : dès la 1re lettre, les recommandations disparaissent et la liste
  passe à 10 (recherches passées qui commencent par la saisie, puis suggestions de YouTube) ; dès 4 caractères,
  recherche automatique relancée à chaque lettre (300 ms sans frappe), résultats sous le clavier, liste réduite à 5.
  Historique : 10 dernières recherches dans l'historique (liste à part, hsearch.txt), mêmes règles, sans suggestions.
  Une recherche automatique est gardée dans la liste quand on ouvre une de ses vidéos.
- [ ] Squelette : pas encore vu à l'écran (les pages arrivent sous le seuil de 0,35 s pendant les tests).
- [ ] Retour depuis une page de chaîne ouverte du lecteur : revient à l'accueil (YouTube revient à la vidéo).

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
- [x] Réglages de personnalisation (couleur de barre, etc.) : faits.

## Demandés le 19 nov. 2026

- [x] **Cast depuis le téléphone** : la TV est un écran YouTube (protocole Lounge, session tenue par le serveur),
  visible dans la liste de diffusion (DIAL/SSDP, port 56791 : 56790 est pris par le DIAL MediaTek de la TV).
  Liste de lecture, lecture/pause, avance, suivante/précédente, arrêt ; état renvoyé aux téléphones.
  Réglages : activer, visible (DIAL), associer avec un code TV, oublier tous les appareils.
- [ ] Cast quand l'appli est fermée ou en arrière-plan : service Android + autorisation de premier plan
  (aujourd'hui l'appli doit être ouverte).
- [ ] Cast : volume du téléphone (setVolume) non appliqué à la TV ; sous-titres demandés par le téléphone ignorés.
- [ ] Cast : appareils un par un (YouTube ne permet que « tout oublier » côté écran : nouvel identifiant d'écran).
- [x] **DeArrow** : titres (serveur) et miniatures (image de la vidéo), activables séparément.
- [ ] DeArrow : premier chargement partiel (DeArrow lent à froid, 8 requêtes à la fois) — préchauffer le cache
  en arrière-plan pour l'accueil des TV qui l'ont activé ; titres aussi dans le lecteur et la page de chaîne.
- [x] **Aperçu vidéo** : après 1,5 s sur une carte, la vidéo démarre sans le son à sa place (480p).
- [ ] Aperçu : garder le son coupé mais montrer une barre de progression fine, comme l'appli YouTube.

## Idées validées (19 nov. 2026) — toutes en attente

Toutes validées par l'utilisateur ; poser les questions au moment de les faire.

### Grosses fonctionnalités et API externes

- [x] **Return YouTube Dislike** (fait le 19 nov. : fiche « J'aime / Je n'aime pas », bulle du bouton, réglage ; affichage à l'écran pas encore vu) (API publique returnyoutubedislikeapi.com) : remet le nombre de « Je n'aime pas »
  sous la vidéo, que YouTube a masqué. Même logique que SponsorBlock (un appel par vidéo, cache serveur).
- [ ] **SponsorBlock, le reste de l'API** : « Aller au moment fort » (catégorie poi_highlight, un bouton ou une
  touche), étiquette « vidéo entièrement sponsorisée / accès exclusif » sur les cartes, passages « remplissage »
  (filler) et chapitres de la communauté quand la vidéo n'en a pas.
- [ ] **Chapitres YouTube** : découpage de la barre de lecture, titre du chapitre en avance rapide, saut au suivant.
- [ ] **Chat en direct** pour les directs (lu via InnerTube), affiché sur le côté, réglable (taille, transparence).
- [ ] **Pistes audio doublées** : choix de la langue audio quand YouTube en propose plusieurs (doublage auto).
- [ ] **Volume stable** : préférer les pistes audio normalisées (« DRC ») déjà repérées par le serveur.
- [ ] **Paroles synchronisées** (API LRCLIB, libre) pour les clips musicaux, affichées comme des sous-titres.
- [ ] **Traduction des sous-titres en local** : un LibreTranslate sur le home lab (Proxmox) au lieu de Google.
- [ ] **Sous-titres générés** quand une vidéo n'en a aucun : whisper.cpp sur le home lab (lent sur le CPU, à mesurer).
- [ ] **Home Assistant** (déjà sur le home lab) : la vidéo se met en pause quand on sonne, lumières tamisées à la
  lecture, « Lire sur la TV » depuis HA ; via un webhook du serveur.
- [ ] **Page web de télécommande** servie par le serveur : chercher depuis un PC/téléphone et envoyer à la TV,
  sans passer par YouTube (complète le cast).
- [ ] **Rangée « Prochaines vidéos » sur l'écran d'accueil d'Android TV** (canaux Leanback / Watch Next) et
  notification des nouvelles vidéos des abonnements.
- [ ] **Vidéos « À regarder plus tard » préchargées sur le serveur** (début ou totalité) : démarrage instantané
  depuis le réseau local même si la connexion est lente.
- [ ] **Filtres de contenu** : masquer les Shorts partout, les vidéos déjà vues, les directs, des chaînes ou des
  mots-clés (liste noire), une durée minimale.
- [ ] **Profil enfant / code PIN** par compte, avec les filtres ci-dessus imposés.
- [ ] **Synchronisation des réglages** entre les TV via le serveur (et sauvegarde / restauration).

### Lecteur

- [x] Minuteur de mise en veille (fait le 19 nov. : ⚙ du lecteur → Minuteur ; fin de la vidéo, 15 min à 2 h ;
  pas encore vu à l'écran).
- [ ] Lecture en boucle de la vidéo, répétition A-B.
- [ ] Image par image en pause (gauche/droite).
- [ ] Mode audio seul (musique, podcasts : écran éteint ou pochette).
- [ ] Zoom / format d'image (remplir l'écran pour les vidéos 21:9 ou 4:3).
- [ ] « Statistiques pour les geeks » : codec, définition, débit, tampon, images perdues, serveur googlevideo.
- [ ] Vitesse retenue par chaîne (podcasts en 1,5×, musique en 1×).
- [ ] Compte à rebours avant la vidéo suivante, avec « Annuler ».
- [ ] Langue préférée des sous-titres (déjà retenue) et activation automatique selon la langue de la vidéo.

### Personnalisation simple

- [ ] Couleur d'accent de l'interface (bordure de sélection, badges), pas seulement la barre.
- [ ] Style des sous-titres : taille, couleur, fond, position.
- [ ] Taille des cartes / densité (2, 3 ou 4 par rangée), taille du texte.
- [ ] Horloge à l'écran (accueil et lecteur).
- [ ] Masquer la durée, les badges, le nombre de vues, la date sur les cartes.
- [ ] Qualité des miniatures (plus nettes ou plus légères).
- [ ] Délai de l'aperçu vidéo (1 s, 1,5 s, 3 s) et son de l'aperçu (coupé / bas).
- [ ] Économiseur d'écran : miniatures des abonnements qui défilent.

## À faire tester par l'utilisateur (fait, mais pas encore vérifié par lui)

- Menu d'options : À regarder plus tard, Masquer, ajout à une playlist (actions qui écrivent sur le compte).
- Lecture d'une playlist dans l'ordre jusqu'au bout.
- Multi-comptes avec un deuxième compte Google.
- Recherche par l'Assistant Google au-delà du premier essai.
- HDR : rendu à l'écran.
- Son aux différentes vitesses.
- Quitter une vidéo en deux appuis sur Retour (réglage fait, pas essayé sur la TV).
- Cast depuis le vrai téléphone (testé depuis le PC en télécommande Lounge, et découverte réseau vérifiée).
- Aperçu vidéo : rendu à l'écran (la capture d'écran ne voit pas le plan vidéo).
- DeArrow : miniatures (titres vérifiés).

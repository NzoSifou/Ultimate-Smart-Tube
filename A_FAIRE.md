# Ultimate Smart Tube — ce qui est prévu (à relire)

Liste tenue à jour au fil du travail : rien de ce qui est prévu ne doit se perdre. Les points cochés sont
faits ; une fois faits, on les retire au bout d'un moment.

## PRIORITÉ ABSOLUE : sécuriser l'API publique (avant la prochaine release, décision du 6 déc.)

Mise en ligne prévue sur uat.leaj.ovh (Cloudflare). But : qu'un essaim de bots (beaucoup d'IP) ne puisse ni
saturer le serveur ni enregistrer de fausses demandes d'accès. Turnstile écarté : il lui faut une page web
(mini-navigateur sur la TV, case à cocher à la télécommande) et une vérification forcée chez Cloudflare
bloquerait aussi l'appli.
- [x] Fait le 7 déc. (tunnel en place, site nginx deploy/ultimate-smart-tube.tunnel.conf) : Cloudflare Tunnel (cloudflared) au lieu d'un port ouvert sur la Livebox : IP cachée ; le panneau 47821
  jamais exposé (réseau local seulement).
- [x] En place depuis le 6 déc. (fait par l'utilisateur) : Règles WAF Cloudflare (gratuites) : seuls les chemins /v1/ de l'API, en-tête propre à l'appli exigé,
  limitation par IP ; pas de « Bot Fight Mode » ni de vérification forcée sur l'API (casserait l'appli).
- [x] Fait le 7 déc. (18 bits, réglable : pow_bits dans data/server.txt) : Preuve de travail sur la demande d'accès (façon Anubis) : défi donné par le serveur, 1 à 2 s de calcul sur
  la TV, vérification instantanée.
- [x] Fait le 7 déc. (routes /v1/auth/, clés dans secrets/app_keys.txt et data/server.txt, jamais dans git) : Signature des requêtes par l'appli : clé cachée dans le code natif Rust, HMAC sur l'heure et le défi, pour
  que copier ou rejouer une requête ne serve à rien. Limite assumée : tout secret embarqué finit par être extrait.
  Play Integrity écarté : projet Google Cloud, et l'appli hors Play Store n'est pas reconnue.
- [x] Fait le 7 déc. (20 en attente, 5 demandes par IP et par 10 min, IP de CF-Connecting-IP posée par nginx) : Serveur : plafond des demandes en attente (ex. 20) et limite par IP réelle (CF-Connecting-IP, accepté
  seulement derrière le tunnel).

## Cast : compatibilité complète, d'après l'appli YouTube officielle de la TV (9 déc., en cours)

L'appli officielle (com.google.android.youtube.tv 5.30.340, prise sur la Xiaomi) n'est qu'une coquille Cobalt :
tout le cast est dans le JavaScript de youtube.com/tv (module chargé à la demande, cherché parmi les 2 331 modules).
Ce qu'il fait comme écran (« LOUNGE_SCREEN ») :
- Capacités de base : dsp, dpa, mic, ntb (sans Cast V2), vsp ; selon des réglages : ads, dcw, asw, apw, wrc, pas, dcn,
  dcp, drq, svq, sads, stcp, dloc, ipv, bpq, gsrm. (Nous : dsp dpa mic ntb vsp ads asw apw pas dcn dcp drq svq sads que mus.)
- Envoie : nowPlaying, onStateChange, onHasPreviousNextChanged, onAutoplayModeChanged, onPlaylistModeChanged
  (loopEnabled, shuffleEnabled) **et onLoopModeChanged (LOOP_MODE_ONE / ALL / OFF)**, onVolumeChanged (volume, muted),
  onPlaybackSpeedChanged, onVideoQualityChanged (qualité en nombre, qualités en tableau JSON, auto = 0 en tête),
  onAudioTrackChanged, onAudioTrackListChanged, receiverStatus, nowAutoplaying, autoplayDismissed.
- Reçoit : setPlaylist, updatePlaylist, play, pause, seekTo, next, previous, stopVideo, setVolume, getVolume,
  **setLoopMode, getLoopMode**, setPlaylistMode, setAutoplayMode, setPlaybackSpeed, getPlaybackSpeed,
  setVideoQuality (qualityLevel en nombre), setSubtitlesTrack, setAudioTrack, dpadCommand, voiceCommand,
  dismissAutoplay, getNowPlaying, getReceiverStatus, navigate, resolveCommand, skipAd.
- « Volume stable » : réglage local de l'appli TV (TOGGLE_STABLE_VOLUME), aucun message du cast ne le porte ; il
  est probablement grisé par le téléphone pour tout écran. À vérifier avec l'APK du téléphone si besoin.
- [x] Fait le 9 déc., **à tester** : boucle comme l'appli officielle (onLoopModeChanged avec LOOP_MODE_ONE au lieu de
  LOOP_MODE_SINGLE, getLoopMode, setLoopMode), receiverStatus, sourdine annoncée (muted).
- [x] 11 déc. : retour de l'utilisateur : boucle, qualité et volume stable toujours grisés (sous-titres OK).
- **Analyse de l'APK YouTube du téléphone (21.49.127, désassemblé avec dexdump du SDK) : ces options ne dépendent
  pas de l'écran.**
  - Boucle : le téléphone ne traite onPlaylistModeChanged (loopEnabled) que si un indicateur de sa configuration
    est vrai ; cet indicateur vient d'une configuration envoyée par les serveurs de YouTube (protobuf, réglage
    d'expérience du compte / de l'appli), pas de l'écran. onLoopModeChanged est lu puis ignoré.
  - Qualité : le téléphone ne connaît aucun message de qualité pour ce cast (ni onVideoQualityChanged ni
    setVideoQuality dans sa liste de messages) : jamais proposée pour un écran « Lounge ».
  - Volume stable : réglage local du lecteur du téléphone, aucun message du cast.
  - Capacités de l'écran vérifiées par le téléphone : seulement dpa, mic, ntb, vsp, ads.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : **Test décisif par l'utilisateur** : caster sur l'appli YouTube officielle de la Xiaomi et regarder si boucle,
  qualité et volume stable sont aussi grisés. Si oui : rien à faire de notre côté (limite de YouTube).
- [x] 11 déc. : test de l'utilisateur sur l'appli officielle : boucle, qualité et volume stable grisés là aussi
  (limite de YouTube). Lecture, barre, suivante / précédente, sous-titres, volume, vitesse, télécommande et
  recherche vocale validés.
- [x] Fait le 11 déc., **à tester** : piste audio depuis le téléphone (setAudioTrack ; la TV annonce
  onAudioTrackListChanged et onAudioTrackChanged), « Annuler » du compte à rebours (dismissAutoplay ; la TV annonce
  nowAutoplaying puis autoplayDismissed). Modifications de la file : l'appli officielle n'utilise pas
  addVideo / insertVideo / removeVideo / moveVideo / clearPlaylist (le téléphone renvoie la liste entière par
  updatePlaylist, déjà géré) : rien à ajouter.
- [x] Ménage du 11 déc. : retirés du cast les messages de qualité, de boucle (onPlaylistModeChanged,
  onLoopModeChanged, setLoopMode…) et le reste des essais ; boucle et qualité restent pour Home Assistant.
- [ ] Plus tard : boucle depuis le téléphone, si YouTube l'active un jour (indicateur de configuration du
  téléphone envoyé par les serveurs de YouTube ; refaire onPlaylistModeChanged / setPlaylistMode ce jour-là).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : (ancien) Ensuite, selon le test : qualité (setVideoQuality, et pourquoi le téléphone la grise), piste audio
  (onAudioTrackListChanged), nowAutoplaying / dismissAutoplay (fin de vidéo), APK du téléphone si des options
  restent grisées (ce que le téléphone attend pour les activer).

## Panneau d'administration en temps réel (7 déc., demande de l'utilisateur, pas tout de suite)

Aujourd'hui le panneau ne se met pas à jour tout seul : il faut F5 ou un clic (détail d'une TV relu toutes les 2,5 s
seulement s'il change, listes des TV et des demandes toutes les 15 s, et pas du tout ailleurs). Objectif : 1 s au plus.
- [x] Fait le 7 déc. : Ajout d'un compte : l'encadré (étape 1, puis étape 2, puis disparition) suit la TV dès que le QR code s'affiche.
- [x] Fait le 7 déc. : Profils, réglages, TV en ligne / hors ligne, demandes d'accès : à jour sans rien toucher.
- [x] Fait le 7 déc. (/api/events, requête longue ; TV hors ligne détectée en 30 s au plus si elle est coupée net, sinon en moins de 5 s) : Méthode envisagée : le serveur pousse les changements (requête longue « /api/events » ou flux SSE), le panneau
  relit seulement ce qui a changé ; à la place d'une relecture toutes les secondes.

## Économiseur d'écran plus pertinent (7 déc., demande de l'utilisateur)

- [x] Fait le 7 déc. (testé sur la Xiaomi, invité) : Montrer les vidéos recommandées de l'accueil (celles du compte en cours) au lieu des vidéos actuelles, pour
  donner envie d'en regarder une en passant devant la TV. Rangées de l'accueil entrelacées (variété dès le début),
  sans doublon, 60 vidéos au plus ; abonnements seulement si l'accueil est vide ; voile en haut pour lire l'horloge.

## Performance du lecteur (7 déc., demande de l'utilisateur)

Déjà très rapide ; l'objectif est l'image instantanée, sans écran noir.
Mesuré sur la Xiaomi (invité, AV1 4K, aperçu en cours) : lancement 743 → 399 ms, avance / recul ~1 s → 230-480 ms,
plus aucun rattrapage du décodeur au départ ni image perdue.
- [x] Lancement : le son attendait 1,6 s de vidéo d'avance (300 ms d'image figée) -> 0,8 s.
- [x] Avance / recul : calage sur l'image clé la plus proche jusqu'à 3 s (2,5 s : un saut tombant juste au-delà
  décodait 64 images, 1 s d'image figée) ; si le saut reste loin d'une image clé, l'image clé s'affiche aussitôt.
- [x] Synchronisation image / son : pas en cause (le son part 3 ms après la première image).
- [x] Lancement : l'arrêt de l'aperçu prenait 140 ms -> 69 ms. Son décodeur est détaché de la surface (surface
  factice) et fermé en arrière-plan, comme sa sortie son ; ses téléchargements ne sont plus attendus. La puce accepte
  deux décodeurs AV1 à la fois.
- [x] Lancement : le décodeur 4K est préparé d'avance pendant l'aperçu, sur sa propre surface factice, puis rebranché
  sur l'écran au clic : première image 399 -> 254 ms, son + vidéo 261 ms (7 déc.).
- [x] Avance / recul : 2 connexions googlevideo vidéo + 1 son gardées chaudes pendant la lecture (vérifiées toutes les
  3 s, jetées après 12 s d'inactivité) ; premiers octets 65-200 -> ~10 ms, première image 135-234 ms (7 déc.).

## Mode invité (vu le 7 déc. pendant les tests)

- [x] Fait le 7 déc. (testé sur la Xiaomi : plus aucun message, plus aucune erreur au serveur) : en invité, YouTube
  répond 401 pour Abonnements, Historique, Playlists, Bibliothèque, À regarder plus tard ; l'appli les demandait quand
  même (préchargement des rubriques, abonnements au démarrage, vérification de la session web, chaînes de l'écran
  d'accueil d'Android TV) et affichait l'erreur.
  Plus rien de tout ça en invité ; le serveur répond « Connectez-vous à un compte pour voir cette page » à un 401.

## Nom local du serveur (7 déc.)

- [x] Nouveau nom par défaut : ultimate-agent-tube.local (appli, serveur, nginx, mDNS, documentation).
- [x] Fait le 7 déc. (demande de l'utilisateur ; sauvegardes dans /root : ultimate-agent-tube.local.conf.avant-retrait-ancien-nom, ut-mdns-old.service.retire) : Retirer l'ancien nom ultimate-smart-tube.local du serveur (service ut-mdns-old et second server_name nginx) une
  fois les deux TV passées sur le nouveau nom (à faire à la main sur les TV par l'utilisateur).

## Panneau d'administration : parties absentes de la maquette Claude Design (6 déc.)

Le panneau suit la maquette « Ultimate Admin Tube ». Ces parties n'y figurent pas et sont restées dans l'ancien style,
à dessiner dans Claude Design :
- [x] Fait le 7 déc. : Page « Changer le mot de passe » (obligatoire au premier lancement, et depuis Configuration).
- [x] Fait le 7 déc. : Fenêtre du code de verrouillage d'un profil (4 chiffres) et bouton « Retirer le code ».
- [x] Fait le 7 déc. : Encadré « Ajout d'un compte en cours » avec le code à saisir.
- [x] Fait le 7 déc. : TV sans état reçu (hors ligne ou en attente) dans le détail d'une TV.
- [x] Fait le 7 déc. : Message d'erreur de la connexion (mot de passe incorrect, verrouillage).
- [x] Fait le 7 déc. : Bouton « Refuser » d'une demande (ajouté à côté de Bloquer, au style de la maquette).

## À réfléchir (ne pas faire sans décision de l'utilisateur)

Idées et problèmes gardés pour ne pas les perdre, mais sans solution choisie : l'utilisateur n'a pas encore décidé
comment faire (ou il manque quelque chose de sa part). **À ignorer quand l'utilisateur demande de « faire tout ce
qu'il y a dans le fichier »** ; on en parle avec lui avant d'y toucher, et un point décidé passe dans les autres
sections.

## Plus tard (idées validées par l'utilisateur, pas prioritaires)


- [x] Fait le 3 déc., **à tester sur la Xiaomi** : **Panneau d'administration, phase 2** (3 déc.) : la roue ⚙ de chaque TV (onglet TV, grisée « bientôt ») doit
  piloter la TV à distance : tous ses réglages, sauvegarde / restauration, profils (ajout, suppression, codes de
  verrouillage) — « tout l'existant actuellement, mais à distance ». Prévu : canal d'attente longue TV → serveur
  (`/v1/tv/poll?dev`), la TV envoie le schéma et les valeurs de ses réglages, le panneau renvoie les changements.
- [x] Fait par l'utilisateur le 6 déc. : **Port du panneau sur Pelican** (3 déc.) : ajouter l'allocation 47821 au conteneur (réseau local seulement)
  pour ouvrir `http://192.168.1.124:47821`.

- [x] Corrigé le 2 déc. (budget = RAM/20, 48 à 160 Mo ; 89 Mo sur la Xiaomi ; libération testée) : gel de la TV TCL (29 nov., 23 h 49, chaîne « thierry vigneau Boiserie » ouverte depuis Abonnements) : la mémoire
  de la TV a saturé, et l'appli occupait 426 Mo (environ 100 Mo d'habitude). Elle tournait depuis 11 h 30.
  Cause probable : le cache des grandes images (`avatars` dans ui.rs) n'est jamais vidé, sauf quand l'écran est
  recréé. Il garde les pochettes 594×594, les bannières de chaîne, les images de l'économiseur 1280×720 et les fonds.
  Correctif prévu : un budget fixe (ex. 96 Mo), qui libère d'abord les images les plus anciennes, en les retirant
  aussi de `avatar_asked` pour qu'elles soient redemandées. Ajouter aussi la mémoire de l'appli dans la ligne
  « perf ». Reporté par l'utilisateur le 30 nov.

- [x] Fait le 7 déc. (Paramètres › DNS : « Google chiffré » et « Cloudflare chiffré », DNS sur TLS avec connexion gardée ; mesuré sur la Xiaomi : système 21-23 ms à froid puis 1-4 ms grâce au cache d'Android, chiffré ~100 ms la 1re fois puis 8-30 ms → le DNS du système reste le défaut) : **DNS chiffré** (28 nov.) : réglage « DNS normal / DNS chiffré » ; mesurer les deux, le plus rapide par défaut,
  l'autre en secours dans les Paramètres.
- [x] VALIDÉ le 12 déc. : **Home Assistant : intégration « Ultimate Smart Tube » (8 déc.)** : dossier custom_components/ultimate_smart_tube
  + hacs.json à la racine du dépôt ; un lecteur multimédia par TV (état en direct : lecture, pause, titre, miniature, position,
  volume ; commandes : lecture, pause, arrêt, suivante, précédente, saut, volume, ouvrir une vidéo par lien ou identifiant).
  Serveur : /v1/ha/tvs (attente longue) et /v1/ha/cmd, clé ha_key (panneau : « Home Assistant : clé »). Webhook retiré.
  À faire par l'utilisateur : Marketplace → dépôt personnalisé (intégration) → installer → ajouter l'intégration (adresse
  http://192.168.1.124:47820 + clé) ; dire si les lecteurs et les commandes marchent.
- [x] CLOS le 12 déc. (décodeur préparé abandonné, artefacts partis avec lui) : **Artefacts noir et blanc en haut de l'image (signalés le 9 déc., rares)** : confirmé par l'utilisateur (12 déc.) :
  plus vus après la désactivation du décodeur préparé d'avance pendant l'aperçu (lecteur factice 16×16 puis
  setOutputSurface, commit b191662). RÉACTIVÉ le 12 déc. à sa demande (lancement ~260 ms au lieu de ~400 : le gain
  compte plus que ce bug rare, limité au haut de l'image, corrigé en ressortant de la vidéo). À faire : le garder sans
  bug (lecteur factice à la taille de la vidéo, autre usage, flush avant setOutputSurface…). Changelog : laissé tel quel (décision du
  12 déc. : pas de NOTES.md à la main, tant pis si ces commits y apparaissent).
  REDÉSACTIVÉ le 11 déc. au soir (WARM_OFF dans play.rs) : c'était la cause des vidéos qui saccadent puis restent
  figées sur une image avec le son qui continue (AV1 4K60, Xiaomi) : rebranché sur la vraie surface, le décodeur
  préparé ralentit (39 → 4 img/s) puis ne sort plus d'image ; la même vidéo lancée directement tient 60 img/s.
  Essayé sans succès : lecteur factice avec l'usage affichage (0x900), 4 images au lieu de 2. Fait depuis : décodeur
  seulement créé d'avance (validé). 12 déc., nouvel essai à la demande de l'utilisateur : lecteur factice gardé
  en vie tant que le décodeur existe, puis vidage (flush) après le rebranchement : aucune image du tout, erreurs
  OMX 0x80001013 du décodeur AV1 de la puce MStar. Le rebranchement de surface (setOutputSurface) n'est pas
  fiable sur cette puce : ABANDONNÉ (WARM_OFF reste à true).
- [x] **Écran noir à 0 s sur certaines vidéos (12 déc.) — validé le 12 déc.** (« Cet escape game est terrifiant », Squeezie
  Gaming) : adresses déjà résolues refusées (403 dès le 1er octet) et la TV ne redemandait pas d'adresses neuves,
  la table qui retient leur origine étant vidée par le préchargement (plus de 200 entrées). L'origine est maintenant
  réenregistrée au lancement de la lecture : la TV redemande des adresses neuves au serveur et reprend.
- [x] **Abonnements comme l'appli TV (12 déc.) — validé le 12 déc.** (testé sur la Xiaomi) : en entrant dans le contenu, la
  liste des chaînes glisse à gauche ; « Tous » : en-tête « Tous les abonnements », « Les plus pertinentes » qui
  défile, puis grille de 3 (la sélection bouge, droite après la 3e passe à la rangée suivante) ; chaîne : avatar, nom,
  @identifiant et « Accéder à la chaîne » (haut depuis la 1re rangée ; l'horloge s'efface), vidéos en grille de 3 ;
  gauche depuis la 1re colonne réaffiche la liste. Serveur : en-tête « H UC… @… » dans /v1/subtab. Recherche d'une
  chaîne : sous-écran (sans menu, flèche retour à gauche, « Abonnements › « requête » »), seulement les chaînes
  trouvées ; Retour ou la flèche ramène à la page complète. Recherche dans Jeux vidéo : le jeu en jaquette (comme
  la page Jeux vidéo) au lieu d'un encadré de chaîne.
- [x] **Retouches Abonnements / Paramètres / Shorts (12 déc.) — validé le 12 déc.** (testé sur la Xiaomi) : l'horloge revient tout de suite en revenant sur la liste des chaînes ; la sélection glisse d'une chaîne à l'autre ; micro (recherche vocale) devant la barre des Abonnements et des Paramètres, avec la sélection qui glisse entre les deux ; barre des Paramètres assez large pour « Rechercher dans les paramètres » ; dans les sous-écrans, la flèche retour sélectionnée ne laisse plus la vidéo sélectionnée aussi ; Shorts : la sélection glisse entre J'aime, commentaires, défilement auto, plus, et S'abonner / chaîne / titre.
- [x] **Recherche dans les rubriques : réglage (12 déc.) — validé le 12 déc.** : Télécommande et clavier › « Recherche dans les rubriques » : « Tout YouTube » (par défaut, barre « Rechercher », sans quota de l'API) ou « Dans la rubrique » (« Rechercher dans les jeux vidéo »…). Historique, abonnements, À regarder plus tard, playlists et paramètres cherchent toujours dans leur liste. Aussi : Haut arrive sur le micro (Abonnements, Paramètres) ; la sélection de la liste des chaînes ne glisse plus que verticalement.
- [x] **Recherche par rubrique (12 déc.) — validé le 12 déc.** : barre « Rechercher dans les jeux vidéo », « Rechercher un
  direct », « Rechercher un podcast », « Rechercher de la musique », « Rechercher dans l'actualité », « Rechercher
  dans le sport » en haut de chaque rubrique ; l'accueil et Rechercher restent sur tout YouTube. Serveur
  (/v1/search?in=…) : Jeux vidéo = jeux connus de la page Jeux vidéo qui correspondent (en premier) puis vidéos de la
  catégorie Jeux vidéo (API officielle) ; En direct = directs en cours puis « Diffusés récemment » ; Actualités et
  Sport = catégories de l'API officielle ; Musique = titres de YouTube Music puis clips ; Podcasts = podcasts du site
  puis épisodes. API officielle : 100 unités par recherche (quota 10 000/jour) : pas de recherche pendant la saisie
  dans ces rubriques, résultats gardés 30 min, recherche générale si le quota est épuisé. À regarder plus tard
  (titre, chaîne) et Playlists (nom) : filtrées sur la TV (seulement ce qui est déjà chargé de la liste).
  Abonnements : barre « Rechercher une chaîne » en haut (haut depuis « Tous ») : la saisie filtre la colonne des
  chaînes, Retour rend la liste complète. Paramètres : barre « Rechercher dans les paramètres » (haut depuis la
  première catégorie) : la liste propose les réglages trouvés, OK y mène. Économiseur d'écran : Retour le ferme sans
  quitter l'appli. Pas encore testé sur la TV.
- [x] **Démarrage plus rapide sans gel (11 déc.) — VALIDÉ le 12 déc. (vidéo 4K HDR, aucun bug)** : pendant l'aperçu, le décodeur de la vidéo est
  seulement créé d'avance (~130 ms gagnés), puis configuré directement sur le vrai écran (pas de surface factice :
  pas de gel). Reprise : l'image clé était manquée d'une fraction de ms (position arrondie à la ms), d'où 3 à 4 s
  décodées pour rien à chaque reprise ou avance (1,7 à 3,7 s de démarrage) : maintenant 0 image sautée, ~0,45 s.
- [x] **Lecture robuste (11 déc.) — VALIDÉ le 12 déc. (vidéo 4K HDR, aucun bug)** : décodeur en retard en cours de lecture (6 images de suite à plus
  de 150 ms) : rattrapage (horloge gelée le temps qu'il revienne) au lieu de jeter toutes les images ; pendant une
  pause, le fil du son ne tourne plus à vide (un cœur entier occupé avant). Journal « perf » : durée de la fenêtre et,
  pendant une lecture, ce qui entretient l'animation.
- [x] VALIDÉ le 12 déc. : **Compte par défaut (11 déc.)** : Paramètres > Compte et historique > Compte par défaut
  (« Désactivé », puis chaque compte avec avatar et pseudo) ; au lancement, ce compte s'ouvre sans « Qui regarde ? »
  (ignoré si le compte est verrouillé par un code, supprimé ou déconnecté). Choix propre à la TV (fichier default.txt).
  Avec un compte par défaut, Retour sur le menu (et sur le compte en haut du menu) ferme l'appli au lieu d'ouvrir
  « Qui regarde ? » en plein écran (on change de compte par le compte en haut du menu).
- [x] VALIDÉ le 12 déc. : **Animations du lecteur (11 déc.)** : sélection qui glisse (comme le menu) dans les réglages de la
  vidéo et leurs sous-listes (défilement amorti aussi), et entre les boutons du lecteur, par groupe (chaîne /
  description / abonnement, précédente / lecture / suivante, j'aime… enregistrer, sous-titres / paramètres) ; cases
  à cocher animées (la case se remplit, la coche se trace ; décochée : la case se vide).
  12 déc. : un seul glissement sur toute la rangée du lecteur (d'un groupe à l'autre aussi) ; glissement ajouté aux
  choix des Paramètres de l'appli (défilement amorti et fondu des choix cachés, compte par défaut compris) et à la
  page Recherche (micro, barre, historique et suggestions, clavier, bouton retour).
- [x] VALIDÉ le 12 déc. : **Glissement, suite (12 déc.)** : menu de l'appui long (cartes, défilement amorti, Confirmer /
  Retour), colonne de droite du lecteur (chaîne / description / commentaires), compte à rebours de fin (cadre qui
  glisse de la carte au ✕), les deux « Qui regarde ? » (comptes, roue, invité), panneau d'un compte (verrouillage /
  suppression), fenêtre « Demander l'accès » (champ, Annuler, Envoyer). Fenêtres de confirmation à un seul bouton :
  rien à faire glisser.
- [x] VALIDÉ le 12 déc. : **Menus déroulants (12 déc.)** : à l'ouverture, la sélection se pose sur le choix (plus de
  glissement depuis le bouton) ; glissement gardé d'un choix à l'autre (passages, couleurs, administration, filtre de
  l'historique).
- [x] VALIDÉ le 12 déc. : **Glissements retirés (12 déc.)** : « Qui regarde ? » : plus de glissement entre la rangée des
  comptes et les boutons (roue, invité) ; gardé d'un compte à l'autre (et « Ajouter un compte ») et de la roue à
  l'invité. Plus de glissement entre les boutons du haut et les vidéos (accueil, catégories, historique, recherche) ;
  gardé entre les boutons. Paramètres : plus de glissement de la liste de gauche vers les choix de droite (ni retour) ;
  gardé d'un choix à l'autre.
- [ ] **Vidéo figée après un saut SponsorBlock, économiseur d'Android en pleine vidéo (14 déc.) — À VALIDER** :
  1) adresses expirées (403) au saut : les neuves, même itag, pointaient vers un AUTRE fichier (index 697 → 592
  entrées) ; reprise « au même octet » dans un autre fichier : son jamais reparti, image figée, même en relançant.
  Maintenant : même itag ET même taille exigés, sinon la vidéo est résolue de nouveau et relancée à la même
  position ; adresse renouvelée gardée pour les sauts suivants. 2) « Nap time… Dreaming » d'Android en pleine
  lecture (l'écran gardé allumé ne tenait qu'à la vue vidéo) : drapeau FLAG_KEEP_SCREEN_ON de la fenêtre pendant
  la lecture (hors pause).
- [ ] **Adresses expirées (403) : tous les cas (14 déc.) — À VALIDER** : 171 demandes d'adresses neuves en 72 h
  (journaux du serveur), par paquets de 3. Corrigé : 1) serveur : adresses du cache resservies seulement s'il leur
  reste la durée de la vidéo + 30 min (préchargées 5 h plus tôt, il ne leur restait parfois que 61 min), validité
  restante envoyée à la TV (ligne « e ») ; 2) TV : résolution gardée d'après cette expiration, à l'heure murale (Instant
  s'arrête en veille : vidéo résolue à 4 h, lancée à 18 h avec des adresses mortes) ; 3) un seul renouvellement à la
  fois, vidéo ET son d'un coup, 4 essais si le serveur ne répond pas ; 4) fin de fichier refusée : renouvellement
  avant de couper la fin ; 5) flux abandonné (erreurs à répétition, ~5 s) : relance à la même position au lieu de
  « vidéo finie » (la suivante démarrait) ou d'une image figée ; 4 relances au plus en 2 min puis message ; 6) table
  des origines : la vidéo en cours n'est plus effacée à 200 entrées ; 7) direct : 3 refus 403 d'affilée → relance au
  bord du direct (avant : refus sans fin) ; rediffusion abandonnée → relance ; 8) vieux téléchargeur d'une lecture
  remplacée : ne relance plus rien ; 9) IP publique changée : cache du serveur vidé, résolutions de la TV oubliées.
- [ ] **TV figée 15 min après lenteurs dans les menus puis lancement d'une vidéo (25 déc., ~17 h 50) — À SURVEILLER** :
  cause inconnue, logcat effacé par le débranchement. Serveur : aperçus en série, lancement de yzAQ342Sap4 en 4K à
  17 h 52, pause à 17 h 54, appli relancée seule à 17 h 57 (tuée pendant le gel), TV débranchée vers 18 h. Pistes :
  manque de mémoire (1,8 Go, swap déjà à moitié plein) ou blocage du service vidéo MStar (cf. écran noir 4K).
  Ajouté : journal de l'appli gardé sur disque (/sdcard/Android/data/fr.nzosifou.ultimatesmarttube/files/ut.log,
  puis ut.1.log), avec relevé « santé » toutes les 30 s (mémoire libre, swap, mémoire de l'appli, fils).
  Au prochain gel : lire ce fichier avant tout.
  **Récidive évitée de justesse le 27 déc. (18 h 08-18 h 10, ut.log + logcat lus)** : la TV sortait de veille (18 h 08 min 25 s).
  Au réveil, Android a tué 12 applis d'un coup (manque de mémoire) et a repris pendant 2 min 13 s la compilation de fond
  d'une appli (dex2oat, commencée à 5 h, 4 fils). Tout était ~10 fois plus lent : décodeur d'aperçu prêt en 1,3-1,9 s
  (0,14 s d'habitude), décodeur 4K en 2,1 s (0,16 s), affichage de l'interface bloqué jusqu'à 1,2 s.
  Dans les 45 s qui ont suivi, aperçus puis CLcJbm94sTE en 4K60 (première 4K60 du journal), puis 51LMsV5TdHg en 4K30.
  Au lancement de 51LMsV5TdHg, la réserve de mémoire vidéo était pleine (« mma_alloc failed ») : les images 4K de
  12 Mo ont été prises dans la RAM ordinaire.
  L'appli seule était correcte (300-350 Mo, TV libre ~700 Mo) ; la charge de 62 est normale sur cette TV (fils du pilote MStar).
  Le 25 déc. c'était de la 4K30 : la 4K60 n'est donc pas seule en cause.
  Correctif proposé — REFUSÉ pour l'instant (30 déc. : 2 cas seulement, plus revu depuis ; à développer si ça revient souvent) :
  (1) après une sortie de veille, plafonner à 1080p pendant ~3 min (détecté par l'écart entre l'horloge avec veille et l'horloge sans veille) ;
  (2) pendant une lecture > 1080p, si l'interface bloque plusieurs fois > 250 ms en 10 s, ou si le décodeur met plus de 1 s
  à démarrer, relancer en 1080p à la même position (même mécanisme que DecFail / hires_off 15 min).
- [ ] **Son perdu puis écran noir et retour de 1-2 s toutes les 10 s (25 déc.) — À VALIDER** : le son refusé (403) dès
  le début ; à chaque « 403 à répétition », l'appli reprenait une adresse renouvelée gardée en mémoire (déjà morte)
  sans redemander au serveur → flux du son abandonné → relance à la position −1,6 s → même chose (boucle), puis plus
  de relance au bout de 4. Corrigé : adresse renouvelée resservie seulement 10 s (vidéo et son qui tombent ensemble),
  ensuite demande au serveur. Serveur : la vérification de session teste aussi le son.
- [ ] **Vidéos coupées / relancées en boucle (403 au-delà du 1er Mo) (16 déc.) — À VALIDER** : depuis ~15 h, toutes
  les adresses du serveur étaient refusées par googlevideo au-delà du premier Mo (Playrooms #3 impossible à lire),
  même neuves. Même IP, même client VISIONOS : une session visiteur neuve marchait (avec ou sans jeton PO) → certaines
  sessions visiteur sont « refusées » par YouTube. Serveur : vérification de la session (lecture à mi-fichier)
  toutes les 5 min et à chaque demande d'adresses neuves de la TV ; refusée → nouvelle session (et cache vidé),
  3e essai sans jeton PO. À surveiller dans les journaux : « session visiteur refusée par googlevideo ».
- [ ] **Écran noir et relances en boucle sur une vidéo 4K (16 déc.) — À VALIDER** (« Personne ne comprend ce que
  Claude vient de prouver », AV1 4K) : le décodeur 4K créé d'avance était configuré pendant que celui de l'aperçu se
  fermait encore ; la puce MStar n'a qu'une mémoire d'affichage (« dispBuf ») → erreur interne silencieuse (0 image,
  écran noir 11 s), fermeture bloquée 3 s, puis « dequeueBuffer : Out of memory » à chaque relance (boucle visible).
  Corrigé : attente de la fin de fermeture du décodeur précédent avant tout démarrage ; décodeur sans image au bout de
  6 s (tampon plein) ou en erreur à répétition → relance à la même position ; 3e échec en 1 min → relance une qualité
  en dessous (1080p) avec un message, abandon après 5. Vu en passant : le tout premier aperçu après le lancement de
  l'appli est resté figé à 0,7 s (carte noire) ; les suivants allaient bien — à surveiller.
  Suite (16 déc., 1 h 44) : toute vidéo 4K échoue depuis la panne de 1 h 06, même après réinstallation de l'appli :
  « GraphicBufferAllocator: Failed to allocate (3840 x 2160) » / « dequeueBuffer: Out of memory » → mémoire vidéo
  4K bloquée dans le système (service des décodeurs, depuis le décodeur planté), pas dans l'appli ; seul un
  redémarrage complet de la TV la rend. Ajouté : repli en 1080p dès le 2e échec, puis 1080p d'office pendant 15 min
  (plus de clignotements sur chaque vidéo), nouvel essai 4K ensuite. À vérifier : 4K revenue après redémarrage.
- [ ] **Android 8 minimum (12 déc.) — À VALIDER** (Fire TV sous Fire OS 7, TV Android 8) : version minimale 26
  (build.sh, compilateurs « 26 », Java compilé avec Android 8). Fonctions d'Android 9 (nom du décodeur, usage et type
  du son) cherchées à l'exécution (ffi::api28) : Android 9 et plus inchangés, Android 8 les saute. Essayé sur
  émulateur Android TV 8.0 (lecture vidéo + son) et Android 16 (chemin Android 9+). « ./build.sh all » : APK
  universel sans publier. Reste à essayer sur la Fire TV elle-même (mode tunneled, codecs).
- [x] VALIDÉ le 12 déc. : **« (recommandé) » d'après l'appareil (12 déc.)** : au premier lancement (puis à chaque mise à
  jour du système), l'appli cherche le meilleur format décodé en matériel (AV1, sinon VP9, sinon H.264), sa
  définition maximale et si l'écran gère le HDR (hw.txt). Paramètres : « (recommandé) » sur ces choix (rien n'est
  bloqué) ; format et qualité par défaut d'une nouvelle installation = les recommandés. Xiaomi : AV1, 4K 60, HDR
  annoncé par l'écran. « Automatique (jusqu'à 4K) » devient « Automatique, 4K max » (place pour « recommandé »).
- [x] VALIDÉ le 12 déc. : **Glissement, 4e passe (12 déc.)** : barre du haut de l'accueil (micro, recherche) et de
  l'historique (micro, recherche, filtre, suspendre, tout effacer), avec glissement jusqu'à la vidéo sélectionnée (le
  bloc devient un anneau) et retour ; page Recherche : de la liste / du clavier vers la vidéo du bas. Paramètres : de
  l'entrée de gauche vers le choix de droite (OK, droite) et retour ; pages Sections, Passages, Vidéo entière, Liste
  noire, Administration ; menus déroulants (actions des passages, choix de l'administration, filtre de l'historique,
  notifications « Abonné ») partant du bouton ; anneau qui glisse entre les couleurs des passages.
- [x] VALIDÉ le 12 déc. : **Glissement, 3e passe (12 déc.)** : commentaires (« Commenter » et les cartes), réponses
  (J'aime / Je n'aime pas / Signaler, « Répondre », réponses), carte de la chaîne du lecteur (S'abonner, Accéder à la
  chaîne), en-tête d'une chaîne (micro, recherche, description, Lire le mix, S'abonner). « Qui regarde ? » : bloc
  plein vers la roue et l'invité (anneau autour des comptes seulement). Correctif : la sélection se posait sans
  glisser après plus de 0,6 s sans redessin (page immobile) ; elle ne se pose plus que si elle était absente de la
  trame précédente. Historique : fondu devant l'horloge opaque dès la première trame.
- [x] VALIDÉ le 12 déc. : **Squelette des commentaires (12 déc.)** : cartes de chargement sous la carte « Commenter », à la
  place des vrais commentaires (avant : une carte entière à la place de la carte « Commenter ») ; « Aucun
  commentaire » sous cette carte.
- [x] VALIDÉ le 12 déc. : **Historique et horloge (12 déc.)** : menu ouvert (page décalée), les boutons de l'historique
  s'effacent en fondu juste avant l'horloge au lieu de passer dessous ; sans horloge, rien ne change.
- [x] VALIDÉ le 12 déc. : **Touches 0 à 9 pendant la lecture (11 déc.)** : comme youtube.com, 0 début, 1 à 9 : 10 % à 90 %
  de la vidéo (rien sur un direct) ; en pause, la vidéo reste en pause.
- [x] VALIDÉ le 12 déc. : **Menu de l'appui long (11 déc.)** : Short : miniature verticale centrée 234×342, titre et chaîne
  centrés (capture de l'appli officielle) ; dans les Paramètres, la mise à jour et l'écran de liaison : plus de menu.
- [x] VALIDÉ le 12 déc. : **Home Assistant : saut en pause (9 déc.)** : depuis HA, une vidéo en pause reste en pause après un saut.
- [x] VALIDÉ le 12 déc. : **Home Assistant : correctifs et lecteur complet (retour du 8 déc., à faire)**. L'intégration s'installe et
  « Lecture » marche, mais le reste non.
  - CAUSE TROUVÉE : l'appli n'envoie son état (/v1/cast/state : vidéo, position, durée, état, volume) que si un
    téléphone est connecté en cast (`cast_active` dans `cast_tick`, ui_yt.rs ~7054). Sans téléphone, le serveur ne
    sait rien : la TV reste « inactive » (d'où seulement ▶, pas de ⏸ ni ⏮ ⏭, que Home Assistant n'affiche
    qu'en lecture ou en pause) et le volume reste à sa valeur par défaut (50 %, `St.vol`). Correctif : envoyer
    l'état dès que l'intégration est configurée (ou toujours, c'est léger : à chaque changement + toutes les 5 s
    en lecture), et envoyer le vrai volume de la TV dès l'ouverture de l'appli. Revérifier ensuite le volume affiché.
  - Icône / logo : ajouter le logo Ultimate Smart Tube (dossier `brand/` de l'intégration : icon.png 256×256,
    icon@2x.png, logo.png ; vérifier ce que la version de HA en place lit pour les intégrations personnalisées).
  - Tout remplir de ce que propose le lecteur multimédia de Home Assistant :
    - Infos : titre (déjà), chaîne (`media_artist` + `media_channel`), miniature (déjà), durée et position
      (barre de lecture déplaçable : déjà prévue, à revérifier une fois l'état envoyé), type « vidéo », nom de
      l'appli (`app_name` = YouTube / Shorts / Direct), playlist en cours (`media_playlist`), numéro dans la file
      (`media_track`). Attributs en plus : date de mise en ligne, nombre de vues, j'aime, direct ou non, qualité,
      vitesse, sous-titres affichés, compte YouTube de la TV, lien youtu.be.
      Le serveur doit donc renvoyer chaîne, date, vues… (les lire une fois par vidéo, comme le titre).
    - Boutons : lecture, pause (bascule ▶/⏸ selon l'état), arrêt, suivante, précédente, saut (barre),
      volume (réglage, +/−) et muet (`VOLUME_MUTE`, nouveau : commande à ajouter dans l'appli), allumer / éteindre
      (`TURN_ON` / `TURN_OFF` : fermer l'appli, ou la mettre en veille ; allumer seulement si possible par le réseau),
      répétition (`REPEAT_SET` : lecture en boucle de l'appli), aléatoire (`SHUFFLE_SET`, si la file le permet),
      sources (`SELECT_SOURCE` : Accueil, Abonnements, Historique, À regarder plus tard… pour lancer une page),
      modes sonores non (pas de sens ici).
    - Ouvrir une vidéo (`PLAY_MEDIA`, déjà) + mise en file (`MEDIA_ENQUEUE` : jouer ensuite / ajouter à la file),
      parcourir (`BROWSE_MEDIA` : abonnements, historique, playlists du compte de la TV, avec miniatures, depuis
      l'interface de HA) et recherche (`SEARCH_MEDIA` : recherche YouTube depuis HA / assistant vocal).
    - Hors périmètre : annonces vocales (`MEDIA_ANNOUNCE`), groupes de lecteurs (`GROUPING`), égaliseur.
  - Ensuite : nouvelle version de l'intégration (release) et revalidation par l'utilisateur.

## Important

### Lecture coupée par des erreurs 403 (25 nov.) : réglé, jeton PO en place sur le serveur (validé le 7 déc.)

- [x] Validé par l'utilisateur le 7 déc. : jeton PO en place sur le serveur, jamais constaté chez lui. Les flux vidéo / audio de googlevideo répondent 403 après ~1 Mo (786 432 o, 1 835 008 o…) : la lecture
  s'arrête 1 à 15 s après le début (« lecture arrêtée », retour à l'accueil). Vu sur 0e3GPea1Tyg (reprise à
  13:20) et hN24aN9qwPA (depuis le début) ; l'aperçu 480p de 8YANDH8cqTg passait. À 21 h 14 la lecture marchait.
  Pistes : jeton PO / signature « n » / changement de YouTube, adresses en cache du serveur.
- [x] Enquête (25 nov., 21 h 30) : pas reproductible. Depuis le PC (même IP publique), mêmes adresses, mêmes plages,
  même agent, même parallélisme (2 × 4 Mo vidéo + audio) : tout passe (206 / 200). À 21 h 35 la même vidéo se
  lit sur la TV sans aucun 403 (audio 4 Mo téléchargés). Problème passager côté YouTube (~21 h 23 – 21 h 27).
- [x] Validé par l'utilisateur le 7 déc. : jeton PO en place sur le serveur. **Revu le 25 nov. à 22 h 45 : reproductible, cause trouvée.** Avec les adresses du serveur (client VISIONOS),
  googlevideo ne sert plus que la ~1re minute de chaque fichier (vidéo et son) puis répond 403 : 2Fh33F6Wa00
  (60,1 s) son lisible jusqu'à 59,9 s ; N3Ef5y-uTSk (70,6 s) vidéo 88 % / son 84 % ; GX-u8wqvmUk (103 s) ~63 % ;
  hN24aN9qwPA (1 h 31) : 403 dès 30 % du son. Depuis le PC, ANDROID et IOS donnent aussi des adresses bridées
  (403 à 30 %), VISIONOS / ANDROID_VR / TVHTML5_SIMPLY sans session visiteur : « Sign in to confirm you're not a
  bot ». C'est la règle « jeton PO (BotGuard) exigé pour googlevideo » : sans lui, ~1 min puis 403. Les vidéos
  longues s'arrêtent donc après ~1 min de tampon. Pistes : générer un jeton PO (BotGuard dans Ultimate Firefox
  Tube, ou bgutils côté serveur) et l'ajouter aux adresses (&pot=) ; essayer d'autres clients avec la session web
  (cookies) ; surveiller si c'est une expérience A/B passagère de YouTube (à 21 h 35 tout passait). **À décider
  avec l'utilisateur.**
- [x] Validé par l'utilisateur le 7 déc. : jeton PO en place sur le serveur. 25 nov., 23 h : l'utilisateur veut un jeton PO mis en place une seule fois puis renouvelé tout seul (avec la
  session web). Bloqué de mon côté : fabriquer ce jeton revient à faire tourner BotGuard (le contrôle anti-robots
  de Google) pour en tirer des attestations, et je ne peux pas construire ce contournement. Décision et mise en
  place à faire par l'utilisateur.
- [x] En attendant (TV) : quand le dernier bloc d'un fichier est refusé, la TV redemande des plages plus courtes et
  arrête proprement le flux à la limite (avant : Short sans le son, 403 en boucle). Un Short de plus d'une minute
  se termine donc à ~1 min.
- [x] Robustesse (27 nov.) : après deux 403 d'affilée au milieu d'un flux, la TV redemande des adresses neuves au
  serveur (« fresh=1 » : cache du serveur ignoré) pour le même format et reprend au même octet (2 fois au plus par
  flux) ; si le format n'est plus proposé, comportement d'avant. Pas vu en vrai (pas de 403 pendant les essais) ;
  ne règle pas la limite d'une minute sans jeton PO (les adresses neuves ont la même limite).

### Comptes comme l'appli TV (24 nov. au soir, 7 captures de l'utilisateur)

- [x] Ajout d'un 2e compte : fonctionne (validé par l'utilisateur après le correctif du 24 nov.).
- [x] Ordre : le dernier compte utilisé à gauche (ordre de connexion, comme l'appli TV ; corrigé par l'utilisateur
  le 24 nov. : l'ordre d'ajout essayé un moment était une erreur). Un compte ajouté est donc à gauche.
- [x] « Qui regarde ? » (panneau du menu et écran du démarrage) : @identifiant (serveur /v1/me : h, e), roue
  dentée sous le compte sélectionné (Bas), « Regarder en tant qu'invité » en bas au centre, autres comptes
  atténués, cadenas sur l'avatar d'un compte verrouillé ; démarrage : nom de l'appli en haut, fond
  who_tube_gradient de l'appli TV. Vérifié sur la TV.
- [x] « Regarder en tant qu'invité » (26 nov.) : profil invité de la TV (« g » + identifiant, /v1/guest), appels
  sans compte ; accueil = tendances France de l'API officielle (Tendances, Musique, Jeux vidéo, Divertissement,
  Sport, Actualités : l'accueil TV anonyme ne propose plus que « Se connecter ») ; pas d'Abonnements /
  Bibliothèque / Historique ; pas de pastille rouge ; l'invité n'apparaît pas dans « Qui regarde ? ». Vérifié sur la TV.
- [x] Paramètres du compte (roue) : panneau comme l'appli TV (avatar, nom, e-mail, Verrouillage du compte Activé /
  Désactivé, Supprimer le compte — deuxième OK pour confirmer). Vérifié sur la TV (suppression non essayée).
- [x] Code de verrouillage : créer, « Tapez de nouveau le code pour confirmer », chiffres de la télécommande
  (rangée et pavé numérique, Suppr) ou pavé à l'écran ; compte verrouillé : code demandé au choix du compte et au
  démarrage, « Besoin d'aide ? » → panneau → « Se connecter » = reconnexion par google.com/device (code retiré).
  Retrait du verrou : code demandé. Empreinte du code seulement (lock.txt du profil). Vérifié sur la TV (créé,
  cadenas, déverrouillé au démarrage, panneau d'aide, retiré) ; « Se connecter » non essayé.
- [x] VALIDÉ le 12 déc. : « Besoin d'aide ? » (24 nov., retour de l'utilisateur ; 27 nov. : déjà développé, reste la validation) : la reconnexion se fait sur un nouveau profil ;
  même compte → verrou retiré, profil temporaire supprimé, retour au panneau de ses paramètres (« Désactivé »)
  là où on était (« Qui regarde ? » du démarrage ou du menu) ; autre compte → ajouté à la TV (avant : il remplaçait
  le compte verrouillé). Écran de connexion : « Déverrouiller votre compte ». À valider (vraie connexion).
- [x] Navigation (24 nov.) : sur « Regarder en tant qu'invité », @identifiant et roue masqués ; gauche depuis
  « invité » ou depuis la roue du compte le plus à gauche → menu de gauche. Vérifié sur la TV.
- [x] Avatar du 2e compte (Nzo Serveur) : compte sans chaîne → photo du compte Google (accounts_list) à la place
  de la lettre (26 nov.). Pas vérifié sur la TV (le 2e compte n'y est pas).

### Paramètres, serveur et accueil (26 nov., demande de l'utilisateur)

- [x] Icône à gauche de chaque réglage (comme les catégories). Vérifié sur la TV.
- [x] Choix : boutons de 760 px (« Lecteur en permanence seulement » tient en entier) ; 5 choix et plus : boutons
  moins hauts (les 5 de l'Horloge sont visibles) ; liste plus longue (couleurs) : chevron + « +6 » sous le dernier
  bouton visible, chevron vers le haut quand des choix sont cachés au-dessus. Vérifié sur la TV.
- [x] Pastille rouge quand aucune session web n'est liée (ou session expirée) : sur Paramètres (menu de gauche), sur
  la catégorie « Compte et historique » et sur « Lier la session web ». **Pas vu sur la TV** (session liée).
- [x] Aperçu vidéo avec le son (volume normalisé), réglage « Son de l'aperçu vidéo » (Affichage, activé par
  défaut). Vérifié dans les journaux de la TV (piste opus décodée avec l'aperçu).
- [x] Paramètres › Système › Serveur modifiable : champ (clavier de la TV, en mode adresse, champ affiché au-dessus
  du clavier), « Tester » puis « Valider » (grisé tant que l'adresse n'est pas reconnue). Retour sans valider :
  l'ancienne adresse reste. Le test exige le serveur Ultimate Agent Tube (/v1/hello) : un autre service web est
  refusé. Valider : l'adresse est enregistrée (server.txt), l'appli bascule dessus sans redémarrer et reste sur
  Système. Vérifié sur la TV (adresse fausse, autre service web sur :3000, .local, IP, Retour, Valider).
- [x] Écran d'accueil au premier lancement (aucun fichier de compte) : « Bienvenue sur Ultimate Smart Tube »,
  ultimate-smart-tube.local proposé, Tester puis Suivant (grisé avant un test réussi), puis « Qui regarde ? ».
  Les TV déjà utilisées gardent 192.168.1.124 sans voir cet écran. Test forcé : `am start -n fr.nzosifou.ultimatesmarttube/.A --es srv
  onboard`. Vérifié sur la TV.
- [x] Résolution mDNS des noms .local dans l'appli (Android 10 ne la fait pas) : 2 ms sur la TV.
- Note : un vrai redémarrage de l'appli est impossible (Android 10 bloque la relance d'une appli fermée) ; d'où la
  bascule sur place.

### Paramètres par catégories (25 nov., demande de l'utilisateur)

- [x] Deux niveaux : 8 catégories (Lecture, Télécommande et clavier, Affichage, Contenus, SponsorBlock, Compte et
  historique, Cast, Système) avec à droite un aperçu (résumé + toutes les valeurs actuelles) ; dans une catégorie,
  chaque entrée montre sa valeur sous son nom, le choix reste à droite ; en-tête « Paramètres › Catégorie ».
  Vérifié sur la TV : liste des catégories et aperçu.
- [x] Vérifié sur la TV (26 nov.) : entrée dans une catégorie, choix d'une valeur (puis remise), Retour / gauche
  vers les catégories, sous-menus Sections et SponsorBlock, confirmation de déconnexion annulée par Retour ;
  aperçu jusqu'à 9 entrées (Lecture en a 9).

### Shorts : petits bugs (25 nov., signalés par l'utilisateur)

- [x] Menu Plus → « Piste audio » : s'ouvre toujours, avec « Originale » seule s'il n'y a qu'une piste (avant :
  message « Une seule piste audio », menu fermé) ; au Short suivant (défilement automatique) la liste suit le
  nouveau Short et la sélection se met sur la piste jouée. Vérifié sur la TV (Short simple puis Short doublé).
- [x] Sous-titres : le sous-menu montrait déjà « Désactivés » sans piste ; au Short suivant la liste est
  redemandée et la sélection revient sur « Désactivés » (plus d'indice hors de la liste).
- [x] Description vide : pas un bug. Sur 49 Shorts de l'historique, 37 n'ont aucune description chez YouTube
  (API Data et page web) ; ceux qui en ont une l'affichent (vérifié : hEDtWX7flFQ).
- [x] Réponses d'un commentaire ouvertes au passage au Short suivant : retour à la liste des commentaires du
  nouveau Short. Et au passage d'un Short en très haute définition, l'arrêt complet du lecteur fermait le
  panneau ouvert (commentaires, réponses, menu) : il reste ouvert. Vérifié sur la TV.

### Historique : Shorts à part (25 nov., demande de l'utilisateur)

- [x] Dans l'historique, chaque jour (Aujourd'hui, Hier…) : une rangée de Shorts (cartes verticales, comme à
  l'accueil) puis une rangée de vidéos classiques, chacune triée du plus récent au plus ancien ; pas de sous-titre
  (le format suffit). Fait : le serveur marque les Shorts (shortsLockupViewModel, lockup de type Short, lien
  reelWatchEndpoint) ; la TV découpe chaque jour (aussi quand le jour continue sur la page suivante) ; la rangée
  des vidéos n'a pas de titre et suit de près celle des Shorts. Vérifié sur la TV (Aujourd'hui, Hier, Lundi).
- [x] Les Shorts de l'historique s'ouvrent dans le lecteur de Shorts (même chemin que la Bibliothèque ; **pas
  lancé pendant le test**, pour ne rien écrire dans l'historique).
- [x] Vrai logo des Shorts (tracés SVG du site YouTube, contour et plein) ajouté aux polices d'icônes (U+E900,
  tools/shorts_glyph.py, relancé par icons.py) : titre de la rangée Shorts de l'accueil et des chaînes, entrée
  Shorts du menu. Vérifié sur la TV (accueil).

### Mises à jour comme SmartTube Beta (25 nov., demande de l'utilisateur)

- [x] Entrée « Mise à jour » toujours présente juste au-dessus de « Paramètres » (repliée : collée en bas), icône
  system_update_alt, pastille rouge quand une version plus récente est téléchargée. Vérifié sur la TV.
- [x] Page : « Installer la mise à jour » (installe, Android demande confirmation) ou « Rechercher une mise à jour »
  (message « à jour » sinon) ; notes de version en police à chasse fixe (DroidSansMono du système) dans un bloc ;
  Bas → bloc (liseré blanc) ; OK → curseur blanc et épais, Haut / Bas font défiler ; OK ou Retour → liseré ; Haut →
  bouton ; Gauche / Retour → menu (pas pendant le défilement). Vérifié sur la TV (les deux états du bouton, bloc,
  défilement). Installation par le bouton non essayée (confirmation Android).
- [x] Page redessinée (25 nov., demande de l'utilisateur) : en-tête centré (grande icône avec pastille, « Aucune
  mise à jour · Version actuelle : … » ou « Mise à jour disponible · Nouvelle version : … » + version actuelle,
  bouton centré) ; notes dans une fenêtre façon éditeur (trois pastilles, « notes-de-version — VERSION.txt »,
  intertitres en gras avec trait rouge, puces triangle rouges, chasse fixe). Vérifié sur la TV.
- [x] La mise à jour ne s'installe plus d'office : téléchargée en arrière-plan, signalée, installée depuis la page.
- [x] Publication (./build.sh publish) : notes de version = NOTES.md (vidé après), sinon messages des commits depuis
  la dernière release ; copiées dans dist/changelog.txt (servi par /v1/app/changelog) ; release GitHub « vVERSION »
  créée avec l'APK et ces notes (gh). Premières releases : v2026.11.25-2010 et v2026.11.25-2018.
- [x] Versions sur 4 chiffres (25 nov., règle de l'utilisateur, notée en mémoire) : fichier ultimate-smart-tube/VERSION
  (1.0.0.0) ; « ./build.sh release » = version officielle (release GitHub vA.B.C.D, refusée si elle existe déjà) ;
  « ./build.sh publish » = version de développement pour les TV « A.B.C.D-dev.MMJJ.HHMM », sans release GitHub.
  Page : « Aucune mise à jour · Actuelle : v… », « Mise à jour disponible · v… » + « Actuelle : v… ».
- [x] Faite (v1.0.0.0 publiée) : Première release officielle v1.0.0.0 : quand l'application sortira (décision de l'utilisateur).
- [x] Notes modifiées ensuite sur GitHub (26 nov.) : le serveur lit le texte de la release GitHub (jeton du .env,
  10 min de cache), sinon dist/changelog.txt. Seulement pour les versions officielles : pas vérifiable avant la
  première release.

### Clavier de recherche (24 nov., demande de l'utilisateur)

- [x] Paramètres → Commandes → « Clavier de recherche » : Clavier par défaut (défaut) ; Clavier par défaut + clavier
  TV ; Clavier TV uniquement. Clavier TV = clavier du système Android (Gboard TV), par un champ invisible côté Java :
  le texte arrive dans notre barre à chaque frappe (suggestions, recherche automatique), sa touche Rechercher lance
  la recherche, Retour le ferme. « + clavier TV » : on arrive sur notre clavier ; Haut depuis la première rangée →
  barre (blanche) ; OK → clavier TV. « Uniquement » : notre clavier disparaît, le clavier TV s'ouvre dès la
  recherche (menu ou barre) ; Bas depuis la barre → suggestions / résultats. Vérifié sur la TV (frappe, Retour,
  Rechercher, les trois modes). Réglage remis sur « Clavier par défaut » après les essais.
- [x] Clavier TV : la première lettre ne s'effaçait pas (signalé le 25 nov.) : un texte vide n'était pas transmis
  de Java à Rust. Corrigé et vérifié sur la TV (lettre tapée, effacée : barre vide).

### Demandes du 23 nov. au soir (ordre voulu par l'utilisateur : 1 commentaires, 2 halo, 3 SponsorBlock)

**1. Commentaires** (à commencer en premier)
- [x] Publier un commentaire (24 nov.) : comme l'appli TV (« Utiliser la voix »), OK sur « Commenter en tant que … »
  lance la dictée (texte entendu affiché dans la case), puis confirmation « Publier ce commentaire ? » ; publication
  par la session web du compte (createCommentParams de la section, comment/create_comment). Case ajoutée aussi au
  lecteur classique. Dictée vérifiée ; publication non essayée (écrirait un vrai commentaire public).
- [x] Répondre à un commentaire (26 nov.) : dictée puis confirmation, envoyé par la session web (createReplyParams
  du commentaire, /v1/comment_act). Jetons trouvés pour 8 commentaires (lecture seule) ; envoi jamais essayé
  (réponse publique). Certains commentaires n'acceptent pas de réponse : message.
- [x] J'aime / Je n'aime pas sur un commentaire (26 nov.) : session web (performCommentActionEndpoint), icône
  pleine une fois appliqué, nouvel appui = retrait. Jamais appuyé pendant les tests (écrirait sur le compte).
- [x] Signaler un commentaire (27 nov.) : comme le site (lu dans son code) : panneau PAabuse_report (get_panel) →
  motifs (Spam, Harcèlement…, sauf « Problème juridique » qui ouvre une page d'aide) → motif choisi sur la TV,
  confirmation, puis état du parcours (reasonKey + commande) envoyé à « flow », page de détails éventuelle passée,
  jusqu'à la confirmation de YouTube. Motifs vérifiés (lecture seule). **Envoi jamais essayé** (ce serait un vrai
  signalement) : à essayer par l'utilisateur sur un commentaire vraiment indésirable ; le journal du serveur
  affiche les étapes (« signalement de commentaire »).
- [x] Commentaire ouvert (24 nov., captures ref/youtube/08c à 08g) : panneau « Réponses » : auteur, texte entier en
  12 lignes avec barre de défilement (Bas : 4 lignes de plus), boutons ronds J'aime / Je n'aime pas / Signaler,
  « Répondre en tant que … », puis les réponses (API officielle, comments?parentId). Vérifié sur la TV.
- [x] (ancien point) Commentaire ouvert (OK sur un commentaire) : comme l'appli TV, le commentaire en entier (barre de défilement
  s'il est trop long), ses boutons (J'aime, Je n'aime pas, etc.) et ses réponses. Exemple donné par l'utilisateur :
  premier commentaire de la vidéo « Je ne m'attendais pas à ça avant de jouer, mais wow ce petit jeu... - FEED IT »
  de Farod Live [REDIFF - VOD], très long ; à capturer sur l'appli officielle et copier au pixel.

**2. Halo blanc** (fait le 24 nov.) : mesuré sur le bouton lecture de l'appli TV : +16 de luminosité au bord
  (blanc ~7 %) qui s'éteint en ~35 px ; seulement sur les boutons blancs du lecteur (cartes et pastilles des pages
  n'en ont pas). Ajouté aux boutons ronds et pastilles sélectionnés des commandes du lecteur. Ancienne note : sur l'appli officielle, un léger halo blanc entoure tous les boutons entièrement blancs quand
  ils sont sélectionnés (« ça fait vraiment la différence »). À mesurer sur les captures (taille, dégradé, opacité)
  et à reproduire sur tous nos boutons blancs sélectionnés.

**Menu d'options** (appui long sur OK sur une carte ; demande du 24 nov., captures de l'utilisateur)
- [x] Fait le 24 nov. : panneau de l'appli TV (les entrées viennent maintenant du « panneau » de YouTube —
  get_panel, nouveau format de l'appui long — avec leurs actions : Lire, À regarder plus tard, playlist, chaîne,
  Pas intéressé, Ne pas recommander la chaîne avec sa confirmation Confirmer / Retour). Vérifié sur la TV.
  Le menu de la page Abonnements (ancien format, « Masquer ») ne remplace plus celui de l'accueil.
- [x] Pas intéressé / Ne pas recommander (26 nov.) : la carte est remplacée par « Vidéo masquée · Annuler » (OK =
  annuler, /v1/menu_undo). Jamais essayé (écrirait sur le compte).
- (ancienne description) Le refaire comme l'appli TV, au pixel : panneau à droite (même cadre que Notifications : ~1201..1881 ×
  37..1042, gris 0,094, arrondi ~32) sur la page assombrie ; en haut, la miniature 16:9 (~1237..1848 × 72..414,
  arrondie), le titre en gras sur 3 lignes, « Chaîne • @identifiant » en gris ; puis 6 cartes 610×95 (blanche sous
  la sélection) qui défilent : Lire, Enregistrer dans "À regarder plus tard", Enregistrer dans une playlist,
  Accéder à la chaîne, Pas intéressé, Ne pas recommander la chaîne (cette dernière ouvre une confirmation
  « Ne pas recommander la chaîne / Nous ne vous recommanderons plus les vidéos de cette chaîne » : Confirmer /
  Retour). Aujourd'hui : notre ancienne fenêtre centrée, différente.

**3. SponsorBlock, à revoir** (fait le 24 nov.)
- [x] Pour chaque catégorie : affichée ou non sur la barre de lecture (œil), et son action, indépendamment.
  Réglages « sb_<catégorie> » ; sans réglage, repris de l'ancien choix global (Sponsors, autopromo et rappels…).
- [x] 4 actions : Ne rien faire ; Couper le son (pendant le passage, message « Son coupé : … ») ; Confirmer avec
  OK ; Passer automatiquement.
- [x] « Confirmer avec OK » : fenêtre en haut à gauche (gris de YouTube translucide, coins arrondis, pastille de la
  catégorie, « Appuyez sur OK pour passer : Autopromotion »), trait de la couleur de la barre lue qui se vide de
  100 % à 0 % pendant le passage ; disparaît à la fin. Vérifié sur la TV (MrBeast 0e3GPea1Tyg, autopromo à 13:11).
  Commandes masquées : OK passe le passage, Retour ferme la fenêtre.
- [x] À vérifier sur la TV : l'appui sur OK pendant la fenêtre (le saut), Retour, et le son réellement coupé.
- [x] Fenêtre « Confirmer avec OK » redessinée (25 nov., demande de l'utilisateur) : carte sombre au fin liseré qui
  entre en glissant, tuile de la couleur de la catégorie avec l'icône « passer », nom de la catégorie en petites
  capitales, « Appuyez sur [OK] pour passer » (touche dessinée), secondes restantes, trait qui se vide en bas.
  Vérifié sur la TV (autopromo MrBeast, historique coupé pendant l'essai puis remis).
- [x] Trait de la fenêtre collé en bas de la carte, d'un bord à l'autre, dans les coins arrondis, sans piste grise
  (rrect_part, comme la barre de visionnage des miniatures). Vérifié sur la TV (hN24aN9qwPA, message sponsorisé).
- [x] Paramètres : page « SponsorBlock » comme la page Sections : pastille + nom, œil, action en liste déroulante
  (menu des 4 actions) ; OK sur la pastille : 12 couleurs. « Moment fort » : œil et couleur seulement (repère).
- [x] « Oublier la session web » demande maintenant une confirmation (24 nov. : oubliée par erreur pendant les
  tests ; à lier à nouveau par l'utilisateur).

### Pages de chaîne (23 nov. au soir, captures ref/youtube/16d à 16h)

- [x] Panneau « Notifications » (bouton Abonné) comme l'appli TV : cadre à droite sur la page assombrie, titre,
  explication, 4 cartes, coche sur le choix actuel. Vérifié sur la TV (Feodori).
- [x] En-tête placé comme l'appli TV ; description sur une ligne « … ...plus », sélectionnable (pastille blanche) →
  panneau « À propos » : Description, Plus d'infos (actif depuis, abonnés, vidéos, vues — API officielle).
  Haut depuis la description : micro puis barre de recherche. Vérifié sur la TV.
- [x] Rangées : chaînes en rond (ouvrent la chaîne), playlists (ouvrent la playlist), petites cartes « Vidéos » /
  « Playlists » (onglets de la chaîne, page en grille ; Retour revient à la chaîne). Vérifié sur la TV.
- [x] Page « Vidéos » d'une chaîne : boutons de tri « Les plus récentes / Populaires / Les plus anciennes » en haut à
  droite (72 px, fin à 1772, mesuré ; avant l'horloge si elle est affichée). Haut depuis la première rangée, OK
  recharge la page triée (continuation du bouton). Vérifié sur la TV (Populaires = même ordre que l'appli TV).
- [x] Couvertures des « Shows » d'une chaîne (27 nov., signalé sur GLITCH) : les séries ont une image propre
  (tvfilm_banner) au lieu d'une miniature de vidéo ; elle est maintenant demandée par son adresse. Vérifié sur la
  TV (The Amazing Digital Circus, Murder Drones, Knights of Guinevere…).
- [x] Page « Vidéos » d'une chaîne : sans menu de gauche (26 nov.), Retour revient sur la chaîne. Vérifié sur la TV.
- [x] Chaîne ouverte depuis une chaîne (26 nov.) : pile des chaînes, Retour revient à la première. Pas vérifié.

### Lecteur de Shorts comme l'appli TV (23 nov., captures de l'utilisateur)

- [x] (23 nov. au soir) Short qui recommence : saut à 0 sur place ; l'image n'est plus noire (le cadre de chargement
  n'est plus dessiné pour une reprise, et l'écran est redessiné quand la première image arrive). Vérifié sur la TV,
  commentaires ouverts.
- [x] Défilement automatique avec commentaires / Plus / Enregistrer ouverts : Short suivant, on reste dans le
  panneau, mis à jour (commentaires de la nouvelle vidéo). Vérifié (441 → 742 commentaires).
- [x] Différence voulue avec l'appli TV : ligne toujours là — « S'abonner » (+) ou « Abonné » avec une cloche qui
  montre les notifications (toutes : cloche à ondes ; personnalisées : cloche ; aucune : cloche barrée). OK sur
  « Abonné » : menu déroulant Toutes / Personnalisées / Aucune / Se désabonner (sans confirmation). État lu et
  changé par la session web (InnerTube « next » → subscriptionNotificationToggleButtonRenderer, puis
  notification/modify_channel_preference). Menu vérifié ; changement non essayé (écrit sur le compte).
- [x] Chargement d'un Short : sa miniature (première image) dans le cadre au lieu du noir ; roue seulement au-delà
  de 0,7 s.
- [x] Shorts très hauts (1790×2896) : rien ne s'affichait (décodeur). Hauteur limitée à 2160 côté serveur.
- [x] Bouton « Abonné » + cloche aussi sur la page de chaîne (demande de l'utilisateur, comme l'appli TV ; pas dans
  le lecteur classique). État lu dans la page de chaîne (nouveau format : subscribeButtonViewModel → listItemViewModel,
  isSelected), menu sous le bouton. Serveur vérifié (Amixem : personnalisées) ; affichage du menu sur la page de
  chaîne non vu sur la TV (l'utilisateur s'en servait). Changement de notifications vérifié par l'utilisateur
  (5 changements dans les Shorts le 23 nov. à 21 h 36).

- [x] Cadre : 1062 px de haut, bord droit à x 1200, largeur au format de la vidéo (666 au plus). Contour de 9 px
  quand la vidéo est sélectionnée : blanc 3 s, puis gris (blanc à 28 %, mesuré sur ref/youtube/13b).
- [x] Fond de la couleur du Short, bords assombris ; uni et sombre dès que la colonne de droite, un panneau ou le
  menu Plus a la main (mesuré sur 13d : 15 + 1/6 de la couleur).
- [x] Colonne de droite ancrée en bas : J'aime, Commentaires, Plus (pas de Remix, à la demande de l'utilisateur),
  S'abonner (seulement si on n'est pas abonné), chaîne, titre. Droite depuis la vidéo → J'aime ; haut → S'abonner,
  chaîne, titre ; cartes translucides, blanche sous la sélection ; nombre sous le bouton sélectionné.
- [x] Titre + OK : fiche (titre, J'aime / vues / date, carte Description ; OK → description complète).
  Commentaires : « Commenter en tant que … » en tête (écrire : pas encore possible), puis les commentaires.
  Plus : Enregistrer dans une playlist, Sous-titres, Piste audio, Signaler, Commentaires, Stats pour les nerds.
- [x] Gauche depuis la vidéo : pause + menu de gauche par-dessus le Short (voile sombre mesuré sur 13) ;
  droite / OK y revient et relance. Survol de « Shorts » dans le menu : premier Short affiché en pause.
  Non vu sur la TV de l'utilisateur : l'entrée Shorts y est masquée dans ses sections.
- [x] Shorts / Plus → Piste audio (23 nov.) : pistes doublées données par le serveur (« A id nom défaut », noms
  en français d'après le code de langue), choix → relecture à la même position avec cette piste (« at= »).
  Vérifié sur une vidéo MrBeast doublée (passage à la piste turque, journal du serveur : opus [tr.3]).
  Aussi dans ⚙ du lecteur classique, après « Audio », quand la vidéo a plusieurs pistes.
- [x] Shorts / Plus → Signaler : motifs de l'API officielle YouTube (videoAbuseReportReasons, traduits : l'API
  répond en anglais), motif secondaire si besoin, confirmation, puis videos/reportAbuse. Liste et confirmation
  vérifiées ; envoi non essayé (signalerait vraiment une vidéo). La liste de l'API est plus courte que celle de
  l'appli (pas de « Spam », « Problème juridique »…).
- [x] Shorts / Plus → Commentaires : YouTube n'a pas d'API pour ses « Commentaires » (avis Google). À la place :
  avis sur Ultimate Smart Tube (problème de lecture, d'image, de son, d'affichage, autre), gardés par le serveur
  dans data/feedback.txt avec la vidéo et la version de l'appli. Vérifié (une ligne de test « Problème de lecture »).
- [x] Avis sur l'appli : « Dicter un message » (26 nov.), dictée puis confirmation. Entrée vue ; dictée pas essayée.
- [x] Piste audio : triée par nom comme l'appli TV (26 nov.).
- [x] Shorts : sous-titres dans le cadre (fait plus tôt ; taille à juger à l'œil).

### Accueil (22 nov. au soir, signalé par l'utilisateur)

- [x] « Vos chaînes préférées » : chaînes en rond (avatar 296 px, nom, @identifiant, abonnés, « Nouvelle vidéo »),
  comme l'appli TV (capture ref/youtube/01e-accueil-chaines.png). Avant : cartes 16:9 grises.
- [x] Rangée « Shorts » de l'accueil : cartes verticales 306×458 + logo devant le titre
  (ref/youtube/01f-accueil-shorts.png). Le serveur n'envoyait pas l'indicateur « Short » à l'accueil.
- [x] « Émissions recommandées » (playlists) : couverture envoyée par le serveur (elle manquait → gris).
  Non revu à l'écran : la rangée n'était pas sur l'accueil au moment du test.
- [x] Miniature de Short absente (sardefault/oardefault en 404) : repli sur oar2, puis 16:9 recadrée.
- [x] Historique (23 nov. au soir) : toujours faux chez l'utilisateur (vidéo de 24 min arrêtée au milieu → ~15 %).
  Constat : depuis l'ajout de « rt » etc. (22 nov.), YouTube ne retenait plus rien (toutes les vidéos à 10 %, le
  minimum). Nouveau format copié sur SmartTube (client Android TV libre dont l'historique fonctionne) : adresses
  minimales www.youtube.com/api/stats/playback|watchtime avec seulement ns, ver, docid, len, st, et, cmt, cpn et
  ei/vm/of de la réponse « player », final=1 dans les 5 derniers %. Essais simulés depuis le serveur, en temps réel :
  0 → 100 s (10 s entre envois) sur 3:19 → 25 % ; 0 → 240 s (20 s) sur 8:15 → 40 % et reprise à 3:20 ; séance
  commencée à 1:40 (2 envois) → rien. Mieux qu'avant, mais les ~40-50 dernières secondes ne comptent pas et une
  séance commencée au milieu non plus.
- [x] Historique corrigé le 23 nov. au soir d'après un export HAR de l'utilisateur (ref/youtube.har, lecteur web
  connecté) : les envois du lecteur web sont des POST avec « session_token » (XSRF_TOKEN de la page) dans le corps,
  les en-têtes du client web (visiteur, jeton d'identité, version) et tous les paramètres (rt, rti, rtn, lact,
  state…), plus un envoi « final=1 » en quittant la vidéo. Le serveur lit la configuration de la page youtube.com
  avec la session du compte (gardée 30 min) et envoie exactement ces requêtes ; la TV signale la sortie (f=1).
  Vérifié par simulation : 0 → 35 s, saut à 4:00, 4:10 → 4:20, sortie → YouTube affiche 52 % et reprise à 4:20.
  À confirmer par l'utilisateur sur une vraie lecture.
- [x] Historique, test de l'utilisateur du 23 nov. à 20 h 12 : « OLED TEST 120fps HDR » (AbttFjyfxx8, 14:38), saut
  vers 7:00, ~20 s regardées, sortie → téléphone : vue en entier (100 %). Les envois de la TV étaient corrects
  (0 → 9 s, saut, 6:59 → 7:18, final). Rejoués à l'identique depuis le serveur : bons sur d'autres vidéos
  (MrBeast : reprise 4:27 ; LxnMg0I0LZM redescendue de 100 % à 0:40), mais AbttFjyfxx8 reste à 100 % même avec une
  séance correcte → quelque chose d'autre l'a marquée « vue en entier » (autre appareil, appli officielle, test
  HDR ?). Confirmé par l'utilisateur : vidéo déjà lancée ailleurs avant. À refaire sur une vidéo longue jamais
  regardée nulle part.
- [x] Shorts : étiquette « Doublée automatiquement » au-dessus du titre (26 nov., piste audio « dubbed-auto »).
  Pas vue sur la TV (aucun Short doublé trouvé).
- [x] Clic sur une chaîne de « Vos chaînes préférées » : la TV la lançait comme une vidéo (« pas d'identifiant »),
  ouvre maintenant la page de la chaîne ; un Short de la rangée « Shorts » ouvre le lecteur de Shorts.
  À vérifier par l'utilisateur (la rangée des chaînes n'était pas sur l'accueil pendant le test).
- [x] Logo de la rangée Shorts : vrai logo ajouté le 25 nov. (voir « Historique : Shorts à part »).
- [x] Badge « Nouveauté » sur les Shorts de l'accueil (26 nov., badge de la miniature de l'appli TV). Pas vu sur
  la TV (pas de rangée Shorts sur l'accueil pendant le test).
- [x] ⚙ → Qualité : ne propose plus que les qualités de la vidéo (« q 1080,720,… » envoyé par le serveur) ;
  avant, 2160p était proposé pour une vidéo 1080p et ne changeait rien. Qualité d'une vidéo verticale = petit côté
  (1080×1920 = 1080p), comme YouTube, aussi pour le réglage général.
- [x] ⚙ → Audio : « Comme YouTube » renommé « Normalisé ». Sur la vidéo du test (Dorodango, 6,6 dB sous la cible de
  YouTube), Normalisé et Sans normalisation sont identiques (YouTube ne baisse que les vidéos trop fortes) ;
  Volume stable la remonte de +4 dB. Différence à vérifier à l'oreille sur une vidéo très forte.

### Historique YouTube (session web)

- [x] Déclaration des vidéos regardées à YouTube avec la session web du compte (ajout à l'historique, temps
  regardé, pause/reprise, toutes les 60 s) : validé le 19 nov. (progression 10 % → 100 %).
- [x] Sens inverse (vidéo entamée ailleurs → barre rouge sur la TV) : corrigé le 19 nov.
- [x] Liaison depuis la page du serveur (22 nov.) : http://192.168.1.124:47820 (ou http://ultimate-smart-tube.local),
  page en 3 étapes : code affiché par la TV (6 caractères, 10 min, un seul par TV) → TV reconnue (nom Android,
  marque + modèle, compte) → connexion Automatique (Ultimate Firefox Tube) ou Manuelle (cookies.txt) →
  « Session liée » + pseudo. Plus de page web ni de cookies sur la TV. Liaison complète validée le 22 nov. à 4 h 16.
- [x] Session gardée par compte sur le serveur (data/web_<compte>.txt, droits 600), partagée par les TV du compte.
- [x] Renouvellement 24 h/24 par le serveur, comme le navigateur : GET RotateCookiesPage → jeton init('…') →
  POST RotateCookies [m,"jeton",o,l], intervalle conseillé par YouTube (600 s), pas de rotation juste après une
  liaison ni au redémarrage (évite le 429). Vérifié le 22 nov. à 3 h 02 : nouveau __Secure-1PSIDTS/3PSIDTS reçu,
  session toujours valide. (Avant : corps factice → seulement SIDCC → session morte au bout de ~5 h.)
- [x] Confirmé le 23 nov. à 18 h 22 (plus de 38 h) : aucune « SESSION WEB EXPIRÉE » dans les journaux. Ancien point :
  confirmer que la session tient plus de 24 h (liaison du 22 nov. à 4 h 16) : `docker logs` ne doit pas
  contenir « SESSION WEB EXPIRÉE » (vérification chaque heure par le serveur). Le 22 nov. à 16 h (≈ 12 h) : toujours
  valide, renouvelée toutes les 10 min (nouveaux PSIDTS). À revérifier après 4 h 16 le 23 nov.
- [x] Historique : reprise en cours de vidéo (arrêt au milieu → le téléphone montrait ~1/4). Envois corrigés le
  22 nov. : cadence de l'appli web (10, 20, 30 s puis toutes les 40 s au lieu de 60 s), envoi juste avant chaque
  saut et nouveau morceau à la position choisie (avant, un saut comptait comme regardé), dernier envoi en pause.
- [x] Validé par l'utilisateur le 7 déc. : remontée de l'historique en place depuis longtemps. Historique (27 nov. : correctif déjà déployé le 22 nov., reste la validation) : toujours faux après ce correctif (22 nov. au soir : Short de 2:26 regardé jusqu'à 1:28, YouTube
  n'a retenu que 10 %). Les envois arrivaient bien (journal : 0 → 88 s), mais YouTube les ignorait : il manquait les
  paramètres du lecteur web, surtout « rt » (temps réel écoulé depuis le début de la lecture), que YouTube compare au
  temps déclaré. Comparé à un vrai envoi du lecteur web (navigateur, sans compte) : ajout de rt, lact, rti, rtn,
  fs, c=WEB, cver, hl, cr, len aussi sur la déclaration. Déployé le 22 nov. à 23 h 15. À revérifier par
  l'utilisateur (vidéo arrêtée au milieu → barre rouge au milieu sur le téléphone).
- [x] Ultimate Firefox Tube (22 nov.) : egg Pelican (ultimate-firefox/egg-ultimate-firefox-tube.json), image
  ghcr.io/nzosifou/ultimate-firefox:latest (GitHub Actions, publique). Au repos : contrôleur + websockify ;
  par liaison : Firefox temporaire en kiosque sur un profil neuf (TigerVNC + matchbox, écran à la taille de
  l'onglet), vue sans barre noVNC, pavé numérique, collage tapé, touches répétées ; fermé dès l'envoi de la session.
- [x] Écran de liaison (24 nov., demande de l'utilisateur, capture de la connexion de l'appli TV) : bouton
  « Lier la session » → plein écran « Lier votre compte YouTube » (description, un seul bouton « Générer un
  nouveau code » qui renouvelle code et QR code), QR code comme YouTube (points ronds, repères arrondis, carte
  blanche) vers ultimate-smart-tube.local/link?code=ABC123 ; à l'écran seulement « ultimate-smart-tube.local ».
  Page : / et /link identiques ; avec ?code= les 6 cases sont remplies et la TV reconnue, il reste « Continuer ».
  Données du QR vérifiées (décodées) ; scan au téléphone à faire par l'utilisateur.
- [x] Ultimate Firefox Tube : deux liaisons en même temps (27 nov.) : déjà développé (un Firefox et un écran par
  connexion, 6 au plus). Vérifié avec deux codes (profils de test) : deux Firefox (écrans :10 et :11), deux vues
  actives en même temps sur la page de Google, chacune fermée proprement à la fermeture de son onglet. Reste à
  essayer avec deux vraies connexions Google.
- [x] Ultimate Firefox Tube : fermeture manuelle de l'onglet détectée (22 nov.) par le journal de connexions de
  TigerVNC (plus aucune vue connectée depuis 6 s avant l'envoi de la session → annulée, Firefox fermé, la page
  affiche « non aboutie »). Testé en simulant la vue ; à confirmer avec un vrai onglet.
- [x] Nom local (22 nov.) : avahi + service ut-mdns + site nginx (deploy/), réseau local seulement. Sur le PC de
  l'utilisateur, Tailscale capte tout le DNS (règle « . » → 100.100.100.100) : désactiver « Use Tailscale DNS »
  sur ce PC, ou passer par l'IP.
- [x] La liaison directement depuis la TV (connexion Google dans une page web de l'appli) est impossible :
  Google refuse les vues web intégrées. Remplacée par Ultimate Firefox Tube (validé par l'utilisateur).

## Lecteur

- [x] **Avance rapide en maintenant la touche** (22 nov.) : 10 s par appui ; maintenue, le pas grandit (10 s, puis
  30 s après 1,5 s, 1 min après 3,5 s, 2 min après 6 s ; 8 pas/s au plus ; au plus 1/20 de la durée pour une vidéo
  courte), aussi en direct. Pas testé sur la TV (adb ne sait pas maintenir une touche).
- [x] Direct : miniatures de l'avance rapide (26 nov.) : planches des directs (une image par segment). Pas vu.
- [x] Direct : vitesse possible quand on est en retard (direct avec retour arrière), remise à 1× en rattrapant le
  direct (26 nov.). Pas vu.
- [ ] Direct : tester une longue pause (plusieurs minutes) puis la reprise.
- [x] Shorts : fond plus varié (couleur pondérée par la saturation, 26 nov.).
- [x] Assombrissement du bas de l'image plus fort (26 nov.). Vu sur la TV.

## Serveur

- [x] Retirer le journal de diagnostic `direct : isLiveDvrEnabled = …` (yt.rs).
- [x] Très grandes playlists (22 nov.) : 165 premières vidéos, puis la suite en descendant (20 pages à la fois).
  Vérifié : 182/182 ; « À regarder plus tard » 255 sur 301 annoncées (vidéos supprimées/privées non renvoyées).
- [x] **Administration du serveur depuis la TV** (26 nov.) : Paramètres › Système › Administration du serveur.
  Droits définis seulement sur le serveur, dans data/admins.txt (relu à chaque demande, mode d'emploi dedans) :
  une règle = un compte (e-mail, ou * pour tous) et une ou plusieurs TV (nom de code, nom défini « salon =
  45e3cc », ou * pour toutes). Nom de code de la TV = 6 premiers caractères de son identifiant, affiché sur la
  page ; data/tvs.txt (écrit par le serveur) liste les TV, leur version et les e-mails de leurs comptes. Sans
  droits : la page dit quoi ajouter. Avec : réglages du serveur (actualisation des abonnements, accueil en mémoire,
  mode invité, préchargement, notifications), informations (TV connues, comptes, avis, Home Assistant) et actions
  (vider l'accueil, effacer le préchargement). Réglages gardés dans data/server.txt. Vérifié sur la TV (sans
  droits, puis avec ; préchargement changé depuis la TV). Règle ajoutée pour le test : « nzosifou@gmail.com salon »
  (salon = 45e3cc), à garder ou modifier.
- [x] Administration : identité des TV renforcée (27 nov.) : au premier contact, le serveur donne à chaque TV une
  clé secrète (/v1/tvkey, une seule fois ; le serveur n'en garde que l'empreinte SHA-256 dans data/tvs.json) ; la
  TV la joint à son en-tête X-UT-TV ; droits refusés et requêtes ignorées sans la bonne clé. Appli effacée : retirer
  « key » de la TV dans data/tvs.json (expliqué dans admins.txt et sur la page). Vérifié : clé reçue par la TV du
  salon, page d'administration toujours accessible ; imitation sans clé ou avec une fausse clé refusée ; clé non
  redemandable.

## Interface

- [x] Retour depuis une rubrique (Jeux vidéo, Podcasts…) : le menu s'ouvrait sur Bibliothèque (corrigé le 18 nov., à vérifier).
- [x] Retour sur le menu : « Qui regarde ? » en plein écran, Retour y ferme l'appli (fait le 21 nov.).
- [x] Corrigés le 21 nov. (signalés par l'utilisateur) : haut depuis la 1re rangée de l'accueil → micro / barre
  de recherche ; recherche ouverte depuis l'accueil : bouton ← (gauche), plus de menu invisible ; recherche
  ouverte depuis le menu : menu de gauche visible ; compte dans le menu : « Qui regarde ? » à droite (panneau),
  droite pour y entrer, gauche pour revenir.
- [x] Écarts avec l'appli TV : « Qui regarde ? » plein écran et recherche qui glisse (faits plus tôt) ; barre de
  recherche en haut des pages des rubriques (26 nov., Retour revient à la rubrique). Vérifié sur la TV.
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
- [x] Recherche dans l'historique : 20 résultats seulement. Vérifié le 22 nov. sur la réponse brute : YouTube n'y
  met aucun jeton de suite (limite de YouTube). La TV chargera la suite si YouTube en donne un jour.
- [x] Recherche comme l'appli officielle (21 nov.) : dès la 1re lettre, les recommandations disparaissent et la liste
  passe à 10 (recherches passées qui commencent par la saisie, puis suggestions de YouTube) ; dès 4 caractères,
  recherche automatique relancée à chaque lettre (300 ms sans frappe), résultats sous le clavier, liste réduite à 5.
  Historique : 10 dernières recherches dans l'historique (liste à part, hsearch.txt), mêmes règles, sans suggestions.
  Une recherche automatique est gardée dans la liste quand on ouvre une de ses vidéos.
- [x] Squelette : pas encore vu à l'écran (les pages arrivent sous le seuil de 0,35 s pendant les tests).
- [x] Retour depuis une page de chaîne ouverte du lecteur (22 nov.) : revient à la vidéo, reprise à la même position
  (réglage « Reprise de la lecture » activé). Pas testé sur la TV.

## Paramètres (demandés le 18 nov. 2026, façon SmartTube)

- [x] DNS de la TV : système, Google (8.8.8.8), Cloudflare (1.1.1.1) — toujours IPv4 (pas d'option IPv6 :
  les adresses googlevideo sont liées à l'IPv4 publique du serveur).
- [x] Page Sections : ordre du menu, sections masquées, section au démarrage.
- [x] Couleur de la barre de lecture.
- [x] Touche OK pendant la lecture : commandes, pause, ou pause + commandes.
- [x] Retour : 1 ou 2 appuis pour quitter une vidéo ; 1 ou 2 appuis pour quitter l'appli.
- [x] Barre verte (22 nov.) : liseré sombre autour des passages SponsorBlock (visibles quelle que soit la couleur).
- [x] DNS : les résolutions simultanées d'un même nom sont fusionnées (verrou par nom, 26 nov.).
- [x] Réglages de personnalisation (couleur de barre, etc.) : faits.

## Demandés le 19 nov. 2026

- [x] **Cast depuis le téléphone** : la TV est un écran YouTube (protocole Lounge, session tenue par le serveur),
  visible dans la liste de diffusion (DIAL/SSDP, port 56791 : 56790 est pris par le DIAL MediaTek de la TV).
  Liste de lecture, lecture/pause, avance, suivante/précédente, arrêt ; état renvoyé aux téléphones.
  Réglages : activer, visible (DIAL), associer avec un code TV, oublier tous les appareils.
- [x] Cast quand l'appli est fermée ou en arrière-plan (26 nov.) : service de premier plan (lancé à l'ouverture et
  au démarrage de la TV), une vidéo reçue ramène l'appli devant. Service vu en marche ; retour au premier plan pas
  essayé.
- [x] Cast en arrière-plan : autorisation « Afficher par-dessus d'autres applis » accordée sur la TV du salon le
  26 nov. (adb appops SYSTEM_ALERT_WINDOW allow). Une autre TV devra l'accorder (Paramètres › Applis › Accès spécial).
- [x] Cast : volume du téléphone appliqué à la TV, sous-titres choisis sur le téléphone appliqués (26 nov.). Pas essayé.
- [x] **DeArrow** : titres (serveur) et miniatures (image de la vidéo), activables séparément.
- [x] DeArrow (22 nov.) : accueil des comptes concernés préchauffé toutes les 45 min (cache de 1 h) ; titre DeArrow
  aussi dans la fiche du lecteur (vérifié) ; page de chaîne : déjà fait.
- [x] **Aperçu vidéo** : après 1,5 s sur une carte, la vidéo démarre sans le son à sa place (480p).
- [x] Aperçu : barre de progression fine (rouge) en bas de la carte, comme l'appli YouTube (22 nov.). Vérifié.

## Idées validées (19 nov. 2026) — toutes en attente

Toutes validées par l'utilisateur ; poser les questions au moment de les faire.

### Grosses fonctionnalités et API externes

- [x] **Return YouTube Dislike** (fait le 19 nov. : fiche « J'aime / Je n'aime pas », bulle du bouton, réglage ; affichage à l'écran pas encore vu) (API publique returnyoutubedislikeapi.com) : remet le nombre de « Je n'aime pas »
  sous la vidéo, que YouTube a masqué. Même logique que SponsorBlock (un appel par vidéo, cache serveur).
- [x] SponsorBlock : moment fort (22 nov.) : losange jaune sur la barre, « Haut : moment fort » quand la barre est
  sélectionnée, Haut y va. Validé par l'utilisateur le 22 nov.
- [x] Passages SponsorBlock dans la barre (22 nov., 2e version) : le liseré sombre « pas joli » remplacé par un
  passage arrondi détaché du reste de la barre par deux fines coupures, comme les chapitres de YouTube.
- [x] **SponsorBlock, le reste de l'API** (26 nov.) : catégorie « Remplissage, digression » (filler) ; vidéos
  entièrement sponsorisées / autopromotion / accès exclusif : étiquette sur les cartes (« Sponsorisée »,
  « Autopromotion », « Accès exclusif », demandée en arrière-plan, visible au chargement suivant) et dans le
  lecteur, ou masquées (Paramètres › SponsorBlock › Vidéos entièrement sponsorisées) ; chapitres de la communauté
  quand YouTube n'en donne pas. Vérifié côté serveur (passages « filler » reçus).
- [x] Vidéos entièrement sponsorisées, refait (27 nov., retour de l'utilisateur : visible seulement dans le lecteur,
  et peu visible) : pastille SponsorBlock (logo « passer » + « Sponsor » / « Autopromo » / « Exclusif ») sur la
  miniature, en haut à gauche, dans toutes les listes, de la couleur de la catégorie (Paramètres › SponsorBlock ;
  accès exclusif : vert foncé). La TV demande au serveur les cartes affichées par groupes (/v1/sbfull, 8 requêtes
  SponsorBlock en parallèle, ~1 s pour 60 vidéos). Lecteur : même pastille à gauche du titre, et 10 s en haut à
  gauche au début de la vidéo quand les commandes sont masquées. Vérifié sur la TV avec la chaîne GLITCH
  (autopromotion en jaune : recherche, page de chaîne, lecteur).
- [x] **Chapitres YouTube** (22 nov.) : coupures dans la barre, titre du chapitre en cours (ou visé en avance
  rapide) à côté du temps. Ne fonctionnait pas chez l'utilisateur : la lecture de la description ratait la plupart
  des vidéos (horodatage en fin de ligne, chapitre de moins de 10 s…), et la fiche déjà chargée ne redonnait pas
  les chapitres. Corrigé : le serveur donne les chapitres de YouTube lui-même (réponse « next » du client Web :
  chapitres de la description validés par YouTube, sinon chapitres automatiques), la description ne sert plus que
  de secours. Vérifié sur la TV (« Filtering », « Making the core », coupures dans la barre).
- [x] Chapitres : touches média suivant / précédent (22 nov.) : chapitre suivant / précédent (début du chapitre en
  cours s'il a commencé depuis plus de 3 s) ; sans chapitres, vidéo suivante / précédente de la file. Vérifié
  avec la touche « suivant » envoyée par adb (0:35 → 1:10 « Making the core ») ; à essayer avec la télécommande.
- [x] **Chat en direct** (26 nov.) : colonne à droite pendant un direct (commandes masquées), le plus récent en
  bas, Super Chats en doré ; Paramètres › Lecture : Chat des directs (affiché / masqué), Taille, Fond (sombre,
  translucide, transparent). Lecture seule. Vérifié sur la TV (LA CASA DE ALOFOKE). Émojis propres aux chaînes
  retirés (ils s'affichaient en « :texte: ») ; le chat descend sous l'horloge permanente (pas revu à l'écran).
- [x] **Pistes audio doublées** : fait le 23 nov. (⚙ du lecteur et Plus des Shorts → Piste audio).
- [x] **Volume des vidéos** (22 nov.) : Paramètres → « Volume des vidéos » : Comme YouTube (défaut : les vidéos plus
  fortes que la cible de YouTube sont baissées), Volume stable (les trop faibles sont aussi remontées, jusqu'à
  +4 dB), Sans normalisation. Le serveur transmet le « loudnessDb » de la piste son, la TV applique le gain aux
  échantillons. Les pistes « DRC » ne sont pas servies aux clients utilisés (vérifié sur plusieurs vidéos) ; le
  serveur les préfère quand même si elles existent et que « Volume stable » est choisi. Vérifié dans le journal
  (« volume : -0.3 dB ») ; l'effet à l'oreille reste à juger.
- [x] **Paroles synchronisées** (26 nov.) : LRCLIB, piste de sous-titres « Paroles synchronisées » pour les clips
  musicaux (titre « Artiste - Titre » nettoyé ; gardées seulement si la durée du morceau colle à 6 s près, sinon
  elles seraient décalées). Vérifié côté serveur (Rick Astley : paroles calées) ; pas vu sur la TV.
- [x] Fait le 8 déc. (Ultimate Translate Tube : Firefox Translations « tiny » / bergamot, deploy/egg-ut-translate.json ; piste « Français (traduit) » quand mt_url est réglé ; LibreTranslate abandonné, trop lourd ; aussi depuis l'allemand, l'espagnol, l'italien, le néerlandais, le catalan et le portugais, en passant par l'anglais, MT_LANGS) : **Traduction des sous-titres en local** : un LibreTranslate sur le home lab (Proxmox) au lieu de Google.
  Plus tard (décision de l'utilisateur, 26 nov. : il faut installer un service).
- [ ] **Sous-titres générés** quand une vidéo n'en a aucun : whisper.cpp sur le home lab (lent sur le CPU, à mesurer).
- [x] **Home Assistant** (26 nov.) : TV → HA : chaque lecture / pause / arrêt est envoyé au webhook de HA
  (data/server.txt : ha_url, ha_webhook) avec la TV, la vidéo et son titre (lumières tamisées par une
  automatisation). HA → TV : /v1/ha?key=<ha_key>&do=pause|play|stop|next|prev|open&tv=<nom de code, nom, all>
  [&id=vidéo] (ha_key créée au démarrage, affichée dans l'administration) : sonnette → pause. Vérifié : clé
  refusée si fausse, « pause » reçue par la TV du salon. Webhook pas essayé (HA pas encore configuré).
- [x] Home Assistant : webhook remplacé par l'intégration (8 déc.).
- [x] **Page web de télécommande** (22 nov.) : http://192.168.1.124:47820/tele (ou ultimate-smart-tube.local/tele) :
  liste des TV à l'écoute (appli ouverte, cast activé), recherche avec miniatures, clic = lecture sur la TV,
  boutons lecture / pause / précédente / suivante / arrêter (par le canal du cast). La page ne voit jamais
  l'identifiant des TV (clé dérivée). Vérifié : recherche, commande « arrêter » reçue par la TV ; lancement d'une
  vidéo pas essayé (ajouterait à l'historique).
- [x] **« Continuer à regarder » sur l'accueil d'Android TV** (Watch Next, 26 nov.) : la vidéo quittée en cours de
  route y entre (10 au plus, miniature, position) ; OK dessus ouvre la vidéo dans l'appli (après « Qui regarde ? »).
  Écriture vérifiée (permission WRITE_EPG_DATA ajoutée, plus d'erreur) et ouverture d'une vidéo demandée par
  Android vérifiée ; le lanceur actuel de la TV n'affiche pas cette rangée (Google TV ou un lanceur qui la gère).
- [x] **Notifications des nouvelles vidéos** (26 nov.) : réglage du serveur « Nouvelles vidéos des abonnements » :
  chaînes avec la cloche (les notifications YouTube du compte, lues par la session web), toutes les chaînes (fil
  des abonnements) ou aucune. La TV demande toutes les 10 min (aussi appli fermée, service du cast) : notification
  Android (OK : ouvre la vidéo) et bulle dans l'appli. Rien d'annoncé au premier passage. Route vérifiée (une
  notification YouTube lue) ; notification à l'écran pas encore vue.
- [x] **Vidéos « À regarder plus tard » préchargées sur le serveur** (26 nov.) : réglage du serveur (désactivé,
  début des vidéos (2 min), vidéos entières), qualité (comme les TV, ou 720p à 1440p au plus), place (2 à 50 Go,
  les plus anciennes effacées). Le serveur sert lui-même la vidéo à la TV (réseau local, relais depuis YouTube
  au-delà de la partie préchargée). Vérifié : 120 fichiers préchargés, lecture et aperçu d'une vidéo préchargée
  sur la TV (« préchargée » dans le journal, 0 image perdue). Laissé activé en « Début des vidéos » après le test.
- [x] **Filtres de contenu** (22 nov.) : Paramètres → Filtres : masquer les Shorts, les vidéos déjà vues (≥ 90 %),
  les directs, durée minimale (1, 3, 10 min) ; accueil, abonnements, pages, recherche (pas les playlists) ;
  appliqués tout de suite. Vérifié : « Masquer les directs » retire le direct de l'accueil (remis sur Non).
- [x] Filtres : liste noire (26 nov.) : Paramètres › Contenus › Liste noire (mots-clés au clavier TV, OK pour
  retirer) ; « Bloquer la chaîne » dans le menu d'une carte (appui long sur OK). Accueil, abonnements, recherche,
  suggestions. Vérifié sur la TV (mot-clé ajouté / retiré, chaîne Dr_Horse bloquée puis débloquée).
- [x] **Synchronisation des réglages** (26 nov.) : réglages d'un compte identiques sur toutes ses TV (sauf DNS,
  qualité, formats, HDR, cast, clavier) ; Paramètres › Compte et historique : Synchroniser (activée par défaut),
  Sauvegarder les réglages (5 sauvegardes sur le serveur), Restaurer la sauvegarde. Vérifié : réglages envoyés au
  serveur à chaque changement. Pas essayé avec une 2e TV ; sauvegarde / restauration pas essayées.

### Lecteur

- [x] Minuteur de mise en veille (fait le 19 nov. : ⚙ du lecteur → Minuteur ; fin de la vidéo, 15 min à 2 h ;
  pas encore vu à l'écran).
- [x] Lecture en boucle (22 nov.) : ⚙ du lecteur → « Lecture en boucle » (pour la vidéo en cours). Validé.
- [ ] Image par image en pause (gauche/droite). Faite puis désactivée (code gardé, en commentaire dans key_play) : ne convenait pas, à reprendre un jour (pas prioritaire).
- [x] Mode audio seul (musique, podcasts : écran éteint ou pochette).
- [x] Format d'image (22 nov.) : ⚙ du lecteur → « Image : format d'origine / remplir l'écran » (gardé pour toutes
  les vidéos). Remplir : la vidéo couvre l'écran, les bords qui dépassent sont coupés. Vérifié par la position du
  plan vidéo (Short 720×1164 : décalé de -1012 px en remplissage, centré à x = 626 sinon).
- [x] « Statistiques pour les geeks » (22 nov.) : ⚙ du lecteur → dernière entrée. Cadre en haut à gauche, mis à jour
  chaque seconde : vidéo, mode du lecteur, codec, définition, images/s, HDR, itag vidéo et son, images perdues,
  tampon, débit du dernier bloc, vitesse, position, serveur googlevideo. Vérifié sur la TV.
- [x] Vitesse retenue par chaîne (22 nov.) : la vitesse choisie est gardée pour la chaîne (speeds.txt), les autres
  chaînes restent en vitesse normale. Ne fonctionnait pas : la chaîne était reconnue par le nom écrit sur la carte,
  vide pour une vidéo lancée par cast, écran de fin, lien… Corrigé : chaîne reconnue par son identifiant (fiche de
  la vidéo), vitesse appliquée dès l'arrivée de la fiche, avec un message « Vitesse 1,5× (retenue pour cette
  chaîne) ». Vérifié sur la TV (1,5× choisi, vidéo relancée : 3 s de vidéo toutes les 2 s, ✓ sur 1,5×).
- [x] Titre absent dans le lecteur quand on relance une vidéo dont la fiche était déjà chargée (cast) : corrigé.
- [x] Écran de fin comme YouTube (22 nov.) : éléments du créateur (vidéo, playlist, chaîne ; serveur /v1/endscreen,
  lecteur ANDROID) à leur place sur les dernières secondes, sélectionnables une fois la vidéo finie (flèches, OK :
  vidéo lue, playlist ouverte, chaîne ouverte) ; carte « À suivre dans N » (miniature, durée, titre, chaîne, ✕),
  OK la lance, ✕ ou Retour annule, se déplacer arrête le compte à rebours. Vérifié sur la TV (capture) ; navigation
  entre les éléments pas encore essayée. La carte peut chevaucher un élément du créateur (selon sa mise en page).
- [x] Écran de fin, retouches (22 nov.) : « Liens dans la vidéo » avec l'icône croix directionnelle de YouTube
  (assets/dpad.png) sur dégradé noir ; Haut : navigation, « Reprendre la vidéo » ; chaîne : panneau + S'ABONNER
  (vers la droite près du bord) ; carte « À suivre » qui apparaît N s avant la fin (Paramètres → « Compte à
  rebours de la vidéo suivante », 3 à 20 s, 8 par défaut) avec le reste de l'écran assombri, et à 0 la vidéo
  suivante démarre sans attendre la fin ; ✕ ou Retour l'annule pour cette vidéo. Vérifié sur la TV (captures).
- [x] Écran de fin, navigation (22 nov.) : Haut met la vidéo en pause et masque les commandes (« Reprendre la
  vidéo » ˅ en bas au centre) ; Bas ou Retour relance la lecture et rend la main aux commandes du lecteur (Retour
  ne quitte plus la vidéo) ; pendant la carte « À suivre », seuls la carte (OK = tout de suite) et le ✕ sont
  sélectionnables, Retour = ✕, puis « Liens dans la vidéo » revient. Vérifié sur la TV (captures).
- [x] Fin de vidéo (22 nov.) : la dernière image reste affichée (décodeur gardé ouvert, position figée à la fin)
  au lieu d'un écran noir ; Haut avec les commandes du lecteur affichées navigue dans le lecteur (barre de
  lecture), sans elles ouvre « Liens dans la vidéo » ; éléments masqués sous les commandes ; se déplacer sur la
  carte « À suivre » n'arrête plus le décompte (seuls ✕ et Retour) ; réglage « Fin de la vidéo sans vidéo
  suivante » : revenir à l'écran précédent (défaut) ou rester sur la dernière image. Vérifié sur la TV, sauf le
  décompte qui continue après un déplacement (non testé pour ne pas ajouter de vidéo à l'historique).
- [x] Sous-titres automatiques (22 nov.) : Paramètres → « Sous-titres automatiques » : Dernier choix (comme avant),
  Langue étrangère (sous-titres dans votre langue seulement si la langue parlée, donnée par la piste automatique
  de YouTube, est différente ; langue = la dernière choisie, français sinon), Jamais. Pas testé sur la TV.
- [ ] Sous-titres traduits automatiquement quand il n'y en a pas dans votre langue. Essayé le 22 nov. avec la
  traduction de YouTube (« &tlang=fr ») : refusée depuis le serveur (page anti-robot « Sorry… », il faut un jeton
  que seul le lecteur officiel obtient). Piste : LibreTranslate sur le home lab (voir plus haut).

### Personnalisation simple

- [x] Couleur d'accent de l'interface (bordure de sélection, badges), pas seulement la barre.
- [x] Style des sous-titres : taille, couleur, fond, position.
- [x] Taille des cartes / densité (2, 3 ou 4 par rangée), taille du texte.
- [x] Horloge à l'écran (22 nov.) : Paramètres → Horloge. Plus grande (44 px au lieu de 32), et deux nouveaux
  choix : « Pages et lecteur en permanence » et « Lecteur en permanence seulement » (ombrée sur la vidéo quand les
  commandes sont masquées). Choix dans une liste plutôt que des cases à cocher (pas encore de cases dans les
  Paramètres) ; à transformer en cases si l'utilisateur le préfère.
- [x] Cartes (22 nov.) : Paramètres → Personnalisation : durée affichée / masquée, badges affichés / masqués, vues et
  date (les deux, vues seulement, date seulement, masquées). Par défaut comme avant. Pas testé sur la TV.
- [x] Qualité des miniatures (plus nettes ou plus légères).
- [x] Délai de l'aperçu vidéo (22 nov.) : Paramètres → « Délai de l'aperçu vidéo » : 1 s, 1,5 s (défaut), 3 s.
- [x] Économiseur d'écran : miniatures qui défilent (recommandations de l'accueil depuis le 7 déc.).

## Plus tard (demandé par l'utilisateur le 27 nov., pas maintenant)


## À faire valider par l'utilisateur (fait, pas encore vérifié par lui) — liste à jour du 24 nov.

L'utilisateur teste et valide ; une fois validé, le point passe dans « Validé par l'utilisateur » ci-dessous.

Tests prévus (3 déc., accès automatisé et panneau ; **Xiaomi seulement, rien sur la TCL**) :
- [x] Panneau en **mode test** (`panel_open = 1` ajouté à data/server.txt le 3 déc. à la demande de l'utilisateur, la
  saisie au clavier ne marchant pas dans le navigateur intégré) : joint par un tunnel SSH
  (`ssh -L 47821:172.18.0.3:47821 …`, http://localhost:47821).
- [x] `panel_open = 1` retiré (6 déc.) ; la saisie du mot de passe était bloquée par la page elle-même
  (`onkeydown` renvoyait false hors Entrée), corrigé et vérifié.
- [x] Changer le mot de passe du panneau (par l'utilisateur).
- [x] Pelican : allocation 47821 ajoutée (6 déc.), http://192.168.1.124:47821 ; nom ultimate-admin-tube.local (mDNS + nginx). Sur le PC, Tailscale (MagicDNS) empêche la résolution des noms .local.
- [x] Paramètres › Serveur : un seul champ ; adresse locale → Tester → Valider, sans demande d'accès.
- [x] Adresse publique `https://…` → Tester → « Demander l'accès » → prénom → demande visible dans le panneau ;
  Accepter → la TV se connecte seule ; Refuser / Bloquer la TV / Bloquer l'adresse → message sur la TV ; Débloquer.
  (Les demandes ne peuvent être acceptées qu'après le changement du mot de passe du panneau.)
  Retour du 7 déc. : fonctionne. Corrigé à revalider : accès retiré → retour automatique à l'écran d'accueil ; adresse réaffichée telle que saisie (avec ou sans https://, les deux marchent) ; une TV révoquée ne bloque plus l'adresse IP de la maison (c'est ce qui empêchait de se reconnecter depuis les Paramètres : 429 transformé en 502).
- [x] Panneau, onglet TV (3 déc., Xiaomi 1.0.0.1-dev.1203.2059) : état reçu (16 Ko, JSON valide), « En ligne » ;
  ⚙ : réglage changé → appliqué sur la TV et renvoyé ; réglage changé sur la TV → visible dans le panneau ;
  sections (Abonnements affiché puis masqué) ; liste noire (ajout, retrait) ; Sauvegarder (fichier .bak créé) /
  Restaurer ; code de verrouillage défini puis retiré ; Ajouter un compte (même code sur la TV et le panneau,
  bandeau retiré après Retour sur la TV). Tout remis comme avant.
- [x] Non testés (destructifs sur le seul compte de la Xiaomi) : Supprimer un compte, Se déconnecter, Effacer les
  positions, Oublier la session web, Oublier les appareils ; réglage d'un **autre** profil que celui en cours
  (un seul profil sur la Xiaomi). À faire avec un compte de test.
- [x] Révoquer une TV à clé → elle doit refaire une demande (aucune TV à clé pour l'instant).

Release v1.0.0.0 : à annoncer dans les notes (problèmes connus) :
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Cast : compatibilité limitée (boucle, qualité, volume stable) ; mis de côté le 28 nov.
- [x] Validé par l'utilisateur le 7 déc. : jeton PO en place sur le serveur. Erreurs 403 et historique non enregistré sur certains comptes : anti-robot de Google, jeton PO non développé.

Release v1.0.0.0 (29 nov. 2026) : faite à la demande de l'utilisateur, dépôt passé en public par lui.
- APK universel (armeabi-v7a, arm64-v8a, x86, x86_64 ; ARMv7 + NEON sans réglage cortex-a55), 12,9 Mo.
- Lien permanent vers le dernier APK (Downloader) :
  https://github.com/NzoSifou/Ultimate-Smart-Tube/releases/latest/download/UltimateSmartTube.apk
  (build.sh release envoie toujours le fichier sous ce nom).
- Notes : nouveautés + problèmes connus (cast, 403 / historique sans jeton PO).

Logos (dernière étape avant la v1, 29 nov., version publiée ci-dessous) :
- [x] Logo combiné (assets/logo_full.png, détouré du fond sombre, 195×64) en haut à droite de l'accueil, des
  Abonnements et des rubriques (bord droit 1816, comme le logo YouTube de l'appli TV ; horloge affichée : à sa
  gauche ; Musique garde son logo Music ; pas sur la Bibliothèque, l'Historique ni les onglets de chaîne, où
  d'autres boutons occupent le haut), sur « Qui regarde ? », le code de verrouillage et les écrans d'appairage.
- [x] Logo simple (assets/logo.png) au centre des QR codes (zone déjà libre ; QR en correction « High ») et au
  premier lancement.
- [x] Icône (res/mipmap-xxxhdpi/ic.png) et bannière Android TV (res/drawable-xhdpi/banner.png, 320×180).
  Le lanceur Projectivy garde l'ancienne bannière en cache : à rafraîchir dans ses réglages.
- Vérifié sur la TV : « Qui regarde ? », accueil avec horloge, écran « Lier votre compte » (QR).

Accès public par clé (3 déc., version 1.0.0.1-dev.1203.0037) :
- [x] VALIDÉ le 12 déc. : Serveur : requêtes venues du proxy (X-Forwarded-For) refusées sans session ; connexion par clé Ed25519
  (data/authorized_keys, défi signé à usage unique, jeton 30 jours, coupé dès que la clé est retirée), 20 échecs
  / 10 min -> 15 min de blocage, délai de lecture 30 s, vidéos préchargées en https avec le jeton. Testé de bout en
  bout avec une clé temporaire (connexion, accès, révocation), puis retirée.
- [x] VALIDÉ le 12 déc. : Appli : serveur en https://, champs clé privée (OpenSSH Ed25519 collée) et phrase de passe (affiché seulement
  si la clé est chiffrée, aes256-ctr / gcm testés), Tester = connexion réelle avec la clé. Non testé sur la TV.
- [x] VALIDÉ le 12 déc. : Modèle nginx : deploy/ultimate-smart-tube.public.conf (X-Forwarded-For / -Proto obligatoires, port 443).
- Plus tard : gestion des clés depuis la TV (Administration du serveur), ports HTTPS autres que 443.

Optimisation (avant-dernière étape de la v1, 29 nov., version 1.0.0.0-dev.1129.0021) :
- [x] Bug : la vidéo mettait très longtemps à repartir après une avance rapide (il fallait pause puis lecture).
  Cause : l'avance rapide met la vidéo en pause ; le fil du son restait bloqué à écrire dans la sortie en pause
  et ne voyait pas le saut. Corrigé (l'écriture s'interrompt au saut). Mesuré : image ~0,2 s, son ~0,1 s après.
- [x] Après chaque saut : l'ancienne correspondance du son remettait l'horloge à l'ancienne position (images
  jetées 1 à 4 s) ; vider la sortie son laissait la position du pilote de la TV en retard (+0,35 s à chaque
  saut) : sortie son neuve à chaque saut (son entendu ~0,12 s après). Horloge provisoire à la reprise (l'image
  ne reste plus figée en attendant le 1er horodatage), rattrapage du décodeur (horloge gelée le temps qu'il
  rattrape), avance vidéo ≈ 1,6 s du débit avant le son, attente de données plus courte (≈ 3 s de débit).
- [x] Avance rapide aux flèches : position calée sur l'image clé la plus proche (2,5 s au plus ; chapitres et
  moment fort restent précis) : plus de décodage de toutes les images depuis la clé précédente (jusqu'à 1,2 s
  en 4K AV1). Son : trames avant la cible sautées sans décodage (le fragment en faisait décoder ~20 s).
  Calage gardé (décision de l'utilisateur, 29 nov.).
- [x] Dessin : table des glyphes en hachage rapide, découpe des titres sans re-mesure, atlas 2048, caractères
  courants préparés pendant les temps morts ; miniatures décodées en RVBA (plus de conversion du pilote au
  1er affichage) et envoyées au GPU 3 par trame (plus de trame lente en rafale). Préparation d'une trame :
  3-4 ms → ~1 ms en moyenne. Mesure gardée dans le journal (« perf : … » toutes les 2 s d'animation).
- [x] Rubriques du menu (Bibliothèque, Historique, Jeux vidéo…) : page en cache affichée tout de suite même
  périmée, rechargée derrière (même carte sélectionnée à l'arrivée) ; toutes préchargées 3 s après la 1re
  grille. 6 téléchargements de miniatures en parallèle (au lieu de 3).
- [x] Serveur : miniatures de chaque page envoyée à une TV préparées d'avance (6 ouvriers) : 2 ms au lieu de
  ~120 ms quand la TV les demande.
- [x] Shorts : début des flux du Short suivant préchargé pendant qu'on regarde le courant (~0,45 s au lieu de
  ~0,6 s). Piste plus tard : garder le décodeur d'un Short à l'autre (même format), ~0,15 s de mieux.
- Vérifié sur la TV (compte Nzo Serveur) : sauts avant / arrière en 4K AV1, pause / lecture, Shorts, mesures.

Demandes du 28 nov., 22 h 45 (version 1.0.0.0-dev.1128.2254) :
- [x] Lier la session web, session déjà liée : avatar du compte + pseudo dans le bouton (plus de texte dessous) ;
  survolé : « NzoSifou · Re-lier ? », OK ouvre le QR code comme avant ; « Liée : … » gardé dans la liste.
  Vérifié sur la TV.
- [x] Sections du menu : liste par pages comme les autres réglages (marge en bas), chevron haut / bas et « +N »
  à droite. Vérifié sur la TV.

Retours du 28 nov., 22 h 35 (version 1.0.0.0-dev.1128.2236) — onglets de chaîne :
- [x] Validé le 28 nov. : miniatures de la grille gardées, tri sans rechargement de la page, une seule sélection,
  OK sur le tri déjà affiché, squelette des boutons de Playlists (2).
- [x] Glissement des vidéos au changement de tri : retiré (rendait mal). Validé le 28 nov.
- [x] Validé le 28 nov. : squelette des boutons de l'onglet Vidéos (3) : absent car le libellé de l'onglet arrive encodé
  (« Vid%C3%A9os ») ; il est maintenant décodé (tab_label). Shorts (3), En direct et Podcasts (aucun) : trop
  rapides pour être vus, même règle.

Retours du 28 nov., 22 h (version 1.0.0.0-dev.1128.2202) :
- [x] Validé le 28 nov. : sous-titres (taille, position, fond, couleur), mode audio seul automatique (3 choix),
  4 cartes par rangée, Sections du menu, miniatures Auto, valeurs par défaut cochées, économiseur net.
- [x] Ancienne liste de validation (24 au 27 nov., 41 points) validée le 28 nov., sauf les 4 ci-dessous.
- [ ] En attente de test par l'utilisateur (pas deux TV / pas de vidéo concernée) : deux liaisons de session web en
  même temps ; chapitres SponsorBlock de la communauté (aucune vidéo trouvée) ; synchronisation des réglages
  entre deux TV ; deux liaisons Ultimate Firefox Tube en même temps.
- [x] Image par image : désactivée (code gardé, en commentaire dans key_play ; touches CH± / Page± retirées de
  lib.rs). À reprendre dans une future version.
- [x] Adresse du serveur : le curseur suit les flèches du clavier Android (Java onSelectionChanged → ks → ImeSel).
- [x] Onglets d'une chaîne (Vidéos, Shorts, En direct, Podcasts, Playlists), mesurés sur l'appli TV : titre 44 px
  à x 117, cartes dès x 117 / y 192 (534 px par rangée ; Shorts 5 par rangée, 351 px, 645 px par rangée) ;
  boutons de tri 72 px centrés sur le titre, bord droit sur la dernière carte (1773 ; 1827 en Shorts), 23 px
  d'écart, texte 24 px, tri actif gris clair, bouton sélectionné blanc + halo ; tri appliqué dès le survol ;
  grille fixe (sélection qui bouge) ; grilles refaites après les filtres (plus de trous) ; icônes En direct et
  Podcasts des tuiles d'onglets. Vérifié sur la TV (Vidéos, Populaires au survol, Shorts par 5).
- [x] Vérifié : plus d'autre grille à l'ancien fonctionnement (sous-pages de la Bibliothèque, À regarder plus
  tard, Playlists, onglets de chaîne = grille fixe ; les rangées horizontales de l'accueil, des rubriques, des
  chaînes, de la recherche et des abonnements défilent comme dans l'appli TV).
- Incident de test (28 nov., ~21 h 30) : un lien vers une chaîne dans l'appli officielle a lancé une vidéo de
  MrBeast quelques secondes (« Conduis autour du monde en Lamborghini ») : peut-être dans l'historique du compte.

Retours du 28 nov., 21 h 20 (version 1.0.0.0-dev.1128.2122) :
- [x] Validé le 28 nov. : Shorts de la recherche, mode audio seul, couleur d'accent, taille du texte des cartes,
  qualité des miniatures, économiseur (déclenchement).
- [x] Image par image : avançait de plusieurs images et repartait seul (bascule play_pause après une recherche
  qui relançait déjà). Maintenant : recherche précise sur l'image voisine (depuis la dernière image montrée),
  lecture puis pause explicites (pause_now). Journal : 31,883 → 31,900 → 31,883 s, reste en pause. ~1 s par pas
  (décodage depuis l'image clé).
- [x] Mode audio seul automatique : 3 choix (toutes les musiques, tous les podcasts, les deux) + Désactivé.
- [x] 4 cartes par rangée : la 4e carte manquait en avançant (cartes dessinées jusqu'à +7).
- [x] Paramètres → Sections du menu : la liste défile (16 sections dépassaient de l'écran).
- [x] Qualité des miniatures : « Auto » par défaut (débit moyen des miniatures : > 1,5 Mo/s nette, < 300 Ko/s
  légère, entre 600 Ko/s et 1,2 Mo/s normale).
- [x] Valeurs par défaut : les nouveaux réglages (et « launcher ») n'avaient pas d'entrée dans PREF_DEF, donc rien
  n'était coché ; ajoutées. Tous les autres réglages en avaient déjà une.
- [x] Économiseur pixelisé : le serveur réduisait toute image i.ytimg.com/vi/ en 336×188 (prévu pour les
  chapitres) ; seulement quand la taille demandée est petite (≤ 336).

Retours du 28 nov., 20 h 30 (version 1.0.0.0-dev.1128.2030) :
- [x] Validé le 28 nov. : toute la liste « à tester » du 28 nov. (Shorts arrondis + roue, menu, squelettes,
  Passages, « Uniquement sur YouTube Music », aperçus partout, logo Music, Shorts séparés (sauf recherche), À
  regarder plus tard, icônes, comparaisons, Abonnements, Recherche vocale), carrés de l'accueil, titre de la
  recherche, aperçu des directs, moment fort, palette, grille fixe.
- [x] Recherche : Shorts donnés comme des vidéos (sans durée ou ≤ 3 min, miniature verticale oar2/oardefault)
  marqués REEL côté serveur (mark_reels dans search), donc rangés avec les Shorts. Vérifié par curl
  (« minecraft mods »).
- [x] Image par image en pause : CH+ / Page+ suivante, CH- / Page- précédente (touches ajoutées à celles captées).
  Mode tunnel : relance son coupé le temps d'une image puis pause ; en arrière, saut de 2 images puis pareil.
  Approximatif (± 1 image). Non vu à l'écran.
- [x] Mode audio seul : bouton ♪ (après ⚙) pour une musique (catégorie 10, ♪, carré, rubrique Musique) ou un
  podcast (rubrique / page Podcasts) ; écran vignette + titre + chaîne (titre masqué quand les commandes sont
  affichées) ; « Revenir à la vidéo ». Réglage « Mode audio seul automatique » : Depuis YouTube Music / Podcasts /
  les deux, Toutes les musiques / Tous les podcasts / les deux. Vérifié sur la TV (bouton et écran).
- [x] Personnalisation : couleur d'accent (cadre de sélection), cartes par rangée (accueil, abonnements :
  Comme YouTube / 2 / 3 / 4), taille du texte des cartes, qualité des miniatures (480 / 640 / 960), sous-titres
  (taille, couleur, fond, position). Économiseur d'écran (2 / 5 / 10 min hors lecture) : vidéos des abonnements en
  grand, fondu, lent zoom, horloge ; garde l'écran allumé. Non vus sur la TV.

Décisions du 28 nov. (soir) : abandonnés (retirés de « À réfléchir ») : Assistant Google, bouton Remix (jamais),
cast « oublier un seul appareil », cases à cocher de l'horloge (on garde la liste), historique « vue en entier »,
Paramètres comme l'appli officielle (les nôtres restent), bouton « À propos de ces résultats », icônes restantes,
clignotement d'icône du menu. Signalement : on garde les motifs de l'API officielle. Moment fort : flèche du haut
gardée.

Retours du 28 nov., 20 h (version 1.0.0.0-dev.1128.1954) :
- [x] Accueil : rangées de cartes carrées / jaquettes de jeux dessinées à leur forme (draw_row_items gère SQUARE et
  GAME partout : accueil, chaînes, recherche).
- [x] Recherche : rangée du dessous « Depuis les recherches recommandées ».
- [x] Aperçu des directs : vérifié sur la TV (direct lu à 30 img/s dans la carte).
- [x] Moment fort : réglage « [croix directionnelle] pour y accéder » ; barre de lecture « [croix] Moment fort »
  dans la couleur choisie ; losange aussi dans cette couleur (avant : jaune figé). Non revu sur la TV.
- [x] Palette SponsorBlock 7 × 2 : toutes les couleurs d'origine (violet de « Remplissage, digression » ajouté) +
  rose, marron, blanc, gris, rouge.
- [x] À regarder plus tard et Playlists (rubriques du menu) : grille fixe, la sélection se déplace (grid_nav).

Retours du 28 nov., 19 h 20 (version 1.0.0.0-dev.1128.1920) :
- [x] Validé le 28 nov. : Shorts en chargement (menu transparent), icône pleine du menu.
- [x] Shorts en chargement : cadre aux coins arrondis (16 px, comme le Short) ; roue de YouTube (paper-spinner :
  arc blanc, un tour en 1 568 ms, s'allonge jusqu'à 270° puis raccourcit en 1 333 ms) à la place des 12 points.
- [x] Menu déplié : Mise à jour et Paramètres (collés) 40 px sous la dernière rubrique. Vérifié sur la TV.
- [x] Squelettes : la pulsation du gris était figée (date en ms convertie en f32) ; corrigé (skel_c, Shorts).

Retours du 28 nov., 19 h (version 1.0.0.0-dev.1128.1908) :
- [x] Validé le 28 nov. : fondu de l'aperçu.
- [x] Shorts en chargement : menu de gauche transparent tout de suite (plus de fond gris tant que rien ne joue).
  Vérifié sur la TV (roue + squelette + menu transparent).
- [x] Icône pleine bloquée sur Shorts : la rubrique survolée était celle d'avant (déjà dessous), preview_section ne
  rouvrait rien et from_reel restait vrai ; remis à faux dès le survol d'une autre rubrique. Vérifié (Accueil).
  Le clignotement vu une fois (n'importe quelle rubrique voisine) : non reproduit, à surveiller.

Retours du 28 nov., fin de soirée (version 1.0.0.0-dev.1128.1846) :
- [x] Validé le 28 nov. : mix (1re musique = image), vidéo deux fois à l'écran, glissement du menu, icône Shorts,
  « Plus », logo Shorts réservé à « Shorts ». (« Chris has passed away » : miniature noire normale.)
- [x] Fondu de l'aperçu : mieux mais encore un peu de noir → attente portée à 450 ms d'avance de lecture (2 s au
  plus) et fondu à 600 ms. À valider.
- [x] Shorts : lecteur affiché dès l'ouverture (liste en chargement comprise), roue de 12 points dans le cadre,
  colonne de droite en squelette. Squelette vu sur la TV ; roue trop brève pour les captures.
- [x] Icône Accueil qui clignotait en quittant les Shorts par le menu (délai de survol) : icône Shorts gardée
  pleine (from_reel) jusqu'à l'ouverture de la rubrique survolée.

Retours du 28 nov., soir tard (version 1.0.0.0-dev.1128.1811) :
- [x] Aperçu : fondu de la miniature seulement quand la lecture a avancé de 250 ms depuis la 1re image (images
  vraiment affichées ; 1,5 s au plus), fondu enchaîné de 300 ms, sans passage par le noir. À valider à l'œil.
- [x] Mix (« Supermix »…) ouvert : la musique de l'image absente de la page renvoyée → le serveur demande `next`
  (vidéo de l'image + playlist), rangée de cartes du client TV à partir d'elle (vérifié par curl : 1re = image).
  Appli : « &s=<vidéo> » envoyé à l'ouverture (MIX_SEED). Non revu sur la TV (rangée « Mixés pour vous » absente).
- [x] Vidéo deux fois à l'écran : l'aperçu ne découpe que la carte à sa place (rect), l'autre garde sa miniature.
- [x] Menu de gauche : le fond blanc glisse jusqu'au compte ; la liste défile en glissant (animation arscr).
- [x] Shorts ouverts : icône Shorts pleine, plus celle de la rubrique d'avant.
- [x] Bibliothèque : « Plus » en fin de rangée (disque 297 px, trois points, « Plus ») ; vérifié sur la TV.
- [x] Logo Shorts devant un titre : seulement la rangée nommée « Shorts ».
- [x] Shorts séparés aussi sur les pages de chaîne (et page de jeu) et dans les résultats de recherche (rangée sans
  titre : Shorts puis vidéos). Non revus sur la TV.
- [x] Vu en passant (normal : miniature entièrement noire, vérifié par l'utilisateur) : une carte « Chris has passed away » (Historique) reste noire dans la Bibliothèque : à revoir.

Retours du 28 nov., nuit (version 1.0.0.0-dev.1128.1725) :
- [x] Validé le 28 nov. : écrans vides illustrés ; halo blanc sur les boutons.
- [x] Mix ouvert (« Mix Récent »…) : la musique de l'image en tête. La page d'un mix donne une rangée par vidéo :
  la vidéo de l'image passe en tête de la première (vérifié : graine décodée = 1re vidéo affichée).
- [x] Shorts séparés des vidéos (split_push) : rangée de Shorts (verticaux, logo devant le titre) puis rangée de
  vidéos rapprochée (titre « \u{6}… » non affiché), sur les pages du menu sauf Historique (par jour) et À regarder
  plus tard : Bibliothèque (Historique, À regarder plus tard, Playlists, J'aime), Actualités, Sport, Jeux vidéo,
  Podcasts (1 Short vu), En direct (aucun Short vu : prévu quand même). Suite d'une rangée (défilement sans fin)
  répartie aussi. Pas fait : pages de chaîne, résultats de recherche.
- [x] À regarder plus tard (choix A de l'utilisateur, 1.0.0.0-dev.1128.1731) : ordre d'ajout gardé, Shorts en
  cartes 16:9 (image verticale au centre, logo Shorts), ouverts dans le lecteur de Shorts. YouTube les y donne
  comme des vidéos : le serveur marque REEL toute vidéo de 3 min au plus qui a une miniature verticale (oar2 /
  oardefault, vérifiées en parallèle, résultat gardé ; 1re ouverture ~2,5 s).
- [x] Aperçu : la miniature reste 120 ms après la 1re image puis s'efface en fondu (280 ms) ; plus d'écran noir.
  Non vérifiable en capture (le plan vidéo n'y apparaît pas) : à valider à l'œil.
- [x] Icônes : pack de YouTube (fonts.gstatic.com/s/i/youtube_{outline,fill}_experimental/<nom>/vN/24px.svg),
  80 icônes remplacées dans icons-o/f.ttf (tools/yt_icons.py, mêmes codes ic::). Restent Material (pas d'équivalent
  trouvé) : déconnexion, connexion, avance/recul 10 s, espace, réglages (tune), serveur, liste, sortie, format,
  voix, ajout de commentaire, bouton radio, signalement (feedback).

Retours du 28 nov., fin de soirée (version 1.0.0.0-dev.1128.1657) :
- [x] Mix de YouTube Music (« Mix Récent »…) : la vidéo de leur image (lue dans l'adresse mixart, champ 3 du
  paramètre r) lance l'aperçu et passe en tête de la playlist ouverte (YouTube la donnait parfois en 2e).
- [x] Écrans vides : disque avec icône, titre et phrase centrés (Historique, filtre de l'historique, À regarder plus
  tard, Playlists, Podcasts, Musique, Vos vidéos, rubriques, Abonnements, playlist vide). Plus de « Rien à afficher ».
- [x] Sous-écran vide (pages de la Bibliothèque) : flèche retour déjà sélectionnée, OK revient (vérifié sur
  Bibliothèque → Podcasts). Rubriques du menu vides : pas de flèche retour (gauche ouvre le menu), inchangé.
- [x] Halo blanc automatique sur tout bouton rond ou en pilule sélectionné (blanc, 44 à 130 px de haut) : flèches
  retour, micro, barre de recherche, S'abonner, boutons de l'historique, « Regarder en tant qu'invité »… À vérifier
  qu'aucun élément non bouton (interrupteur des réglages…) n'en prend un par erreur.

Retours du 28 nov., soir (version 1.0.0.0-dev.1128.1637) :
- [x] Paramètres, catégorie SponsorBlock : le réglage « SponsorBlock » renommé « Passages » (avec « Vidéo entière »).
- [x] Aperçu vidéo / Son de l'aperçu vidéo : 3 choix (Activé / Uniquement sur YouTube Music / Désactivé ; Avec le
  son / Uniquement sur YouTube Music / Sans le son). « YouTube Music » = rubrique Musique. Bug corrigé : le son
  des cartes carrées passait outre le réglage « Sans le son ».
- [x] Aperçu sur toutes les cartes : carrées (centre de la vidéo, recadrée comme l'appli TV ; fondu noir en bas et
  3 barres par-dessus), playlists et mix (première vidéo : couverture, sinon 1re vidéo de la page ; « Mix Récent »,
  « Meilleurs classements » vérifiés dans le journal), Shorts (cartes verticales, Shorts en 16:9 entiers au centre),
  pages de chaîne. Pas les directs (non testé, laissé de côté). Les captures d'écran ne montrent pas le plan
  vidéo : à valider à l'œil.

Comparaison avec l'appli officielle, suite (version 1.0.0.0-dev.1128.1515) :
- [x] Rangée mêlant carrés et cartes 16:9 (« Écoutes récentes ») : positions cumulées, plus de chevauchement.
- [x] Titres des cartes coupés au dernier mot entier, sans « … » (relevé sur Accueil, Actualités, Sport).
- [x] Shorts dans une rangée 16:9 (Actualités, Sport « De ces athlètes ») : image verticale au centre, fond de la
  couleur de son bord, logo Shorts en bas à droite (badge REEL du serveur).
- [x] Tuile « Actualiser » (504×450, flèche circulaire) en dernière rangée des rubriques sans suite (Actualités,
  Sport, En direct…) : OK recharge la rubrique.
- [x] « Planifié pour le … » à l'heure de Paris (contexte TV : timeZone Europe/Paris ; c'était l'heure du Pacifique).
- [x] Abonnements : logo Shorts devant « Shorts » (chaîne choisie), « 4K » sur la ligne des vues quand la chaîne
  n'est pas écrite, 1re rangée sans titre remontée de 32 px, entrée choisie en gris aussi menu ouvert.
- [x] « Recherche vocale » dans la barre quand le micro est sélectionné (accueil, rubriques, recherche).
- [x] Musique : logo « Music » en haut à droite (à la place de l'horloge) ; carte carrée d'un titre : après le délai
  d'aperçu, la musique se lance (toujours avec le son), pochette gardée, 3 barres animées en bas au centre.
- Paramètres : pas comparés (les nôtres sont propres à l'appli).

Retours du 28 nov., fin d'après-midi (version 1.0.0.0-dev.1128.1439) :
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Cast : annonce de fin de vidéo retirée (retour à la version qui se connectait).
- [x] Historique ouvert depuis la Bibliothèque : sous-page (pas de menu, flèche retour à gauche, gauche depuis le
  micro ou la 1re carte), avec les 3 boutons ; même écran que la rubrique Historique.
- [x] Sous-pages en grille (À regarder plus tard, Playlists, Musique, Podcasts, Vos vidéos) : les cartes restent en
  place, la sélection se déplace ; droite sur la dernière carte d'une ligne → première de la suivante ; haut / bas
  gardent la colonne.
- [x] Jeux vidéo : jaquettes grises = images PNG non décodées par le serveur (PNG ajouté) ; un jeu ouvre sa page
  comme l'appli TV (bannière fine, avatar, nom, S'abonner, rangées Direct / Recommandations…, flèche retour),
  sélection sur la première vidéo.
- [x] Musique / Podcasts (styles de l'appli TV) : cartes carrées 297 px (TILE_STYLE_YTLR_SQUARE : Meilleurs
  classements, Playlists recommandées, Mix de titres, Entendus dans des Shorts, Podcasts populaires) ; mix avec
  leur image (« Mix Récent », « Mix archives ») et « ((•)) Mix » avec feuillets ; ♪ devant la durée des titres
  musicaux ; artistes ronds à 333 px d'écart (au lieu de 564).
- [x] Fait en 1.0.0.0-dev.1128.1508 (à valider) sauf cartes carrées de l'accueil : aperçu sonore des cartes carrées (musique qui se lance avec les 3 barres animées) ; cartes
  carrées dans l'accueil ; logo « Music » en haut à droite de la rubrique Musique (l'horloge est affichée).

Retours du 28 nov., début d'après-midi (version 1.0.0.0-dev.1128.1318) :
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Abandonné le 28 nov. (connexion impossible ; retiré, cast mis de côté) : Cast, boucle : le journal complet montre que le téléphone n'envoie AUCUN message pour la boucle (ni à
  l'activation, ni à la fin). Essai : la TV annonce la fin (état 0, comme l'appli officielle) et attend 3 s que le
  téléphone relance la vidéo (play, seekTo, setPlaylist) avant d'enchaîner. Volume stable de nouveau grisé ;
  qualité toujours grisée.
- [x] Validé le 28 nov. : Menu de gauche : Shorts encore en chargement oubliés dès qu'on passe sur une autre rubrique (ils s'affichaient
  à leur arrivée par-dessus Historique…).
- [x] Validé par l'utilisateur le 7 déc. : jeton PO en place sur le serveur. 2e compte (Nzo Serveur), historique : bloqué côté YouTube. Toute lecture est refusée à ce compte, par la
  session web (« La page doit être actualisée ») comme par le compte TV (« L'application YouTube doit
  redémarrer ») : c'est le blocage qui demande le jeton PO (attestation), écarté. La nouvelle liaison web n'y
  change rien. Envoi de secours par le compte TV ajouté (utile si seule la session web est refusée).

Retours du 28 nov., après-midi (version 1.0.0.0-dev.1128.1233) :
- [x] Validé le 28 nov. : Historique : boutons affichés dès l'arrivée (ils attendaient la fin de l'animation du menu, jamais tout à
  fait finie) ; menu ouvert : ils glissent avec la page et sont coupés au bord de l'écran.
- [x] Validé le 28 nov. : Suspendre / Activer : le bouton change tout de suite (l'état lu sur le site, en retard, est ignoré 20 s).
  Testé sur le 2e compte : suspendre puis activer, état confirmé par le site.
- [x] Validé le 28 nov. : Filtres : ce sont ceux de YouTube (paramètres de l'appli TV). « Shorts » : tous en Shorts (ceux de plus d'une
  minute arrivaient comme des vidéos) ; « Vidéos » : sans les Shorts ; Shorts de plus d'une minute reconnus aussi
  dans « Tout » (miniature verticale / adresse /shorts/). « Podcasts » : choix de YouTube (tests Dolby Vision).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 28 nov. (nouvelle liaison sans effet ; voir plus haut) : 2e compte (Nzo Serveur) : rien n'arrive dans l'historique car YouTube refuse toute lecture à sa session web
  (« La page doit être actualisée », clients site, mobile, TV) ; déjà le cas avant Suspendre / Activer. À essayer :
  relier de nouveau la session web de ce compte. Point de diagnostic serveur : /v1/history/dbgplayer.
- [x] Validé le 28 nov. : Abonnements sans abonnement : message « Aucun abonnement » au lieu du squelette sans fin ; gauche / Retour
  ouvrent le menu sur une page vide.
- [x] Validé le 28 nov. : Playlists vides : couverture unie avec icône (au lieu de l'image grise floue) ; « Retour » (OK) fonctionne.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Cast : journal complet de tout ce qu'envoie le téléphone (« cast ← … ») pour trouver boucle, volume stable
  (plus grisé mais ne s'active pas) et qualité (toujours grisée). À retester puis lire le journal.

Retours du 28 nov., midi (version 1.0.0.0-dev.1128.1148) :
- [x] Bibliothèque → Podcasts vide : normal (aucun podcast enregistré, la page de YouTube est vide aussi) ; la
  flèche retour est maintenant accessible (gauche) même sur une page vide.
- [x] Bibliothèque : case « Films et séries TV » retirée (contenus payants).
- [x] Validé le 28 nov. : Nouvelles rubriques « À regarder plus tard » et « Playlists » (Paramètres → Sections du menu) ; depuis la
  Bibliothèque, ces pages restent des sous-pages avec la flèche retour.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé en partie le 28 nov. (refait plus haut) : Historique (rubrique) : trois boutons à droite de la barre de recherche, comme l'appli TV : filtre (Tout,
  Musique, Shorts, Podcasts, Vidéos ; paramètres de l'appli TV appliqués à l'historique par jour du site),
  « Suspendre l'historique » / « Activer l'historique » et « Tout effacer » (boutons du site, avec confirmation).
  Le dernier bouton s'aligne sur le bord droit des cartes, à gauche de l'horloge si elle est affichée.
  Filtre testé ; Suspendre et Tout effacer NON testés (à tester sur un autre compte).
- [x] Historique : plus de logo Shorts devant les jours.

Retours du 28 nov. (version 1.0.0.0-dev.1128.0115) :
- [x] Validé le 28 nov. : Bibliothèque qui ne s'affichait pas (l'écran restait sur Historique…) : quand sa page en cache avait plus de
  5 min et que la pile partait d'une rubrique, la réponse ne trouvait pas sa page. Corrigé.
- [x] Validé le 28 nov. : Bibliothèque, « À regarder plus tard » ouvrait l'historique : le serveur ignorait les paramètres de la case
  (FEmy_youtube + params). Les cases portent maintenant « id~params~titre ».
- [x] Sous-pages de la Bibliothèque (À regarder plus tard, Playlists, Vos vidéos…) comme l'appli TV : grille de
  3, titre 36 px en haut à gauche, pas de menu de gauche, flèche retour au milieu à gauche (gauche puis OK).
- [x] Bibliothèque : plus d'horloge par-dessus les cases ; sous-titre des rangées (« Vidéos ajoutées »).
- [x] Page de playlist comme l'appli TV : mosaïque 2×2 (576 px), titre 54 px, propriétaire • vidéos • vues
  (cadenas / globe), bouton boucle (la playlist recommence après la dernière vidéo), bouton « i » si description,
  liste à droite (288×162, 198 px), fond carré au centre assombri ; playlist vide : « Retour » et message.
- [x] Rubriques : toutes les rangées (4 pages de plus, comme en descendant), sous-titres (« Basées sur vos
  abonnements… ») et icônes des rangées (Minecraft…), jaquettes des jeux (« Top des jeux en direct »).
- [x] Défilement vers la droite des rubriques : vérifié côté serveur, certaines rangées ont vraiment une fin
  (YouTube n'en donne pas plus : Recommandations d'En direct 38 vidéos, Écoutes récentes 28…), d'autres continuent.
  Jeux vidéo : aucune suite pour ses rangées. À comparer avec l'appli officielle (s'arrête-t-elle au même endroit ?).
- [x] Menu de gauche : séparateur après Bibliothèque (Historique en fin de liste l'empêchait) ; replié, il défile
  pour montrer la rubrique ouverte (Musique, Actualités, Sport, Historique étaient cachées).
- [x] Badge « EN DIRECT » avec l'icône ((•)) comme l'appli TV.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Cast : écran présenté comme l'appli officielle (app « lb-v4 », clientVersion) ; nowPlaying avec
  playabilityStatus, allowLike… et onAudioTrackChanged, comme l'appli officielle (lus par un écouteur branché sur
  elle). Qualité, volume stable et boucle à retester.
- [x] Aperçu vidéo plus lancé sur les cartes non vidéo (playlists, cases : « id manquant » au journal).

Retours du 27 nov., nuit (version 1.0.0.0-dev.1127.2223) :
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 28 nov. (qualité indisponible, volume stable grisé ; refait plus haut) : Cast, capacités : celles de l'appli YouTube officielle de la TV, lues dans son « loungeStatus » (télécommande
  de test associée par code TV) : dsp,dpa,mic,ntb,ads,asw,apw,pas,dcn,dcp,drq,svq,sads,que,mus, plus vsp
  (vitesse). « mlm » retiré (absent de l'appli officielle, a cassé les sous-titres). « svq » devrait débloquer la
  qualité ; volume stable sans doute « asw »/« apw ».
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 28 nov. (la boucle s'active sur le téléphone mais rien ne se passe) : Cast, boucle : comme l'appli officielle, « onPlaylistModeChanged » (shuffleEnabled, loopEnabled) ; champs
  inconnus de setPlaylist et setAutoplayMode journalisés pour trouver le message du téléphone.
- [x] Validé le 28 nov. : Cast, sous-titres : retour au fonctionnement validé (sans « mlm »).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 28 nov. (on atteint vite la fin ; refait plus haut) : Rubriques (En direct, Jeux vidéo, Podcasts, Musique, Actualités, Sport…) : défilement sans fin vers la
  droite dans chaque rangée (« S » après la rangée, /v1/rowmore?f=p à 8 cartes du bout).
  Vérifié côté serveur : En direct et Musique ont une suite ; Jeux vidéo n'en a pas (YouTube n'en donne aucune).
- [x] Validé le 28 nov. : Paramètres : le fond blanc de la sélection glisse entre catégories et entre réglages (comme le menu de
  gauche) ; la colonne de droite défile vers le haut ou le bas selon le sens (l'ancienne part, la nouvelle
  arrive), plus de fondu « bouncy ».
- [x] Validé le 28 nov. : Plus aucun « Chargement… » : squelettes gris (description, commentaires, réponses, menus Signaler /
  playlists, nom de chaîne), écran noir avant une vidéo, notes de version et administration vides en attendant ;
  plus de roue dans les Shorts (la miniature suffit).
- [x] Validé le 28 nov. : Playlist : fond = miniature de la carte de la playlist (sa 1re vidéo) tout de suite, squelette du titre et de
  la liste, tout s'affiche d'un coup à l'arrivée ; serveur : une seule page de suite au départ (le reste en
  descendant), donc plus rapide (À regarder plus tard : 1,8 s avant).

Retours du 27 nov., tard (version 1.0.0.0-dev.1127.2059) :
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 27 nov. (refait plus haut ; a cassé les sous-titres) : Cast, boucle : la télécommande web de YouTube (remote.js) montre la vraie forme : capacité « mlm » de
  l'écran (multi-state loop mode), « loopMode » envoyé avec la liste (LOOP_MODE_OFF, …), réponse
  « onLoopModeChanged ». Capacité ajoutée, loopMode lu dans tout message, état de la TV renvoyé.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 27 nov. (grisés sur le téléphone, refait plus haut) : Cast, qualité et « Volume stable » : toujours aucun message connu (le téléphone n'a rien envoyé). Le serveur
  journalise maintenant les capacités annoncées par le téléphone (« cast : téléphone … capacités ») pour trouver
  les bonnes ; à relire après le prochain essai.
- [x] Validé le 27 nov. : Accueil, défilement sans fin : la suite échouait (« browse 400 » : jeton pas décodé par le serveur). Corrigé
  et vérifié côté serveur (suite de « Recommandations » reçue) ; pas vu sur la TV.
- [x] Validé le 27 nov. pour le menu de gauche (Paramètres refaits plus haut) : Animations : menu de gauche, le fond blanc de la sélection glisse d'une entrée à l'autre (texte noir quand
  il passe dessous) ; Paramètres, passer d'une catégorie à l'autre ne rejoue plus l'entrée de page (seule la
  colonne de droite change en fondu), entrer dans une catégorie garde l'animation d'entrée.
- [x] Validé le 27 nov. : Bulles retirées : « Recherche… », « Recherche dans l'historique… », « Shorts… », « Moment fort », vitesse
  et recherche vocale venues du téléphone, chat affiché / masqué. Aides retirées : « OK : confirmer • Retour :
  annuler » (3 fenêtres), modes d'emploi des pages Sections, SponsorBlock, Vidéo entière, liste noire (sauf l'appui
  long pour bloquer une chaîne), écran d'accueil (« OK sur le champ… »), liaison (« Retour : fermer »), ajout de
  compte (« Retour : annuler »). Gardés : « Appuyez sur OK pour passer » (SponsorBlock), confirmations à double
  appui (Retour pour quitter, supprimer un compte).

Retours du 27 nov., fin de soirée (version 1.0.0.0-dev.1127.2043) :
- [x] Validé le 27 nov. : Commentaires : les siens toujours en tête, pour toujours (data/mycomments.txt sur le serveur : compte, vidéo,
  identifiant). Trouvés à la publication depuis la TV, sur la 1re page du site (session web : commentaires dont
  l'auteur est le compte, ceux publiés depuis le site ou le téléphone) et dans les pages de l'API ; absents de la
  page : redemandés par identifiant ; supprimés : oubliés. Jamais vérifié avec un commentaire publié ailleurs.
- [x] Validé le 27 nov. : Historique : rangée des vidéos d'un jour rapprochée de ses Shorts (110 px au lieu de 44).
- [x] Validé le 27 nov. : Lecteur de Shorts : étiquettes et « Doublée automatiquement » alignées sur le bord gauche du bouton du titre.
- [x] Validé le 27 nov. : Cast, sous-titres : onSubtitlesTrackChanged au format de l'appli TV (vss_id « .fr » ou « a.fr », kind,
  sourceLanguageCode, comme SmartTube) ; le téléphone recoupait faute de vss_id (vu au journal : « cc fr » puis
  « cc » 0,6 s après). L'état de la TV ne contredit plus un choix du téléphone pendant 8 s.
- [x] Validé le 27 nov. : Cast, recherche vocale : la recherche ne part qu'au statut COMPLETED (avant : une recherche par mot reconnu) ;
  le clavier TV ne s'ouvre plus (aussi pour l'Assistant).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 27 nov. (refait plus haut) : Cast, boucle : la TV annonce onPlaylistModeChanged (loopEnabled) ; tout message du téléphone avec
  « loopEnabled » active ou coupe la boucle (nom du message inconnu : journalisé). « À suivre » ne s'affiche pas en
  boucle (déjà le cas).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Cast, qualité : la TV annonce onVideoQualityChanged (qualité, qualités proposées « [0,2160,…] ») ; tout
  message avec « qualityLevel » relit la vidéo à la même position avec cette limite (nom inconnu : journalisé).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Cast, « Volume stable » grisé : aucun message connu (ni Playlet, ni SmartTube, ni vibecast) ; rien fait.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé le 27 nov. (refait plus haut) : Accueil : défilement sans fin vers la droite : le serveur garde le jeton de suite de chaque rangée (« S »),
  la TV demande la suite (/v1/rowmore) à 8 cartes du bout, cartes ajoutées sans doublon et filtrées.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Refusé en partie le 27 nov. (refait plus haut) : Animations : entrée d'une page (rubrique, page de la Bibliothèque, catégorie des Paramètres, chaîne) en
  fondu + glissement de 40 px (260 ms), menu de gauche fixe ; colonne de droite des Paramètres en fondu +
  glissement de 24 px (180 ms) à chaque réglage sélectionné.

Retours du 27 nov. au soir (faits le 27 nov., version 1.0.0.0-dev.1127.1941) :
- [x] Validé le 27 nov. (soir) : Recherche : depuis le menu, « Rechercher » n'ouvre plus le clavier TV (micro sélectionné ; droite → barre ;
  OK → clavier). Clavier TV fermé par Retour, résultats affichés : Bas depuis la dernière ligne de la liste →
  résultats.
- [x] Validé le 27 nov. (soir) : Sa propre chaîne : plus de bouton S'abonner (Haut / Bas passent par la description) ; ni sous ses propres
  vidéos (lecteur, Shorts). Le serveur ajoute « O 1 » quand la chaîne est celle du compte.
- [x] Validé le 27 nov. (soir) : SponsorBlock › « Vidéo entière » (nouvelle page, remplace « Vidéos entièrement sponsorisées ») : grille,
  une colonne par catégorie (Sponsor, Autopromo, Accès exclusif), lignes Étiquette / Masquées partout / Accueil,
  Abonnements, Chaînes, Recherche, Suggestions du lecteur, Jeux vidéo, Musique, En direct, Actualités, Sport,
  Podcasts, Bibliothèque et historique. Masquage corrigé dans les chaînes (elles n'étaient pas filtrées) et ajouté
  aux suggestions et rubriques. Réglages « sbv_<cat> » (ancien « sb_full » repris par défaut). Une vidéo démasquée
  ne revient qu'au rechargement de la liste.
- [x] Validé le 27 nov. (soir) : Chat des directs comme l'appli TV (captures de l'utilisateur) : une carte sombre par message (avatar rond,
  nom, texte), Super Chat avec en-tête de sa couleur (nom, montant) et message en grand ; tailles Petite / Moyenne
  / Grande, fond Sombre / Translucide / Transparent. Bouton « Chat en direct » (bulle vide / pleine) à la place de
  Commentaires pendant un direct. Avatars des auteurs libérés quand leurs messages sortent.
- [x] Validé le 27 nov. (soir) : Écran d'accueil d'Android TV : vraies chaînes de l'appli (« Continuer à regarder », « Recommandations »,
  « Abonnements », « Shorts », « En direct », « Jeux vidéo », « Musique », « Actualités », « Sport »,
  « Podcasts », « Bibliothèque », « Historique »), 15 vidéos chacune, logo de l'appli, mises à jour 5 min après le
  lancement puis toutes les 30 min (Continuer à regarder : à chaque vidéo quittée). OK sur le nom d'une chaîne :
  sa rubrique dans l'appli. Réglage Compte › « Chaînes de l'écran d'accueil ». La rangée « Ma sélection » est celle
  d'Android TV (Watch Next) : son nom ne dépend pas de l'appli. À ajouter depuis les réglages du lanceur
  (Projectivy) ; jamais vu sur la TV.
- [x] Validé le 27 nov. (soir) : « Annuler » après « Pas intéressé » : le JSON affiché était l'erreur du serveur (pas de jeton d'annulation
  dans le menu de l'appli TV). Le jeton est maintenant cherché dans le panneau du menu et dans la réponse de
  l'avis ; sinon message clair « YouTube ne propose pas d'annuler cet avis » (détail dans le journal du serveur).
  L'annulation elle-même n'a donc jamais marché jusqu'ici : à revérifier.
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Pouces pleins validés le 27 nov. (soir). Refusé : le sien doit rester en tête pour toujours (voir plus bas). Commentaires : son commentaire publié depuis la TV en tête (gardé par le serveur jusqu'à son redémarrage),
  et ses commentaires trouvés dans la 1re page aussi en tête. Pouce plein (J'aime / Je n'aime pas) dans la liste
  et les réponses ; avis gardés sur la TV (cmvote.txt). Seulement les avis donnés depuis cette TV.
- [x] Validé le 27 nov. (soir), alignement à reprendre (voir plus bas) : Lecteur de Shorts : étiquettes de la carte (« Nouveauté »…) au-dessus du titre, au-dessus de « Doublée
  automatiquement » (Shorts ouverts depuis une rangée ; le fil Shorts n'en donne pas).
- [x] CLOS le 12 déc. (fait, refait ailleurs ou limite de YouTube) : Validé le 27 nov. (soir) : volume, vitesse, télécommande, recherche vocale. Encore faux : sous-titres, boucle, qualité, « Volume stable » grisé (voir plus bas). Cast : volume réel de la TV envoyé au téléphone (au lieu de 100 %) et suivi s'il change sur la TV ;
  sous-titres : le téléphone demande l'état (« getSubtitlesTrack ») et n'avait pas de réponse, il les croyait
  coupés ; vitesse de lecture (capacité « vsp », comme Playlet) ; télécommande du téléphone (« dpadCommand » :
  flèches, OK, retour) ; recherche vocale (« voiceCommand » : texte reconnu → recherche ; format deviné, journalisé
  par le serveur) ; lecture en boucle si le téléphone l'envoie dans la liste (champ « loop », deviné). Qualité et
  « Volume stable » : aucun message connu du protocole ; tout message ignoré est maintenant journalisé avec ses
  paramètres (à relire après un essai).

Points 2, 4 à 8 (27 nov.) :
- [x] Signaler un commentaire (panneau d'un commentaire → Signaler → motif → confirmation) : sur un commentaire
  vraiment indésirable.
- [x] « Besoin d'aide ? » sur un compte verrouillé (vraie reconnexion), et la position de l'historique (Short ou
  vidéo arrêtés au milieu → même endroit sur le téléphone).
- [ ] Deux liaisons de session web en même temps avec deux vraies connexions Google.
- [x] Administration toujours accessible après la mise à jour (clé de la TV).

Retours du 27 nov. :
- [x] Validé le 27 nov. (soir) : Pastille SponsorBlock colorée sur les cartes et dans le lecteur (GLITCH : autopromotion en jaune) ;
  couleur changée dans Paramètres › SponsorBlock → la pastille suit ; « Masquées » ne marchait pas dans les
  chaînes (refait, voir plus haut).
- [x] Validé le 27 nov. : couvertures des Shows de la chaîne GLITCH.

Grosses fonctionnalités (26 nov., soir) :
- [x] Administration du serveur (droits dans data/admins.txt : tes TV et comptes, toutes les TV, tous les comptes).
- [x] Préchargement « À regarder plus tard » : démarrage immédiat d'une vidéo de la playlist.
- [x] Chat des directs : refait et validé le 27 nov. (soir). [x] Validé le 27 nov. : paroles synchronisées d'un clip.
- [x] SponsorBlock : chapitres de la communauté (pas trouvé de vidéo). [x] Validé le 27 nov. : remplissage.
- [ ] Synchronisation des réglages entre deux TV (une seule TV sous la main). [x] Validé le 27 nov. : liste noire,
  sauvegarde / restauration.
  (Reprise d'une version plus récente du serveur vérifiée le 27 nov. : la TV l'applique au démarrage.)
- [x] Validé le 27 nov. : notifications des nouvelles vidéos, « Continuer à regarder » (Projectivy : rangée
  « Ma sélection » ; chaînes nommées ajoutées, voir plus haut).
- [x] Home Assistant : remplacé par l'intégration « Ultimate Smart Tube » (8 déc.). Reporté par l'utilisateur le 27 nov. : il n'est pas sûr que ce soit ce qu'il veut ; à revoir avec lui.

Petits restes (26 nov.) :
- [x] Validé le 27 nov. : mode invité, puis retour au compte.
- [x] Validé le 27 nov. : Pas intéressé / Ne pas recommander → « Vidéo masquée » (Annuler : voir plus haut).
- [x] Validé le 27 nov. : commentaires J'aime / Je n'aime pas, Répondre (suite : voir plus haut).
- [x] Validé le 27 nov. : avis sur l'appli « Dicter un message ».
- [x] Validé le 27 nov. : Shorts « Nouveauté », « Doublée automatiquement », fond plus varié.
- [x] Validé le 27 nov. (soir) : Directs : miniatures de l'avance rapide, vitesse quand on est en retard.
- [ ] Cast : volume du téléphone, sous-titres du téléphone, vidéo envoyée appli fermée / en arrière-plan.
- [x] Validé le 27 nov. : chaîne ouverte depuis une chaîne → Retour ; page « Vidéos » ; barre de recherche des
  rubriques.
- [x] Validé le 27 nov. : avatar du compte Nzo Serveur (c'est bien un « N » sur fond vert : l'avatar du compte).

Historique et liaison :
- [x] 26 nov. : icônes des réglages, boutons de choix plus larges et flèche « + N » quand il y a d'autres choix,
  pastille rouge « session web à lier » (non vue sur la TV), son de l'aperçu (réglage), serveur modifiable
  (Tester / Valider), écran d'accueil (choix du serveur) au premier lancement.
- [x] Paramètres par catégories (25-26 nov.) : 8 catégories avec aperçu des valeurs, puis entrées avec leur
  valeur actuelle, en-tête « Paramètres › Catégorie ».
- [x] Shorts (25 nov.) : « Piste audio » toujours ouvrable (« Originale » seule), sous-titres « Désactivés »,
  réponses d'un commentaire → commentaires du Short suivant en défilement automatique.
- [x] Historique (25 nov.) : chaque jour = une rangée de Shorts (titrée du jour) puis une rangée de vidéos sans
  titre ; un Short s'ouvre dans le lecteur de Shorts ; vrai logo des Shorts (accueil, menu, chaînes).
- [x] Historique : une vidéo longue **jamais regardée ailleurs**, arrêtée au milieu (avec ou sans saut) → même
  position et barre rouge au même endroit sur le téléphone.
- [x] Écran de liaison (24 nov.) : fond de l'appli TV (uni_tube_gradient, **mis en place sans test**), QR code
  scanné au téléphone → page avec le code déjà saisi et la TV reconnue, « Continuer » ; « Générer un nouveau
  code » ; Retour ferme l'écran ; l'écran se ferme tout seul une fois la session liée.
- [x] « Oublier la session web » : demande une confirmation (OK : oublier, Retour : annuler).
- [ ] Deux liaisons Ultimate Firefox Tube en même temps (deux TV ou deux codes).
- [x] **Sous-titres traduits (8 déc.) — validé par l'utilisateur le 12 déc. avec DeepL ; ordre changé le 12 déc. : Google d'abord, puis DeepL (offre gratuite de DeepL non renouvelée : 1 million de caractères une seule fois), puis le serveur local** : chaîne DeepL (clé mt_deepl, contexte envoyé) → Google (mt_google, quota limité à 16 000 caractères/jour dans la console pour rester gratuit) → serveur local ; moteur épuisé mis de côté 24 h ; traductions enregistrées dans data/mt/<id>.gz, gardées 5 ans. Clés testées depuis le serveur (DeepL : lignes gardées, limite 1 000 000/mois) ; à valider par l'utilisateur sur la TV (journal : « traduits par DeepL », « enregistrée »).
- [x] Ajout d'un compte (24 nov.) : même écran que la connexion de l'appli TV et que la liaison (fond, carte du
  QR code), « Étape 1 sur 2 », « Ajouter votre compte Google » et le texte de l'appli TV, bouton « Générer un
  nouveau code », QR code vers google.com/device?user_code=… (Google n'a plus qu'à faire confirmer le code). Puis,
  dès le compte ajouté, l'écran de liaison s'ouvre tout seul en « Étape 2 sur 2 » (fermé tout seul si la session
  web du compte est déjà liée ; Retour : plus tard). Vérifié sur la TV : écran, QR code décodé, nouveau code,
  annulation. Étape 2 non vue (il faudrait ajouter un vrai compte).
- [x] Ajout d'un 2e compte bloqué à l'étape 1 (signalé le 24 nov.) : code validé sur le téléphone (« succès »),
  mais la TV régénérait un code. La connexion échouait côté serveur sans laisser de trace (le compte est lu par
  « channels?mine=true » ; un échec, ex. compte sans chaîne ou erreur réseau, devenait un « échec » muet). Corrigé :
  raison journalisée (« connexion par code refusée ») et affichée sur la TV, nouvel essai sur erreur réseau, compte
  sans chaîne lue par l'API accepté (identité Google via accounts_list). Cause exacte à confirmer au prochain essai.
- [x] Validé par l'utilisateur le 24 nov. (autre compte refusé) : liaison, même compte que la TV : avant d'enregistrer la session, le serveur compare l'e-mail du
  compte Google (account/accounts_list avec le jeton de la TV et avec la session web), sinon la chaîne de la TV parmi
  celles du compte de la session, sinon le nom ; autre compte → refus, Firefox fermé, la page l'explique. Le
  journal du serveur indique ce qui a été trouvé (« vérification du compte »). À valider (et avec un autre compte).
- [x] Validé par l'utilisateur le 24 nov. : Google ouvert directement sur le mot de passe avec l'e-mail du compte de la TV. 1er essai raté (24 nov.) :
  l'e-mail du compte de la TV est dans « accountByline » (pas dans l'en-tête cherché), et Google s'arrête de toute
  façon sur l'étape de l'adresse (champ rempli par « Email= »). Corrigé : e-mail lu au bon endroit, l'extension de
  Firefox appuie une fois sur « Suivant » si le champ contient exactement cet e-mail. Vérifié côté serveur : page
  du mot de passe atteinte (champ mot de passe actif). À valider par l'utilisateur.
- [x] Validé par l'utilisateur le 24 nov. (terminé) : téléphone, clavier qui s'ouvre / se ferme sans bandes grises (échelle fixe, image calée en haut, le clavier
  recouvre l'ancienne image le temps que Firefox se redimensionne). À valider.
- [x] Validé par l'utilisateur le 24 nov. (terminé, ne plus y toucher) : connexion Google depuis un téléphone : page détectée « téléphone » → Firefox en mode téléphone
  (agent Firefox pour Android, densité de l'écran du téléphone, plus de largeur minimale), écran net en pixels
  réels ; bouton clavier en bas à droite (ouvre le clavier du téléphone : lettres, retour arrière, Entrée).
  Retour de l'utilisateur (24 nov.) : disposition bonne, mais zoom au pincement et curseur qui glisse bouton enfoncé.
  Corrigé : gestes d'une page de téléphone (toucher = clic, glisser = défilement avec élan, pincement et double
  toucher ignorés, pas de curseur, pas de zoom de Firefox). À valider, et la vitesse du défilement à juger.
  Zoom validé par l'utilisateur (24 nov.). Clavier refait comme une page Android (24 nov.) : plus de bouton ;
  une extension dans le Firefox du home lab (ultimate-firefox/kbd) signale les champs de saisie et le focus,
  la vue ouvre le clavier du téléphone en touchant un champ (clavier e-mail, mot de passe ou chiffres selon le
  champ), le ferme en touchant ailleurs, et l'écran de Firefox se limite à la partie au-dessus du clavier (le
  champ reste visible). Vérifié côté serveur (champ e-mail de Google signalé) ; clavier sur un vrai téléphone à valider.

SponsorBlock (24 nov.) :
- [x] Paramètres → SponsorBlock : œil, action (menu des 4), couleur (pastille) par catégorie ; la barre suit.
- [x] « Confirmer avec OK » : OK pendant la fenêtre passe le passage ; Retour ferme la fenêtre ; la fenêtre et son
  trait qui se vide.
- [x] « Couper le son » : plus de son pendant le passage, son rétabli après (et en quittant la vidéo).
- [x] « Passer automatiquement » et « Ne rien faire » : comme avant / rien.

Lecteur et Shorts :
- [x] Halo blanc autour des boutons blancs sélectionnés du lecteur.
- [x] Enregistrer (bouton du lecteur et Plus des Shorts) : un seul panneau « Enregistrer la vidéo » à droite ;
  Retour revient au menu Plus.
- [x] ⚙ et panneaux : la vidéo réduite garde son format (plus d'image étirée).
- [x] Bulle « Appuyez de nouveau sur Retour pour quitter la vidéo » visible.
- [x] ⚙ → Qualité : seulement les qualités de la vidéo ; « Auto (…) » affiché.
- [x] ⚙ → Piste audio (vidéo doublée) et Shorts → Plus → Piste audio.
- [x] « Volume des vidéos » à l'oreille (une vidéo très forte doit être baissée en « Normalisé »).
- [x] Shorts : défilement automatique (flèche barrée = désactivé), aussi avec commentaires / Plus ouverts ;
  chargement dans le cadre avec la première image ; interface gardée quand le Short recommence (plus d'image noire) ;
  Retour depuis la chaîne → le Short.
- [x] Shorts : « Abonné » + cloche, menu Toutes / Personnalisées / Aucune / Se désabonner (aussi sur la page de chaîne).
- [x] Shorts : description vide → « Pas de description disponible pour cette vidéo ».
- [x] Shorts → Plus → Signaler (liste, motif secondaire, confirmation ; envoi jamais essayé) et Commentaires (avis
  sur l'appli).
- [x] Minuteur de mise en veille (⚙ du lecteur), jamais vu à l'écran.

Commentaires :
- [x] Publier un commentaire à la voix (dictée + confirmation) : **publication jamais essayée** (commentaire public).
- [x] Commentaire ouvert : texte entier, barre de défilement, boutons, « Répondre en tant que … », réponses.

Pages et accueil :
- [x] Page de chaîne : panneau Notifications, « ...plus » → À propos, Haut → micro et recherche, chaînes en rond,
  playlists, petites cartes Vidéos / Playlists, tri Les plus récentes / Populaires / Les plus anciennes.
- [x] Accueil : clic sur une chaîne de « Vos chaînes préférées » → sa page ; « Émissions recommandées » avec
  couverture (rangée pas vue pendant les tests).
- [x] Menu d'options (appui long sur OK sur une carte) : panneau de l'appli TV, Lire, À regarder plus tard, playlist,
  chaîne, Pas intéressé, Ne pas recommander la chaîne (confirmation).
- [x] DeArrow : titres et miniatures (image tirée de la vidéo).
- [x] Return YouTube Dislike : nombre de « Je n'aime pas » dans la fiche, jamais vu à l'écran.
- [x] Squelette gris pendant un chargement lent, jamais vu.
- [x] Miniatures de chapitres en 4:3 (bandes noires) recadrées, à revoir sur une vidéo concernée.
- [x] Lecture d'une playlist dans l'ordre jusqu'au bout ; multi-comptes avec un deuxième compte Google.

Validé par l'utilisateur le 23 nov. : session web au-delà de 24 h (aucune expiration dans les journaux), décompte de
« À suivre », icône « Liens dans la vidéo », Shorts au bon format hors de l'écran Shorts, vignettes des chapitres,
Remplir l'écran, son aux vitesses, HDR, quitter en deux appuis, sous-titres automatiques, délai de l'aperçu,
personnalisation des cartes, nom de cast, cast depuis le téléphone, aperçu vidéo sur les cartes.

Validé par l'utilisateur le 22 nov. : écran de fin, compte à rebours, avance rapide maintenue, retour depuis une
chaîne, fermeture d'un vrai onglet Firefox, lecture en boucle, télécommande web, chapitres (barre, touches de la
rangée), vitesse par chaîne, horloge, avance rapide / rangée des chapitres / épaisseurs de la barre / animations.

### Comparaison avec l'appli YouTube officielle (22 nov., soir)

- [x] Avance rapide comme YouTube : les flèches ouvrent l'avance rapide (vidéo en pause, seulement la barre et
  l'aperçu), rien n'est appliqué avant OK ; OK applique et masque les commandes ; Retour annule (la vidéo reprend
  là où elle était, commandes affichées sur la barre). Touches média ⏪⏩ : toujours appliquées d'elles-mêmes.
  Vérifié sur la TV (3 s sans OK : rien ne bouge).
- [x] Après OK, la barre reste sur l'endroit choisi pendant le chargement (plus de retour à l'ancienne position).
  Vérifié sur la TV.
- [x] Aperçu de l'avance rapide mesuré sur YouTube : miniature 335×188 sans bordure, bas à 575, chapitre visé
  (gras 24 px) et temps (24 px) centrés dessous. Vérifié.
- [x] Barre de lecture : chapitres en coupures de 6 px (plus de traits noirs), coins arrondis ; « 0:11 • Chapitre »
  d'une seule couleur (210), durée plus sombre (170) ; « S’abonner » avec l’apostrophe de YouTube ; âge de la
  vidéo abrégé « il y a 1 a » comme l'appli TV.
- [x] Menu ⚙ du lecteur refait comme YouTube : la vidéo se réduit à gauche, cartes 612×96 à droite (icône, titre,
  valeur, chevron ou case à cocher), sous-menus (Retour revient à « Paramètres »), cases qui laissent le menu
  ouvert. Positions vérifiées à 1–2 px près sur une capture de YouTube.
- [x] « Stats pour les nerds » comme YouTube : mêmes lignes en anglais (Video ID / sCPN, Viewport / Frames, Current /
  Optimal Res, Volume / Normalized, Codecs, Color, Connection Speed, Network Activity, Buffer Health, Mystery
  Text, Date), cadre noir à 80 %, calé à droite (à gauche quand le menu ⚙ est ouvert), graphes circulaires.
- [x] Menu ⚙ (22 nov., soir) : « Qualité » en tête comme YouTube (« Auto (1080p) », choix pour la vidéo en cours :
  relue à la même position, vérifié 1080p → 480p) et « Audio » (Comme YouTube / Volume stable / Sans
  normalisation, appliqué tout de suite).
- [x] Menu ⚙ : Piste audio (doublages) ajoutée le 23 nov. ; Signaler et Commentaires sont dans Plus des Shorts.
- [x] Menu ⚙ du lecteur classique : Signaler et Commentaires (avis) ajoutés (26 nov.). Vérifié sur la TV.
- [x] Avance rapide : courbe « les plus regardés » et rangée des chapitres en miniatures : faites.
- [x] Aperçu sur les cartes : pas pu comparer avec celui de YouTube (l'appli reprend directement la dernière vidéo).
- Sans équivalent chez YouTube (gardés en plus) : Remplir l'écran, réglage du volume des vidéos (YouTube normalise
  toujours, comme notre « Comme YouTube » par défaut), affichage des cartes, délai de l'aperçu, horloge.

### Retours du 22 nov. (soir) — validés : chapitres, vitesse par chaîne, horloge, télécommande web

- [x] Barre de visionnage rouge sous les miniatures (accueil, suggestions, playlists, aperçu) : suit les coins
  arrondis du bas, comme YouTube (nouvelle primitive gl.rrect_part). Vérifié sur la TV.
- [x] Avance rapide : le curseur glisse vers la nouvelle position au lieu de sauter (même amorti que le reste de
  l'interface). À juger à l'œil (capture impossible pendant le glissement).
- [x] Arrêt aux chapitres (Paramètres → « Arrêt aux chapitres », activé par défaut) : 0:16 → 0:24 (début de
  « Filtering ») → 0:26, le pas d'origine reprend après l'arrêt. Pas d'arrêt quand la touche est maintenue (pas
  accéléré). Vérifié sur la TV.
- [x] Paramètres → « Avance et recul » : 5, 10 (défaut), 15 ou 30 s par appui.
- [x] Passages SponsorBlock : bulle de la couleur du passage, 12 px de haut (2 px de plus que la barre en haut et
  en bas), coins arrondis, sans coupure dans la barre. Vérifié sur la TV.

### Avance rapide façon YouTube, suite (22 nov., soir)

- [x] Glissement du curseur : nouvelle courbe (sortie douce cubique, durée fixe de 200 ms, relancée à chaque appui)
  au lieu du rattrapage amorti jugé bizarre. L'image et le temps de l'aperçu sont ceux de la position choisie, seul
  le cadre suit le curseur. À juger à l'œil.
- [x] Rangée des chapitres (mesurée sur l'appli YouTube) : avance rapide commandes masquées, arrêtée depuis 1 s sans
  OK → miniatures des chapitres 336×188 tous les 354 px (images de YouTube, données par le serveur), titres en gras,
  « Appuyez sur la flèche vers le haut pour afficher les chapitres » ; Haut → gauche/droite passent de chapitre en
  chapitre (curseur au début du chapitre), OK applique, Retour / Bas reviennent à l'avance rapide. Vérifié sur la TV.
- [x] Comme YouTube : avance rapide depuis la barre affichée → tout reste affiché, pas d'aperçu ni de rangée ;
  commandes masquées → seulement la barre fine et l'aperçu.
- [x] Barre sélectionnée plus épaisse comme YouTube (8 → 12 px, mesuré), mais en douceur (YouTube : d'un coup).
- [x] Passages SponsorBlock : morceaux de barre à part comme des chapitres (coupures de 6 px), de leur couleur,
  même épaisseur que la barre. Vérifié sur la TV.

### Avance rapide et barre, mesurées sur l'appli YouTube (22 nov., soir, enregistrement écran rapide)

- [x] Avance rapide depuis la barre affichée : les commandes disparaissent dès le premier appui (comme YouTube),
  aperçu puis rangée des chapitres 0,5 s après le dernier appui.
- [x] Parcours des chapitres comme YouTube : « ‹ Passez d'un chapitre à un autre › », cadre blanc de 9 px autour de
  la miniature sélectionnée, miniature centrée sur le début du chapitre dans la barre, curseur masqué, morceau du
  chapitre en blanc dans la barre ; Bas revient à l'avance rapide (même position), Retour annule.
- [x] Trois épaisseurs de barre (mesurées) : 8 px sur les boutons, 12 px barre sélectionnée, avance rapide : seul le
  chapitre du curseur à 12 px, le reste à 8 px ; parcours des chapitres : tout à 8 px. Passages animés.
- [x] Curseur rond de 29 px (YouTube) au lieu de 24.
- [x] Arrondis de la barre et des chapitres : demi-hauteur, recalculés avec l'épaisseur (plus arrondi que YouTube,
  qui n'arrondit que les deux bouts : choix de l'utilisateur).
- [x] Courbe « les plus regardés » pendant l'avance rapide (22 nov., soir) : 100 intensités données par YouTube
  (réponse « next », lues par le serveur), courbe blanche à 20 % posée sur la barre, de 6 à 60 px (4 à 40 dp),
  coupée aux chapitres, comme YouTube. Vérifié sur la TV.
- [x] Position des miniatures dans le parcours des chapitres (d'après 11 captures de l'utilisateur sur YouTube) :
  miniature visée centrée sur le début de son chapitre dans la barre ; si elle sortait à gauche de l'écran, calée
  sur le début de la barre (premier chapitre) ; la rangée ne finit jamais avant la fin de la barre (derniers
  chapitres calés à droite). Vérifié sur la TV (premier, deuxième, troisième et dernier chapitres).
- [x] Rangée des chapitres : un seul glissement (sortie douce, 250 ms) vers la nouvelle position, calculée sur la
  position choisie ; avant, elle suivait le curseur qui glisse et sautait d'une miniature à chaque changement.
  À juger à l'œil.
- [x] Retour pendant l'avance rapide : le curseur revient à sa place en glissant (150 ms), comme YouTube.
- [x] Miniatures de chapitres : recadrées au centre en 336×188 par le serveur (certaines sont en 4:3 avec bandes
  noires). Pas reproduit sur la vidéo de test (déjà sans bandes) : à vérifier sur la vidéo où c'était visible.

## Personnalisation et correctifs du 30 déc. — À VALIDER
- [ ] **Menu de l'appui long sur OK dans tous les écrans** : il s'ouvrait dans la recherche et sur les pages de chaîne,
  mais n'y était pas dessiné (invisible, il prenait les touches). Il s'ouvre maintenant sur la carte vraiment
  sélectionnée, dans tous les écrans : recherche, chaîne, Bibliothèque (historique, à regarder plus tard, playlists,
  y compris la liste d'une playlist), abonnements.
- [ ] **Vidéos sous les commandes du lecteur** : droite sur la 3e vidéo d'une ligne → 1re vidéo de la ligne suivante.
- [ ] **Couleurs de la barre de lecture** (Paramètres › Affichage) : comme YouTube (couleur inactive / active) ou
  couleur unique. Chaque couleur peut être unie ou en dégradé (autant de couleurs que voulu, répartition avec
  poignées et « 30 % | 70 % » sur chaque part, angle par pas de 15°, dégradés prêts). Le dégradé s'étale sur toute la
  barre (la lecture le dévoile) ou sur la seule partie lue.
- [ ] **Sélecteur de couleur** commun : couleurs prêtes, teinte, saturation, luminosité, rouge, vert, bleu, code
  hexadécimal (saisie aux chiffres de la télécommande ou haut / bas). Aussi pour les couleurs SponsorBlock.
- [ ] **Cadre des cartes** : couleur unie, dégradé ou une couleur par côté (remplace « Couleur d'accent », repris).
- [ ] **Décorations festives** autour de la carte sélectionnée : Noël du 1er au 25 déc., Nouvel An les 31 déc. et
  1er janv. ; réglage pour les désactiver ou forcer une fête (aperçu).
- [ ] **Temps à droite de la barre** : durée totale, temps restant, ou les deux ; option « (durée sans passages) »
  qui retire les passages SponsorBlock affichés sur la barre.
- [ ] **Boutons du lecteur** : chaque bouton (sauf lecture / pause) peut être masqué ; les autres se resserrent.
- [ ] **Packs d'icônes au choix** (YouTube / Material actuel, Fluent, Phosphor, Tabler, Lucide…) : PAS FAIT,
  il faut télécharger les polices d'icônes (permission demandée). Cupertino (SF Symbols) interdit hors appareils
  Apple : remplacé par un pack de style iOS sous licence libre (Ionicons ou Phosphor).

## Décorations et cadres, 2e passe (30 déc., soir) — À VALIDER
- [ ] **Décorations derrière le menu de gauche** : elles étaient dessinées en tout dernier, donc par-dessus le menu
  pendant que la carte en sortait. Dessinées maintenant juste après les cartes (sous le menu et le bandeau du haut),
  dans tous les écrans, et en fondu une fois la carte à sa place. Vérifié image par image sur la Xiaomi (accueil).
- [ ] **Nouveaux dessins de Noël et du Nouvel An** (illustrations faites pour l'appli, `tools/deco` → `assets/deco`,
  à la place des emojis).
- [ ] **Autres fêtes**, selon la date : Épiphanie (du 6 janvier au dimanche de la galette, ou l'inverse), Nouvel An
  lunaire (veille + 2 jours ; dates connues jusqu'en 2040), carnaval (dimanche au Mardi gras), Saint-Valentin (12-14
  février), Saint-Patrick (16-17 mars), poisson d'avril, Pâques (dimanche et lundi), 1er mai, Fête de la musique,
  14 Juillet (13-14), Halloween (31 octobre). Noël 1er-25 déc., Nouvel An 31 déc.-1er janv.
- [ ] **Cadre par côté** : chaque côté uni ou en dégradé (« Par côté », puis OK sur le côté).
- [ ] **42 dégradés prêts** dans une galerie, dont 12 verts (barre de lecture et cadre).

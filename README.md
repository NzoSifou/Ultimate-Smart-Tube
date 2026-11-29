# Ultimate Tube

Un client YouTube pour Android TV, **rapide et fidèle à l'appli YouTube TV**, avec son serveur à installer sur le
réseau local (home lab). Le projet se divise en trois parties :

| Partie | Rôle | Où ça tourne | Documentation |
| --- | --- | --- | --- |
| **Ultimate Smart Tube** | L'appli TV : interface, lecteur vidéo, Shorts, comptes | Android TV (Android 10 ou plus) | [ultimate-smart-tube/README.md](ultimate-smart-tube/README.md) |
| **Ultimate Agent Tube** | Le serveur : parle à YouTube pour les TV (pages, lecture, comptes, historique, SponsorBlock…) | Serveur du réseau local (Docker / Pelican) | [ultimate-agent-tube/README.md](ultimate-agent-tube/README.md) |
| **Ultimate Firefox Tube** | Un Firefox temporaire affiché dans une page web, pour lier la session YouTube d'un compte au serveur | Serveur du réseau local (Docker / Pelican), facultatif | [ultimate-firefox/README.md](ultimate-firefox/README.md) |

## Comment les parties s'articulent

```
Ultimate Smart Tube (TV)  ── pages, comptes, réglages ──►  Ultimate Agent Tube (serveur)  ──►  YouTube, SponsorBlock, DeArrow…
          │                                                          ▲
          └── flux vidéo, directement depuis YouTube                 │ session web du compte
                                                                     │
                                  Ultimate Firefox Tube  ◄──  ordinateur ou téléphone (page de liaison)
```

- **La TV ne parle qu'au serveur** pour tout ce qui est page, recherche, compte et préférences. Elle lit
  ensuite les flux vidéo directement chez YouTube, et le serveur peut aussi en précharger certains.
- **Le serveur** fait le travail lourd : connexion des comptes Google, pages de l'appli YouTube TV, fil
  d'abonnements, historique, SponsorBlock, DeArrow, Return YouTube Dislike, miniatures préparées d'avance et
  mises à jour de l'appli TV. Il sert aussi le dernier APK, et les TV proposent la mise à jour d'elles-mêmes.
- **Firefox Tube** ne sert qu'au moment de lier l'historique YouTube d'un compte : la personne se connecte à
  Google dans un Firefox privé affiché dans une page web. Dès que c'est fait, la session est envoyée au serveur
  et ce Firefox est fermé. Au repos, il ne tourne presque rien.

## Installation rapide

1. Installer le serveur **Ultimate Agent Tube** sur le réseau local : voir
   [ultimate-agent-tube/README.md](ultimate-agent-tube/README.md).
2. Installer l'appli **Ultimate Smart Tube** sur la TV, par exemple avec Downloader et le code **9680117** :
   voir [ultimate-smart-tube/README.md](ultimate-smart-tube/README.md).
3. Facultatif : installer **Ultimate Firefox Tube** pour lier l'historique YouTube plus simplement : voir
   [ultimate-firefox/README.md](ultimate-firefox/README.md).

## Dernière version

- Releases : <https://github.com/NzoSifou/Ultimate-Smart-Tube/releases>
- Lien permanent vers le dernier APK :
  <https://github.com/NzoSifou/Ultimate-Smart-Tube/releases/latest/download/UltimateSmartTube.apk>

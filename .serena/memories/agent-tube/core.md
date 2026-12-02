# ultimate-agent-tube (ut-agent)
- Lancé depuis la racine du dépôt (lit `secrets/`, `data/`, `dist/`), port 47820.
- `main.rs` : routeur `/v1/*`. `yt.rs` : session visiteur, requête `player` (client VISIONOS), formats, miniatures (cache + préparation d'avance). `home.rs` : pages InnerTube -> texte. `history.rs` : session web par compte, historique (client WEB). `pot.rs` : jetons PO via générateur bgutil (`pot_url`). `admin.rs` : droits/réglages serveur. `link.rs` : page de liaison + pont Firefox.
- Les TV ne voient jamais cookies ni jetons : tout reste côté serveur.

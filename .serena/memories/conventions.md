# Conventions
- Commentaires `//!` / `///` en français, denses ; pas de nouvelle crate sans nécessité.
- Perf > lisibilité acceptée (code compact, une ligne longue OK).
- smart-tube : état UI dans `St` (ui.rs) ; `ui_yt.rs` est un module enfant (`impl St`) qui accède à l'état directement. Événements des fils via `send(Ev::…)`, traités dans la boucle de `run`. Coordonnées en px 1920×1080 relevées sur l'appli YouTube TV (copie au pixel près).
- Réglages TV : `SETTINGS`/`PREF_DEF` dans ui_yt.rs ; lecture `self.pref(k)`.
- ut-agent : réglages serveur dans `data/server.txt` via `admin::get(k)` (vide = désactivé) ; réponses texte `préfixe\tchamps…`, erreur `e message`.
- Modifs groupées : scripts Python (assert count == 1 puis replace) plutôt que sed pour les blocs multi-lignes.

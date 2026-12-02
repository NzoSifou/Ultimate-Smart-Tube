# Commandes (Windows, Git Bash)
- Vérifier l'appli : `cd ultimate-smart-tube && cargo check` (cible armv7 par défaut via .cargo/config.toml).
- APK de test : `ultimate-smart-tube/build.sh` -> `build/ut.apk` ; `adb install -r build/ut.apk`.
- Publier pour les TV (dev, ARM 32) : `build.sh publish` (lit puis vide NOTES.md, écrit `dist/`), puis commit + push + redémarrage du serveur.
- Release officielle : `build.sh release` (version de `VERSION`, APK universel 4 ABI, release GitHub avec `UltimateSmartTube.apk`) — seulement sur demande explicite de l'utilisateur.
- Serveur : `cargo check -p ut-agent` depuis la racine. Ne jamais lancer le serveur en local : il tourne dans un conteneur Pelican (git pull + cargo run au redémarrage).
- adb avec chemins distants sous Git Bash : préfixer `MSYS_NO_PATHCONV=1`.
- Avant commit : `git checkout -- Cargo.lock` (le lock racine est résolu par le serveur ; le pousser peut bloquer son git pull).

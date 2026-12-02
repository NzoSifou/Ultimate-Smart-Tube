# ultimate-tube — carte du dépôt
- Monorepo, 3 parties (README.md racine) :
  - `ultimate-smart-tube/` : appli Android TV (Rust cdylib + petite couche Java). Détails : `mem:smart-tube/core`.
  - `ultimate-agent-tube/` : serveur HTTP Rust (crate `ut-agent`) entre les TV et YouTube. Détails : `mem:agent-tube/core`.
  - `ultimate-firefox/` : conteneur Docker (Firefox ESR + noVNC + controller.py) pour lier la session YouTube d'un compte ; Python/bash, pas de Rust.
- Racine : `Cargo.toml` = workspace avec SEULEMENT ut-agent (smart-tube exclu, se compile via son build.sh) ; `dist/` = APK servi aux TV ; `deploy/` = mDNS + nginx ; `A_FAIRE.md` = liste de travail/validation (à tenir à jour).
- Jamais dans git : `secrets/`, `data/`, `ref/`.
- Langue du projet : français (commentaires, journaux, textes UI, commits).
- Stack et versions : `mem:tech_stack` ; commandes : `mem:suggested_commands` ; style : `mem:conventions` ; fin de tâche : `mem:task_completion`.

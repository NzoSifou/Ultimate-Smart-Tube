# Prompt : jetons PO (bgutil) dans Ultimate Agent Tube

> À donner tel quel à l'IA locale (Devstral Small 2 24B), ouverte à la racine du dépôt `ultimate-tube`.
> Le travail est découpé en petites étapes vérifiables : fais-les faire **une par une**, en vérifiant chaque étape
> avant de passer à la suivante.

---

## Contexte

Tu travailles sur **Ultimate Agent Tube** (`ultimate-agent-tube/`), un serveur HTTP en Rust (édition 2024, crates
`ureq` 3, `serde_json`), qui sert d'intermédiaire entre des TV Android et YouTube. Les TV ne parlent qu'à ce
serveur. Le serveur fait les requêtes InnerTube à YouTube et renvoie aux TV les adresses des flux vidéo et audio
(`googlevideo.com`).

### Problème à résoudre

Depuis fin 2026, YouTube exige des **jetons PO** (*Proof of Origin*). Sans eux :
1. les adresses des flux renvoient des **erreurs 403**, ou seulement la première minute de la vidéo ;
2. le lecteur WEB connecté utilisé pour l'**historique** ne renvoie parfois pas les adresses de suivi
   (`playbackTracking`), et l'historique n'est donc pas enregistré.

### Solution retenue

On **ne génère pas** les jetons nous-mêmes. On utilise le générateur open source maintenu
**bgutil-ytdlp-pot-provider** (GitHub : `Brainicism/bgutil-ytdlp-pot-provider`). Il tourne à part, dans un
conteneur Docker, en **mode serveur HTTP** (port 4416 par défaut). L'agent l'appelle en HTTP local, garde les
jetons en cache et les ajoute à ses requêtes. **Rien ne change côté TV.**

## Règles à respecter

- **Ne modifie que** `ultimate-agent-tube/src/` (et `README.md` de ce dossier à la fin). Ne touche **jamais**
  à `ultimate-smart-tube/` (l'appli TV) ni à `ultimate-firefox/`.
- Garde le style du code existant : commentaires **en français**, fonctions courtes, pas de nouvelle crate
  (tout se fait avec `ureq`, `serde_json` et `std`).
- La fonction doit être **désactivée par défaut**. Si le générateur n'est pas configuré ou ne répond pas, le
  serveur doit fonctionner **exactement comme avant** (aucune erreur bloquante, seulement un message dans la
  console).
- Après chaque étape : `cargo check -p ut-agent` depuis la racine du dépôt doit passer sans erreur.
- **Ne lance pas** le serveur sur la machine locale. Il tourne sur le serveur du réseau local (conteneur
  Pelican, mis à jour par `git pull` au redémarrage). Les tests en conditions réelles se font là-bas.
- Ne mets **aucun secret** dans le code ni dans Git.

## Ce qu'il faut savoir sur le code existant

### Requêtes HTTP

Toutes passent par `crate::yt::agent()` (un `ureq::Agent` partagé). Exemple de style à imiter, tiré du
code :

```rust
let mut r = agent()
    .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
    .header("Content-Type", "application/json")
    .send(body.to_string())
    .map_err(|e| e.to_string())?;
let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
let v: serde_json::Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
```

### Lecture : `ultimate-agent-tube/src/yt.rs`

- `fn visitor(force: bool) -> Result<(String, String), String>` renvoie `(cookie, visitorData)` de la session
  visiteur, recréée toutes les 4 h. Le `visitorData` est l'identité à laquelle lier le jeton des flux.
- `fn player_req(id, cookie, vd)` fait la requête `player` (client `VISIONOS`, en-tête `X-Goog-Visitor-Id: vd`).
- `fn parse(v: &Value) -> Result<Player, String>` lit la réponse. Chaque format (`Fmt`) a un champ `url`,
  l'adresse `googlevideo.com` du flux.
- `pub fn player(id) -> Result<(Player, bool), String>` garde un cache des `Player`.
- `pub fn forget(id)` vide ce cache quand la TV signale des 403.
- `ultimate-agent-tube/src/main.rs`, fonction `play` (route `/v1/play`), choisit les formats avec
  `yt::pick` et renvoie `v.url` et `a.url` à la TV.

### Historique : `ultimate-agent-tube/src/history.rs`

- `fn innertube(ep: &str, c: &str, body: Value) -> Result<Value, String>` fait les requêtes InnerTube avec
  le client `WEB` et la session web du compte (cookies `c`, en-tête `Authorization: SAPISIDHASH …`).
- `pub fn report(...)` appelle `innertube("player", &c, json!({...}))` puis lit
  `p["playbackTracking"]["videostatsPlaybackUrl"]["baseUrl"]`. C'est cette requête qui a besoin d'un jeton
  PO lié au **compte**.
- `fn web_cfg(c: &str) -> Result<WebCfg, String>` télécharge `https://www.youtube.com/` avec les cookies du
  compte, et en extrait `XSRF_TOKEN`, `ID_TOKEN`, `VISITOR_DATA` et `INNERTUBE_CLIENT_VERSION` avec
  `get("NOM")`.
  - Le **`DATASYNC_ID`** (identifiant du compte connecté) se trouve sur la même page. Le jeton d'un compte
    connecté est lié à la **première partie** de `DATASYNC_ID`, avant `||`.

### Réglages du serveur : `ultimate-agent-tube/src/admin.rs`

- `pub fn get(k: &str) -> String` lit `data/server.txt` (lignes `clé = valeur`). Une clé absente renvoie
  `""` si elle n'est pas dans la liste `OPTS`.
- Utilise une nouvelle clé **`pot_url`** (ex. `http://192.168.1.124:4416`). Si elle est vide, la fonction est
  désactivée.

## Le générateur bgutil (à vérifier avant de coder)

> Les noms exacts des champs ont changé selon les versions. **Avant d'écrire le code**, lis le README du dépôt
> `Brainicism/bgutil-ytdlp-pot-provider` (section « server ») pour la version installée. Teste aussi à la main
> avec `curl` (étape 0). Adapte ensuite le code à ce que tu observes **réellement**.

- Image Docker : `brainicism/bgutil-ytdlp-pot-provider`, port **4416**.
- Vérification : `GET /ping`.
- Génération : `POST /get_pot` avec un corps JSON. Selon la version, le champ qui donne l'identité s'appelle
  `content_binding`, ou `visitor_data` et `data_sync_id`. La réponse contient le jeton (`po_token`) et souvent
  son heure d'expiration.
- Liaison du jeton selon l'usage :
  - **flux vidéo et audio d'un visiteur (non connecté)** : lié au `visitorData` ;
  - **compte connecté** : lié au `dataSyncId` (première partie de `DATASYNC_ID`) ;
  - **requête `player`** : selon la documentation de yt-dlp (*PO Token Guide*), parfois liée à l'id de la
    vidéo. Vérifie ce qu'indique la version installée.

## Étapes

### Étape 0 : vérifier le générateur (sans code)

Sur le serveur du réseau local :

```bash
docker run -d --name bgutil --restart unless-stopped -p 4416:4416 brainicism/bgutil-ytdlp-pot-provider
curl -s http://127.0.0.1:4416/ping
curl -s -X POST http://127.0.0.1:4416/get_pot -H 'Content-Type: application/json' -d '{"content_binding":"TEST"}'
```

Note **le format exact** du corps attendu et de la réponse. S'il diffère de l'exemple, suis le README.

### Étape 1 : module `pot.rs` (client du générateur et cache)

Crée `ultimate-agent-tube/src/pot.rs` et déclare-le dans `main.rs` (`mod pot;`, à côté des autres `mod`). Il
contient :

1. `fn base() -> Option<String>` : `admin::get("pot_url")`, sans le `/` final ; `None` si vide.
2. Un cache global : `static CACHE: Mutex<Option<HashMap<String, (String, Instant)>>>`, qui associe
   l'identité liée à `(jeton, heure d'expiration)`.
3. `pub fn token(binding: &str) -> Option<String>` :
   - renvoie le jeton du cache s'il expire dans **plus de 10 minutes** ;
   - sinon, `POST {base}/get_pot` avec le corps observé à l'étape 0, avec un délai maximal de 15 s (voir
     comment les autres modules règlent les délais, ou utilise `ureq` avec `.config().timeout_global(...)`) ;
   - lit le jeton dans la réponse. Expiration : celle de la réponse si elle existe, sinon **6 heures**.
     Range-le dans le cache ;
   - en cas d'erreur : `println!("jeton PO : {e}")` et renvoie `None`. **Jamais de panique.**
4. `pub fn drop_token(binding: &str)` : retire l'entrée du cache, pour forcer un nouveau jeton après un 403.

Écris un commentaire `//!` en tête du module pour expliquer son rôle.

### Étape 2 : jeton des flux (lecture visiteur), dans `yt.rs`

1. Dans `player()`, après `parse(...)` réussi, si `crate::pot::token(&vd)` renvoie `Some(t)`, ajoute à
   **chaque** `Fmt.url` :
   - le paramètre `&pot=<t>` si l'adresse contient déjà `?`, sinon `?pot=<t>` ;
   - avec la valeur encodée pour une URL (les jetons contiennent `-` et `_`, parfois `=`).
2. Attention : `visitor()` renvoie `(cookie, vd)`. Récupère bien le `vd` **utilisé pour cette requête** (y
   compris quand la session visiteur est recréée après `LOGIN_REQUIRED`).
3. Dans `forget(id)` (appelée après des 403), appelle aussi `crate::pot::drop_token(&vd)` pour le `vd`
   courant, afin d'obtenir un jeton neuf.
4. **Test sur le serveur** : redémarre le conteneur, lis une longue vidéo (plus de 10 min) jusqu'au bout,
   saute plusieurs fois dans la vidéo. Il ne doit plus y avoir de 403 ni d'arrêt à la première minute dans
   les journaux de la TV (`adb logcat | grep " ut "`).
5. **Si les 403 persistent** avec le client `VISIONOS`, essaie d'ajouter aussi le jeton à la requête
   `player` :
   ```rust
   body["serviceIntegrityDimensions"] = json!({"poToken": t});
   ```
   Si ça ne suffit toujours pas, cherche dans le *PO Token Guide* de yt-dlp quel client accepte le jeton des
   flux et utilise ce client dans `player_req`. Note bien ce qui marche dans un commentaire.

### Étape 3 : jeton du compte connecté (historique), dans `history.rs`

1. Ajoute un champ `dsid: String` à `WebCfg`. Remplis-le dans `web_cfg()` avec `get("DATASYNC_ID")`, coupé
   au premier `||` (`split("||").next()`).
2. Dans `report()`, avant l'appel `innertube("player", ...)` :
   - récupère `let w = web_cfg(&c)?;`. Elle est déjà appelée plus bas : déplace l'appel plus haut, ne fais pas
     deux appels ;
   - si `crate::pot::token(&w.dsid)` renvoie `Some(t)`, ajoute au corps JSON de la requête `player` :
     ```rust
     "serviceIntegrityDimensions": {"poToken": t}
     ```
3. Si la réponse n'a pas de `playbackTracking` alors que le jeton était présent, appelle
   `crate::pot::drop_token(&w.dsid)` pour que le prochain essai prenne un jeton neuf.
4. **Test** : regarde une vidéo sur la TV avec un compte dont la session web est liée. Elle doit apparaître
   dans l'historique de youtube.com.

### Étape 4 : état visible et documentation

1. Dans `admin.rs`, sur la page d'état du serveur (là où l'état de Home Assistant est affiché, cherche
   `"Non configuré (ha_url"`), ajoute une ligne « Jetons PO » : « Non configuré (pot_url dans
   data/server.txt) », ou l'adresse du générateur et le nombre de jetons en cache.
2. Dans `ultimate-agent-tube/README.md`, ajoute une section « Jetons PO (facultatif) » :
   - comment lancer le conteneur bgutil ;
   - la clé `pot_url` à mettre dans `data/server.txt` ;
   - ce que ça corrige (403, historique).

## Critères de réussite

- `cargo check -p ut-agent` passe, sans nouvel avertissement.
- Sans `pot_url`, le serveur se comporte exactement comme avant.
- Avec `pot_url` et le générateur lancé :
  - les journaux du serveur montrent des jetons obtenus puis réutilisés depuis le cache, pas un appel par vidéo ;
  - plus de 403 en lecture longue ;
  - l'historique s'enregistre pour un compte lié.
- Générateur arrêté : la lecture continue comme avant, et un simple message « jeton PO : … » apparaît dans la
  console.

## Si tu bloques

- **Format du générateur** : relis son README pour la version installée et teste avec `curl`. N'invente pas
  de champ.
- **Clients qui demandent un jeton** : la référence est le *PO Token Guide* du wiki de yt-dlp (GitHub
  `yt-dlp/yt-dlp`, wiki).
- Fais des changements **petits**, un fichier à la fois, et vérifie `cargo check` à chaque fois.

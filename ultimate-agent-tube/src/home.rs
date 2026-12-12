//! Accueil recommandé (comme l'appli YouTube TV) : InnerTube `browse` client TVHTML5 avec le jeton OAuth du compte.
//! La réponse est parcourue de façon générique : chaque `shelfRenderer` devient une rangée, chaque `tileRenderer` vidéo une carte.
use crate::acct::{self, Acct};
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Version de repli ; la vraie est lue sur la page YouTube TV (une fois par jour), comme l'appli au démarrage.
const TV_VER0: &str = "7.20261113.09.00";
static TV_VER: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn tv_ver() -> String {
    if let Some((v, t)) = TV_VER.lock().unwrap().as_ref() {
        if t.elapsed() < Duration::from_secs(24 * 3600) {
            return v.clone();
        }
    }
    let v = agent()
        .get("https://www.youtube.com/tv")
        .header("User-Agent", TV_UA)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().with_config().limit(4 << 20).read_to_string().ok())
        .and_then(|s| s.split("\"INNERTUBE_CLIENT_VERSION\":\"").nth(1).and_then(|x| x.split('"').next()).map(str::to_owned))
        .filter(|v| v.starts_with("7.") && v.len() < 24);
    let v = match v {
        Some(v) => {
            println!("client YouTube TV : version {v}");
            v
        }
        None => TV_VER0.to_owned(),
    };
    *TV_VER.lock().unwrap() = Some((v.clone(), Instant::now()));
    v
}
const TV_UA: &str = "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/25.lts.30.1034943-gold (unlike Gecko), Unknown_TV_Unknown_0/Unknown (Unknown, Unknown)";

#[derive(Clone)]
pub struct Tile {
    pub id: String,
    pub title: String,
    pub ch: String,
    pub meta: String,
    pub dur: String,
    pub live: bool,
    pub short: bool,
    /// part déjà regardée (%), miniature (playlist : vidéo de couverture ; tuile : couleurs du dégradé)
    pub pct: u8,
    pub th: String,
    /// position de reprise donnée par YouTube (s)
    pub start: u32,
    /// badges de la carte (« 4K », « Nouveau »…), séparés par des virgules
    pub badges: String,
}

#[derive(Clone)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<Tile>,
    /// jeton de la suite de la rangée (accueil : défilement sans fin vers la droite)
    pub more: String,
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Arc<Vec<Shelf>>)>>> = Mutex::new(None);
/// Message de l'accueil quand YouTube n'y propose aucune vidéo (compte neuf) : (titre, texte).
static NUDGE: Mutex<Option<HashMap<String, Option<(String, String)>>>> = Mutex::new(None);

/// Message de YouTube pour un accueil vide (compte neuf), s'il y en a un.
pub fn nudge(acct: &str) -> Option<(String, String)> {
    NUDGE.lock().unwrap().as_ref().and_then(|m| m.get(acct).cloned()).flatten()
}

fn text(v: &Value) -> String {
    if let Some(s) = v["simpleText"].as_str() {
        return s.to_owned();
    }
    v["runs"].as_array().map(|r| r.iter().filter_map(|x| x["text"].as_str()).collect::<String>()).unwrap_or_default()
}

fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        _ => None,
    }
}

/// Encodage pour l'adresse (paramètres d'onglet passés dans l'identifiant d'une page).
fn pct_enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn tile(t: &Value) -> Option<Tile> {
    let oc = &t["onSelectCommand"];
    let hd = &t["header"]["tileHeaderRenderer"];
    let pct = find(&hd["thumbnailOverlays"], "percentDurationWatched").and_then(|p| p.as_u64()).unwrap_or(0).min(100) as u8;
    // Films et séries TV : contenus payants, pas affichés dans cette appli
    if oc["browseEndpoint"]["browseId"].as_str() == Some("FEstorefront") {
        return None;
    }
    if let Some(b) = oc["browseEndpoint"]["browseId"].as_str().filter(|b| b.starts_with("FE")) {
        // tuile « trou de ver » (Historique, À regarder plus tard…) : dégradé CSS « #7B3EDB 0%, #36008C 100% »
        let g = hd["backgroundGradient"].as_str().unwrap_or("");
        let cols: Vec<&str> = g.split('#').skip(1).filter_map(|c| c.get(..6)).collect();
        let title = find(&hd["thumbnailOverlays"], "title").map(text).unwrap_or_default();
        // onglet précisé par « params » (FEmy_youtube : À regarder plus tard, Vos vidéos…) : « id~params~titre »
        let id = match oc["browseEndpoint"]["params"].as_str().filter(|p| !p.is_empty()) {
            Some(p) => format!("{b}~{}~{}", pct_enc(&crate::pct(p)), pct_enc(&title)),
            None => b.to_owned(),
        };
        return Some(Tile { id, title, ch: String::new(), meta: String::new(), dur: String::new(), live: false, short: false, pct: 0, th: cols.join(" "), start: 0, badges: String::new() });
    }
    if let Some(b) = oc["browseEndpoint"]["browseId"].as_str().filter(|b| b.starts_with("VL")) {
        // playlist : couverture = première vidéo, badge « 1 288 vidéos »
        let md = &t["metadata"]["tileMetadataRenderer"];
        let lines: Vec<String> = md["lines"].as_array().into_iter().flatten().map(|l| l["lineRenderer"]["items"].as_array().into_iter().flatten().map(|i| text(&i["lineItemRenderer"]["text"])).filter(|s| !s.trim().is_empty() && s.trim() != "•").collect::<Vec<_>>().join(" • ")).filter(|s| !s.is_empty()).collect();
        // couverture : la première vidéo, sinon l'image propre de la playlist (séries d'une chaîne : « Shows »),
        // la plus grande, demandée par son adresse
        let cover = find(&hd["thumbnail"], "url").and_then(|u| u.as_str()).and_then(|u| u.split("/vi/").nth(1)).and_then(|r| r.get(..11)).map(str::to_owned).unwrap_or_else(|| {
            hd["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|x| x["url"].as_str()).map(|u| if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() }).unwrap_or_default()
        });
        let count = find(&hd["thumbnailOverlays"], "thumbnailOverlayTimeStatusRenderer").map(|o| text(&o["text"])).unwrap_or_default();
        // carte carrée (appli TV : TILE_STYLE_YTLR_SQUARE) : image carrée de la playlist
        let square = t["style"].as_str() == Some("TILE_STYLE_YTLR_SQUARE");
        let big = || hd["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|x| x["url"].as_str()).map(|u| if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() }).unwrap_or_default();
        // mix de YouTube Music : son image (« Mix Récent »…), pas la première vidéo
        let mixart = hd["thumbnail"].to_string().contains("music.youtube.com/image/mixart");
        let cover = if square || mixart { big() } else { cover };
        return Some(Tile { id: b.to_owned(), title: text(&md["title"]), ch: lines.first().cloned().unwrap_or_default(), meta: lines.get(1..).map(|l| l.join(" • ")).unwrap_or_default(), dur: count, live: false, short: false, pct: 0, th: cover, start: 0, badges: if square { "SQUARE".into() } else { String::new() } });
    }
    // carte verticale seulement pour le style « Shorts » (ailleurs l'appli TV les montre en 16:9)
    let short = t["style"].as_str() == Some("TILE_STYLE_YTLR_SHORTS");
    let chan = oc["browseEndpoint"]["browseId"].as_str().filter(|b| b.len() == 24 && b.starts_with("UC"));
    if let (Some(ch), Some(p)) = (chan, oc["browseEndpoint"]["params"].as_str()) {
        if t["style"].as_str() == Some("TILE_STYLE_YTLR_WORMHOLE_RECTANGULAR") {
            // onglet de la chaîne (petite carte « Vidéos » / « Playlists ») : th = params, badges = icône
            let ov = find(&t["header"], "tileMetadataRenderer");
            let title = ov.map(|m| text(&m["title"])).unwrap_or_default();
            let icon = ov.and_then(|m| find(m, "iconType")).and_then(|x| x.as_str()).unwrap_or("").to_owned();
            return Some(Tile { id: ch.to_owned(), title, ch: String::new(), meta: String::new(), dur: String::new(), live: false, short: false, pct: 0, th: p.to_owned(), start: 0, badges: icon });
        }
    }
    let id = oc["watchEndpoint"]["videoId"].as_str().or(oc["reelWatchEndpoint"]["videoId"].as_str()).or(chan)?.to_owned();
    let md = &t["metadata"]["tileMetadataRenderer"];
    let mut lines: Vec<String> = md["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            l["lineRenderer"]["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|i| text(&i["lineItemRenderer"]["text"]))
                .filter(|s| !s.trim().is_empty() && s.trim() != "•")
                .collect::<Vec<_>>()
                .join(" • ")
        })
        .filter(|s| !s.is_empty())
        .collect();
    let ch = if lines.is_empty() { String::new() } else { lines.remove(0) };
    let ov = find(&t["header"], "thumbnailOverlayTimeStatusRenderer");
    let dur = ov.map(|o| text(&o["text"])).unwrap_or_default();
    let live = ov.is_some_and(|o| o["style"].as_str() == Some("LIVE")) || dur.eq_ignore_ascii_case("live") || dur.eq_ignore_ascii_case("en direct");
    let start = oc["watchEndpoint"]["startTimeSeconds"].as_u64().unwrap_or(0) as u32;
    let badges = md["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|l| l["lineRenderer"]["items"].as_array().into_iter().flatten())
        .filter_map(|i| i["lineItemRenderer"]["badge"]["metadataBadgeRenderer"]["label"].as_str())
        .collect::<Vec<_>>()
        .join(",");
    // Short : badge en haut à gauche de la miniature (« Nouveauté »), à la place des badges de la ligne
    let badges = if short {
        find(&t["header"], "thumbnailOverlayBadgeViewModel")
            .filter(|b| b["position"].as_str().is_some_and(|p| p.ends_with("TOP_START")))
            .and_then(|b| b["thumbnailBadges"][0]["thumbnailBadgeViewModel"]["text"].as_str())
            .map(str::to_owned)
            .unwrap_or_default()
    } else {
        badges
    };
    note_menu(&id, t);
    // jeu (« Top des jeux en direct ») : jaquette verticale ; th = son adresse, badge « GAME »
    let mut th = String::new();
    let mut badges = badges;
    let big = || hd["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|x| x["url"].as_str()).map(|u| if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() }).unwrap_or_default();
    // titre musical (YouTube Music) : ♪ devant la durée
    let audio = find(&hd["thumbnailOverlays"], "thumbnailOverlayTimeStatusRenderer").is_some_and(|o| o["icon"]["iconType"].as_str() == Some("AUDIO"));
    if audio {
        badges = if badges.is_empty() { "AUDIO".into() } else { format!("{badges},AUDIO") };
    }
    // carte carrée (« Mix de titres », « Entendus dans des Shorts ») : pochette de l'album
    if t["style"].as_str() == Some("TILE_STYLE_YTLR_SQUARE") && !short {
        th = big();
        badges = if badges.is_empty() { "SQUARE".into() } else { format!("SQUARE,{badges}") };
    }
    // mix (playlist qui se lance directement) : feuillets empilés et « ((•)) Mix »
    if t["contentType"].as_str() == Some("TILE_CONTENT_TYPE_PLAYLIST") && oc["watchEndpoint"]["playlistId"].is_string() {
        badges = if badges.is_empty() { "MIX".into() } else { format!("MIX,{badges}") };
        if hd["thumbnail"].to_string().contains("music.youtube.com/image/mixart") {
            th = big();
        }
    }
    // Short présenté en 16:9 (Actualités, Sport…) : image verticale sur fond uni et logo Shorts (appli TV)
    // (À regarder plus tard : le Short arrive comme une vidéo ; sa miniature est verticale, « oar… », ou plus haute
    // que large)
    let vert = hd["thumbnail"]["thumbnails"].as_array().into_iter().flatten().any(|x| {
        x["url"].as_str().is_some_and(|u| u.contains("/oar")) || x["height"].as_u64().unwrap_or(0) > x["width"].as_u64().unwrap_or(u64::MAX)
    });
    if !short && (oc["reelWatchEndpoint"]["videoId"].is_string() || vert) {
        badges = if badges.is_empty() { "REEL".into() } else { format!("REEL,{badges}") };
    }
    if chan.is_some() && t["style"].as_str() == Some("TILE_STYLE_YTLR_GAME") {
        if let Some(u) = hd["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|x| x["url"].as_str()) {
            let u = if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() };
            // jaquette verticale à la taille de la carte (213×297, en double pour l'écran 4K)
            th = if u.contains('=') { u } else { format!("{u}=w426-h594-c") };
            badges = "GAME".into();
        }
    }
    let t = Tile { id, title: text(&md["title"]), ch, meta: lines.join(" • "), dur, live, short, pct, th, start, badges };
    // jeux vus (Jeux vidéo, chaînes de jeux) : retrouvés par la recherche de la rubrique Jeux vidéo
    if t.badges == "GAME" && !t.title.is_empty() {
        GAMES.lock().unwrap().get_or_insert_default().insert(norm(&t.title), t.clone());
    }
    Some(t)
}

/// Carte au nouveau format (`lockupViewModel`, résultats de recherche) : vidéo, Short ou chaîne.
fn lockup(l: &Value) -> Option<Tile> {
    let id = l["contentId"].as_str()?.to_owned();
    let ty = l["contentType"].as_str().unwrap_or("");
    if !matches!(ty, "LOCKUP_CONTENT_TYPE_VIDEO" | "LOCKUP_CONTENT_TYPE_SHORT" | "LOCKUP_CONTENT_TYPE_CHANNEL") {
        return None;
    }
    let md = &l["metadata"]["lockupMetadataViewModel"];
    let rows: Vec<String> = md["metadata"]["contentMetadataViewModel"]["metadataRows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| r["metadataParts"].as_array().into_iter().flatten().filter_map(|p| p["text"]["content"].as_str()).collect::<Vec<_>>().join(" • "))
        .filter(|s| !s.is_empty())
        .collect();
    let badge = find(&l["contentImage"], "thumbnailBadgeViewModel");
    let dur = badge.and_then(|b| b["text"].as_str()).unwrap_or("").to_owned();
    let live = badge.is_some_and(|b| b["badgeStyle"].as_str().unwrap_or("").contains("LIVE"));
    let wide = l["styling"]["contentImageAspectRatio"].as_str() == Some("LOCKUP_CONTENT_IMAGE_ASPECT_RATIO_WIDESCREEN");
    Some(Tile {
        id,
        title: md["title"]["content"].as_str().unwrap_or("").to_owned(),
        ch: rows.first().cloned().unwrap_or_default(),
        meta: rows.get(1..).map(|r| r.join(" • ")).unwrap_or_default(),
        dur,
        live,
        short: ty == "LOCKUP_CONTENT_TYPE_SHORT" && !wide,
        pct: find(&l["contentImage"], "thumbnailOverlayProgressBarViewModel").and_then(|p| p["startPercent"].as_u64()).unwrap_or(0).min(100) as u8,
        th: String::new(),
        start: find(l, "startTimeSeconds").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        badges: md["metadata"]["contentMetadataViewModel"]["metadataRows"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|r| r["badges"].as_array().into_iter().flatten())
            .filter_map(|b| b["badgeViewModel"]["badgeText"].as_str())
            .collect::<Vec<_>>()
            .join(","),
    })
}

// ---------- menus d'options des cartes (appui long), gardés côté serveur ----------

thread_local! {
    static SCRATCH: std::cell::RefCell<Vec<(String, Vec<(String, Value)>)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// compte -> vidéo -> (libellé, action YouTube)
static MENUS: Mutex<Option<HashMap<String, HashMap<String, Vec<(String, Value)>>>>> = Mutex::new(None);

/// Menu d'une carte (sans « Lire »), mis de côté jusqu'à `save_menus`.
fn note_menu(id: &str, t: &Value) {
    // nouveau format : l'appui long ouvre un panneau (get_panel) ; on garde ses params, lus à l'ouverture du menu
    if let Some(p) = t["onLongPressCommand"]["showEngagementPanelEndpoint"]["globalConfiguration"]["params"].as_str() {
        SCRATCH.with(|s| s.borrow_mut().push((id.to_owned(), vec![("__panel__".to_owned(), json!({"params": p}))])));
        return;
    }
    let items: Vec<(String, Value)> = t["onLongPressCommand"]["showMenuCommand"]["menu"]["menuRenderer"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let (r, ep) = if let Some(r) = it.get("menuServiceItemRenderer") {
                (r, &r["serviceEndpoint"])
            } else {
                let r = it.get("menuNavigationItemRenderer")?;
                (r, &r["navigationEndpoint"])
            };
            if ep.get("watchEndpoint").is_some() {
                return None;
            }
            Some((text(&r["text"]), ep.clone()))
        })
        .collect();
    if !items.is_empty() {
        SCRATCH.with(|s| s.borrow_mut().push((id.to_owned(), items)));
    }
}

/// Range les menus vus par ce fil pour le compte.
fn save_menus(a: &Acct) {
    let v: Vec<_> = SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let mut g = MENUS.lock().unwrap();
    let m = g.get_or_insert_default().entry(a.id.clone()).or_default();
    if m.len() > 8000 {
        m.clear();
    }
    if !v.is_empty() {
        println!("menus « {} » : {} cartes", a.name, v.len());
    }
    // le menu de l'appli TV (panneau) passe avant l'ancien menu d'une autre page (abonnements…) pour la même vidéo
    let new_fmt = |x: &Vec<(String, Value)>| x.first().is_some_and(|i| i.0 == "__panel__") || x.iter().any(|i| i.1.get("watch").is_some());
    for (id, items) in v {
        if !new_fmt(&items) && m.get(&id).is_some_and(|old| new_fmt(old)) {
            continue;
        }
        m.insert(id, items);
    }
}

/// Menu d'une vidéo : « m indice TAB genre TAB libellé » (genre : fb avis, pe playlist, pl choix de playlist,
/// ch chaîne avec son id en 4e colonne). Sans menu connu : À regarder plus tard + Enregistrer dans une playlist.
pub fn menu(a: &Acct, id: &str) -> Result<String, String> {
    // panneau du nouveau format : demandé une fois, ses entrées remplacent la note
    let panel = MENUS.lock().unwrap().get_or_insert_default().get(&a.id).and_then(|m| m.get(id)).and_then(|v| v.first()).filter(|x| x.0 == "__panel__").map(|x| x.1["params"].as_str().unwrap_or("").to_owned());
    let mut head = String::new();
    if let Some(p) = panel {
        let tok = acct::token(a)?;
        let v = call("get_panel", &tok, json!({"context": ctx(), "panelId": "PAcontext_menu", "params": p.replace("%3D", "=")}))?;
        // en-tête du panneau (« Chaîne • @identifiant »), pas celui de la confirmation plus bas
        let h = &v["content"]["engagementPanelSectionListRenderer"]["header"]["overlayPanelHeaderRenderer"];
        let sub = text(&h["subtitle"]);
        if !sub.is_empty() {
            head = format!("H {}\n", clean(&sub));
        }
        let mut items: Vec<(String, Value)> = Vec::new();
        for it in find(&v, "listItems").and_then(|x| x.as_array()).into_iter().flatten() {
            let r = &it["listItemViewModel"];
            let label = r["title"]["content"].as_str().unwrap_or("").to_owned();
            let cmd = &r["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"];
            // action utile : lecture, playlist, chaîne, avis ; « Ne pas recommander » : confirmation avant l'avis
            let ep = if let Some(pop) = cmd.get("openPopupAction") {
                let fb = find(pop, "feedbackEndpoint").cloned().unwrap_or(Value::Null);
                let t = find(pop, "overlayPanelHeaderRenderer").map(|h| (text(&h["title"]), text(&h["subtitle"]))).unwrap_or_default();
                let t = if t.0.is_empty() { (label.clone(), find(pop, "subtitle").map(text).unwrap_or_default()) } else { t };
                json!({"confirm": {"feedbackEndpoint": fb, "title": t.0, "text": t.1}})
            } else if find(cmd, "watchEndpoint").is_some() {
                json!({"watch": true})
            } else if let Some(x) = find(cmd, "playlistEditEndpoint") {
                json!({"playlistEditEndpoint": x})
            } else if find(cmd, "openClientOverlayAction").is_some_and(|o| o["type"].as_str() == Some("CLIENT_OVERLAY_TYPE_ADD_TO_PLAYLIST")) {
                json!({"addToPlaylistEndpoint": {"videoId": id}})
            } else if let Some(x) = find(cmd, "browseEndpoint") {
                json!({"browseEndpoint": x})
            } else if let Some(x) = find(cmd, "feedbackEndpoint") {
                // annulation (« Vidéo masquée · Annuler ») : jeton rangé avec l'encart de l'appli TV, s'il est là
                match find(x, "token").and_then(|t| t.as_str()).and_then(|t| undo_near(&v, t)) {
                    Some(u) => json!({"feedbackEndpoint": x, "undoToken": u}),
                    None => json!({"feedbackEndpoint": x}),
                }
            } else {
                continue;
            };
            items.push((label, ep));
        }
        if !items.is_empty() {
            MENUS.lock().unwrap().get_or_insert_default().entry(a.id.clone()).or_default().insert(id.to_owned(), items);
        }
    }
    let mut g = MENUS.lock().unwrap();
    let m = g.get_or_insert_default().entry(a.id.clone()).or_default();
    let items = m.entry(id.to_owned()).or_insert_with(|| {
        vec![
            ("Enregistrer dans « À regarder plus tard »".to_owned(), json!({"playlistEditEndpoint": {"playlistId": "WL", "actions": [{"action": "ACTION_ADD_VIDEO", "addedVideoId": id}]}})),
            ("Enregistrer dans une playlist".to_owned(), json!({"addToPlaylistEndpoint": {"videoId": id}})),
        ]
    });
    let mut o = head;
    for (i, (label, ep)) in items.iter().enumerate() {
        let (kind, extra) = if ep.get("watch").is_some() {
            ("play", String::new())
        } else if let Some(c) = ep.get("confirm") {
            // confirmation : « titre \u{1} texte »
            ("fbc", format!("{}\u{1}{}", clean(c["title"].as_str().unwrap_or("")), clean(c["text"].as_str().unwrap_or(""))))
        } else if ep.get("feedbackEndpoint").is_some() {
            ("fb", String::new())
        } else if ep.get("playlistEditEndpoint").is_some() {
            ("pe", String::new())
        } else if ep.get("addToPlaylistEndpoint").is_some() {
            ("pl", String::new())
        } else if let Some(b) = ep["browseEndpoint"]["browseId"].as_str().filter(|b| b.starts_with("UC")) {
            ("ch", b.to_owned())
        } else {
            continue;
        };
        o.push_str(&format!("m {i}\t{kind}\t{}\t{extra}\n", clean(label)));
    }
    Ok(o)
}

/// Le plus petit objet qui contient la chaîne `tok` et un « undoToken » : ce jeton (encart d'annulation d'un avis).
fn undo_near(v: &Value, tok: &str) -> Option<String> {
    fn has(v: &Value, t: &str) -> bool {
        match v {
            Value::String(s) => s == t,
            Value::Object(m) => m.values().any(|x| has(x, t)),
            Value::Array(a) => a.iter().any(|x| has(x, t)),
            _ => false,
        }
    }
    let kids: Vec<&Value> = match v {
        Value::Object(m) => m.values().collect(),
        Value::Array(a) => a.iter().collect(),
        _ => return None,
    };
    kids.into_iter().find_map(|x| undo_near(x, tok)).or_else(|| if has(v, tok) { find(v, "undoToken").and_then(|u| u.as_str()).map(str::to_owned) } else { None })
}

/// Annule un avis donné par l'entrée `i` (« Masquer », « Pas intéressé »…) : jeton « undo » de son action, comme le
/// bouton « Annuler » de l'appli TV.
pub fn menu_undo(a: &Acct, id: &str, i: usize) -> Result<String, String> {
    let ep = {
        let g = MENUS.lock().unwrap();
        g.as_ref().and_then(|m| m.get(&a.id)).and_then(|m| m.get(id)).and_then(|v| v.get(i)).map(|x| x.1.clone()).ok_or("menu inconnu")?
    };
    let tok = acct::token(a)?;
    let Some(undo) = find(&ep, "undoToken").and_then(|x| x.as_str()) else {
        println!("menu {id} : pas de jeton d'annulation ({})", ep.to_string().chars().take(600).collect::<String>());
        return Err("YouTube ne propose pas d'annuler cet avis".into());
    };
    call("feedback", &tok, json!({"context": ctx(), "feedbackTokens": [undo], "isFeedbackTokenUnencrypted": false, "shouldMerge": false}))?;
    println!("menu {id} « {} » : avis {i} annulé", a.name);
    Ok("ok Annulé\n".into())
}

/// Exécute l'entrée `i` du menu (avis ou playlist) ; renvoie le message à afficher.
pub fn menu_do(a: &Acct, id: &str, i: usize) -> Result<String, String> {
    let ep = {
        let g = MENUS.lock().unwrap();
        g.as_ref().and_then(|m| m.get(&a.id)).and_then(|m| m.get(id)).and_then(|v| v.get(i)).map(|x| x.1.clone()).ok_or("menu inconnu")?
    };
    // « Ne pas recommander la chaîne » : avis envoyé après la confirmation sur la TV
    let ep = match ep.get("confirm") {
        Some(c) => json!({"feedbackEndpoint": c["feedbackEndpoint"]}),
        None => ep,
    };
    let tok = acct::token(a)?;
    let msg = if let Some(fb) = ep.get("feedbackEndpoint") {
        let t = fb["feedbackToken"].as_str().ok_or("avis sans jeton")?;
        let r = call("feedback", &tok, json!({"context": ctx(), "feedbackTokens": [t]}))?;
        // jeton d'annulation renvoyé avec la réponse : gardé pour le bouton « Annuler »
        if find(&ep, "undoToken").is_none() {
            match find(&r, "undoToken").and_then(|u| u.as_str()) {
                Some(u) => {
                    let mut g = MENUS.lock().unwrap();
                    if let Some(x) = g.get_or_insert_default().get_mut(&a.id).and_then(|m| m.get_mut(id)).and_then(|v| v.get_mut(i)) {
                        x.1["undoToken"] = json!(u);
                    }
                }
                None => println!("menu {id} : avis sans jeton d'annulation (réponse {})", r.to_string().chars().take(400).collect::<String>()),
            }
        }
        find(&fb["actions"], "title").map(text).filter(|s| !s.is_empty()).unwrap_or_else(|| "Merci, c'est noté".into())
    } else if let Some(pe) = ep.get("playlistEditEndpoint") {
        call("browse/edit_playlist", &tok, json!({"context": ctx(), "playlistId": pe["playlistId"], "actions": pe["actions"]}))?;
        if pe["playlistId"] == "WL" { "Enregistrée dans « À regarder plus tard »".into() } else { "Playlist mise à jour".into() }
    } else {
        return Err("action non prise en charge".into());
    };
    println!("menu {id} « {} » : {msg}", a.name);
    Ok(format!("ok {msg}\n"))
}

/// Playlists où enregistrer une vidéo : « p id TAB titre TAB contient(0/1) ».
pub fn playlists(a: &Acct, id: &str) -> Result<String, String> {
    let tok = acct::token(a)?;
    let v = call("playlist/get_add_to_playlist", &tok, json!({"context": ctx(), "videoIds": [id]}))?;
    let mut o = String::new();
    fn walk(v: &Value, o: &mut String) {
        match v {
            Value::Object(m) => {
                if let Some(p) = m.get("playlistAddToOptionRenderer") {
                    if let Some(pid) = p["playlistId"].as_str() {
                        // miniature de la playlist (appli TV : petite vignette 16:9 devant le nom)
                        let th = find(&p["thumbnail"], "url").and_then(|u| u.as_str()).unwrap_or("");
                        let th = if th.starts_with("//") { format!("https:{th}") } else { th.to_owned() };
                        o.push_str(&format!("p {pid}\t{}\t{}\t{}\n", clean(&text(&p["title"])), (p["containsSelectedVideos"].as_str() == Some("ALL")) as u8, clean(&th)));
                    }
                    return;
                }
                m.values().for_each(|x| walk(x, o));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, o)),
            _ => {}
        }
    }
    walk(&v, &mut o);
    if o.is_empty() {
        return Err("aucune playlist".into());
    }
    // vignettes : la liste « enregistrer dans » n'en donne pas ; l'API officielle donne celles des playlists du compte
    let th = pl_thumbs(&tok);
    let o = o
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let id = f[0].trim_start_matches("p ");
            let t = if f.len() >= 4 && !f[3].is_empty() { f[3].to_owned() } else { th.get(id).cloned().unwrap_or_default() };
            format!("{}\t{}\t{}\t{t}\n", f[0], f.get(1).unwrap_or(&""), f.get(2).unwrap_or(&"0"))
        })
        .collect();
    Ok(o)
}

/// Vignette 16:9 (320×180) de chaque playlist du compte, gardée 10 min.
fn pl_thumbs(tok: &str) -> HashMap<String, String> {
    static C: Mutex<Option<(Instant, String, HashMap<String, String>)>> = Mutex::new(None);
    if let Some((t, k, m)) = C.lock().unwrap().as_ref() {
        if k == tok && t.elapsed() < Duration::from_secs(600) {
            return m.clone();
        }
    }
    let mut m = HashMap::new();
    let mut page = String::new();
    for _ in 0..4 {
        let url = format!("https://www.googleapis.com/youtube/v3/playlists?part=snippet&mine=true&maxResults=50{page}");
        let Ok(v) = acct::api_get(&url, tok) else { break };
        for it in v["items"].as_array().into_iter().flatten() {
            let th = &it["snippet"]["thumbnails"];
            if let (Some(id), Some(u)) = (it["id"].as_str(), th["medium"]["url"].as_str().or(th["default"]["url"].as_str()).filter(|u| !u.contains("no_thumbnail"))) {
                m.insert(id.to_owned(), u.to_owned());
            }
        }
        match v["nextPageToken"].as_str() {
            Some(n) => page = format!("&pageToken={n}"),
            None => break,
        }
    }
    *C.lock().unwrap() = Some((Instant::now(), tok.to_owned(), m.clone()));
    m
}

/// Ajoute (on) ou retire une vidéo d'une playlist.
pub fn playlist_set(a: &Acct, id: &str, pl: &str, on: bool) -> Result<String, String> {
    if pl.is_empty() || pl.len() > 64 || !pl.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err("playlist invalide".into());
    }
    let tok = acct::token(a)?;
    let act = if on { json!({"action": "ACTION_ADD_VIDEO", "addedVideoId": id}) } else { json!({"action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID", "removedVideoId": id}) };
    call("browse/edit_playlist", &tok, json!({"context": ctx(), "playlistId": pl, "actions": [act]}))?;
    println!("playlist {pl} : {id} {} (« {} »)", if on { "ajoutée" } else { "retirée" }, a.name);
    Ok("ok\n".into())
}

/// Toutes les cartes vidéo sous `v`.
fn tiles(v: &Value, out: &mut Vec<Tile>) {
    match v {
        Value::Object(m) => {
            if let Some(t) = m.get("tileRenderer") {
                if let Some(t) = tile(t) {
                    out.push(t);
                }
                return;
            }
            if let Some(l) = m.get("lockupViewModel") {
                if let Some(t) = lockup(l) {
                    out.push(t);
                }
                return;
            }
            for x in m.values() {
                tiles(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| tiles(x, out)),
        _ => {}
    }
}

/// Jeton de suite où qu'il soit (« nextContinuationData », ou « continuationCommand » des réponses récentes).
fn any_cont(v: &Value) -> Option<String> {
    find(v, "nextContinuationData").and_then(|c| c["continuation"].as_str()).or_else(|| find(v, "continuationCommand").and_then(|c| c["token"].as_str())).map(str::to_owned)
}

fn next_cont(v: &Value) -> Option<String> {
    v["continuations"].as_array()?.iter().find_map(|c| c["nextContinuationData"]["continuation"].as_str()).map(str::to_owned)
}

/// Rangées d'une page : (rangées avec leur jeton de suite, jeton des rangées suivantes).
fn shelves(v: &Value) -> (Vec<(Shelf, Option<String>)>, Option<String>) {
    let mut out = Vec::new();
    fn walk(v: &Value, out: &mut Vec<(Shelf, Option<String>)>) {
        match v {
            Value::Object(m) => {
                // groupe de la recherche (« Amixem », « Publiées récemment ») : une rangée titrée
                if let Some(c) = m.get("clusterRenderer") {
                    let title = c["headerRenderer"]["buttonViewModel"]["title"].as_str().unwrap_or("").to_owned();
                    let mut items = Vec::new();
                    tiles(&c["items"], &mut items);
                    out.push((Shelf { title, items, more: String::new() }, None));
                    return;
                }
                if let Some(sh) = m.get("shelfRenderer") {
                    let mut title = find(&sh["headerRenderer"], "title").map(text).unwrap_or_default();
                    // sous-titre de la rangée (« Vidéos ajoutées ») : après \u{2}, affiché en dessous par la TV
                    let sub = find(&sh["headerRenderer"], "subtitle").map(text).unwrap_or_default();
                    if !sub.is_empty() && !title.is_empty() {
                        title = format!("{title}\u{2}{sub}");
                    }
                    // icône de la rangée (chaîne, jeu : « Minecraft », « Super Mario Maker 2 ») : \u{5}adresse\u{5} devant
                    if let Some(u) = find(&sh["headerRenderer"], "thumbnails").and_then(|t| t.as_array()).and_then(|a| a.last()).and_then(|x| x["url"].as_str()) {
                        if !title.is_empty() {
                            let u = if u.starts_with("//") { format!("https:{u}") } else { u.to_owned() };
                            title = format!("\u{5}{u}\u{5}{title}");
                        }
                    }
                    let mut items = Vec::new();
                    tiles(&sh["content"], &mut items);
                    let cont = find(&sh["content"], "horizontalListRenderer").and_then(next_cont).or_else(|| any_cont(&sh["content"]));
                    out.push((Shelf { title, items, more: String::new() }, cont));
                    return;
                }
                for x in m.values() {
                    walk(x, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    walk(v, &mut out);
    let sec = find(v, "sectionListRenderer").or_else(|| find(v, "sectionListContinuation")).and_then(next_cont);
    (out, sec)
}

/// Identité du compte Google d'un jeton d'accès (ajout d'un compte sans chaîne YouTube).
pub fn ids_with_token(at: &str) -> Result<crate::history::Ids, String> {
    call("account/accounts_list", at, json!({"context": ctx()})).map(|v| crate::history::ids_of(&v))
}

/// Identité du compte de la TV (e-mail du compte Google, @identifiant, chaînes), gardée 1 h.
pub fn account_ids(a: &Acct) -> Result<crate::history::Ids, String> {
    static C: Mutex<Option<HashMap<String, (Instant, crate::history::Ids)>>> = Mutex::new(None);
    if let Some((at, i)) = C.lock().unwrap().as_ref().and_then(|m| m.get(&a.id)).cloned() {
        if at.elapsed() < Duration::from_secs(3600) {
            return Ok(i);
        }
    }
    let tok = acct::token(a)?;
    let v = call("account/accounts_list", &tok, json!({"context": ctx()})).map_err(|e| {
        println!("compte {} : accounts_list refusé ({})", a.name, e.chars().take(200).collect::<String>());
        e
    })?;
    let i = crate::history::ids_of(&v);
    C.lock().unwrap().get_or_insert_default().insert(a.id.clone(), (Instant::now(), i.clone()));
    Ok(i)
}

/// Abonné à la chaîne `ch` ? Lu sur la page de la chaîne (client TV, même identité que la page Abonnements) :
/// l'API Data peut viser une autre chaîne du compte Google et répondre « non » à tort.
pub fn subscribed(tok: &str, ch: &str) -> Option<bool> {
    let v = browse(tok, json!({"context": ctx(), "browseId": ch})).ok()?;
    find(&v, "subscribeButtonRenderer")?["subscribed"].as_bool()
}

/// S'abonner / se désabonner par l'API interne (client TV), comme l'appli YouTube TV.
pub fn set_subscribed(tok: &str, ch: &str, on: bool) -> Result<(), String> {
    let ep = if on { "subscription/subscribe" } else { "subscription/unsubscribe" };
    let v = call(ep, tok, json!({"context": ctx(), "channelIds": [ch]}))?;
    if v.get("error").is_some() {
        return Err(format!("{ep} : {}", v["error"]["message"].as_str().unwrap_or("refusé")));
    }
    Ok(())
}

fn browse(tok: &str, body: Value) -> Result<Value, String> {
    call("browse", tok, body)
}

fn call(ep: &str, tok: &str, body: Value) -> Result<Value, String> {
    let rq = agent().post(&format!("https://www.youtube.com/youtubei/v1/{ep}?prettyPrint=false"));
    // invité : appel anonyme
    let rq = if tok.is_empty() { rq } else { rq.header("Authorization", &format!("Bearer {tok}")) };
    let mut r = rq
        .header("User-Agent", TV_UA)
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "7")
        .header("X-Youtube-Client-Version", &tv_ver())
        .header("Origin", "https://www.youtube.com")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    if st == 401 {
        // page réservée aux comptes (Historique, Playlists… demandés sans compte : profil invité)
        println!("{ep} 401 : connexion requise");
        return Err("Connectez-vous à un compte pour voir cette page".into());
    }
    if st != 200 {
        return Err(format!("{ep} {st} : {}", s.chars().take(300).collect::<String>()));
    }
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

/// Historique par le compte TV (OAuth), comme SmartTube : utilisé quand YouTube refuse la lecture à la session
/// web du compte (« La page doit être actualisée »). Par TV : (vidéo, adresse watchtime, cpn, dernière position).
static TVTRACK: Mutex<Option<HashMap<String, (String, String, String, f64)>>> = Mutex::new(None);

pub fn history_tv(a: &Acct, dev: &str, v: &str, t: f64, d: f64, seg: Option<f64>) -> Result<String, String> {
    let tok = acct::token(a)?;
    let get = |u: &str| -> Result<(), String> {
        let r = agent().get(u).header("Authorization", &format!("Bearer {tok}")).header("User-Agent", TV_UA).call().map_err(|e| e.to_string())?;
        if r.status().as_u16() >= 400 {
            return Err(format!("suivi : HTTP {}", r.status()));
        }
        Ok(())
    };
    let known = TVTRACK.lock().unwrap().get_or_insert_default().get(dev).is_some_and(|x| x.0 == v);
    if !known {
        let p = call("player", &tok, json!({"context": ctx(), "videoId": v, "racyCheckOk": true, "contentCheckOk": true}))?;
        let pt = &p["playbackTracking"];
        let pb = pt["videostatsPlaybackUrl"]["baseUrl"].as_str().ok_or_else(|| format!("pas d'adresse de suivi TV ({} {} {})", p["playabilityStatus"]["status"], p["playabilityStatus"]["reason"], {
            let js = p["playabilityStatus"].to_string();
            let mut t = Vec::new();
            for part in js.split("\"text\":\"").skip(1).chain(js.split("\"simpleText\":\"").skip(1)) {
                if let Some(x) = part.split('"').next() {
                    t.push(x.to_owned());
                }
            }
            t.join(" | ")
        }))?;
        let wt = pt["videostatsWatchtimeUrl"]["baseUrl"].as_str().unwrap_or("").to_owned();
        let cpn: String = {
            const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 | 1;
            (0..16)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    A[(x & 63) as usize] as char
                })
                .collect()
        };
        get(&format!("{pb}&ver=2&cpn={cpn}&cmt={t:.3}&len={d:.3}"))?;
        println!("historique {dev} : {v} ajoutée à l'historique (compte TV)");
        let mut g = TVTRACK.lock().unwrap();
        let m = g.get_or_insert_default();
        if m.len() > 200 {
            m.clear();
        }
        m.insert(dev.to_owned(), (v.to_owned(), wt, cpn, t));
        return Ok("ok\n".into());
    }
    let (wt, cpn, last) = {
        let mut g = TVTRACK.lock().unwrap();
        let e = g.get_or_insert_default().get_mut(dev).ok_or("suivi perdu")?;
        let last = e.3;
        e.3 = t;
        (e.1.clone(), e.2.clone(), last)
    };
    if !wt.is_empty() {
        let st = seg.unwrap_or(last).min(t);
        get(&format!("{wt}&ver=2&cpn={cpn}&cmt={t:.3}&st={st:.3}&et={t:.3}&len={d:.3}"))?;
    }
    Ok("ok\n".into())
}

fn ctx() -> Value {
    // heure de Paris : « Planifié pour le 28/11/2026 16:30 » à l'heure locale (sinon heure du Pacifique)
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    json!({"client": {"clientName": "TVHTML5", "clientVersion": tv_ver(), "userAgent": TV_UA, "hl": "fr", "gl": "FR", "timeZone": "Europe/Paris", "utcOffsetMinutes": crate::history::paris_offset(now) / 60}})
}

const MAX_PAGES: usize = 4;

/// Accueil invité : vidéos tendance en France (API officielle, clé du projet) : générales, puis par catégorie.
fn fetch_guest() -> Result<Vec<Shelf>, String> {
    let cats = [("Tendances", ""), ("Musique", "10"), ("Jeux vidéo", "20"), ("Divertissement", "24"), ("Sport", "17"), ("Actualités", "25")];
    let mut rows = Vec::new();
    for (title, cat) in cats {
        let c = if cat.is_empty() { String::new() } else { format!("&videoCategoryId={cat}") };
        let Ok(v) = acct::api_get(&format!("https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&chart=mostPopular&regionCode=FR&hl=fr&maxResults=24{c}"), "") else { continue };
        let items: Vec<Tile> = v["items"].as_array().into_iter().flatten().filter_map(|it| crate::api::popular_tile(it)).collect();
        if !items.is_empty() {
            rows.push(Shelf { title: title.into(), items, more: String::new() });
        }
    }
    if rows.is_empty() {
        return Err("aucune vidéo pour l'invité".into());
    }
    Ok(rows)
}

fn fetch(a: &Acct) -> Result<Vec<Shelf>, String> {
    if a.id == acct::GUEST {
        return fetch_guest();
    }
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "browseId": "default"}))?;
    let logged = v["responseContext"]["serviceTrackingParams"].to_string().contains("logged_in\",\"value\":\"1");
    let (mut rows, mut sec) = shelves(&v);
    // accueil sans vidéos (compte neuf) : message de YouTube (« Faites des recherches pour commencer »)
    let nudge = find(&v, "feedNudgeRenderer").map(|n| (text(&n["title"]), text(&n["subtitle"]))).filter(|n| !n.0.is_empty());
    NUDGE.lock().unwrap().get_or_insert_default().insert(a.id.clone(), nudge);
    save_menus(a);
    // rangées suivantes (comme en faisant défiler l'accueil)
    for _ in 0..MAX_PAGES {
        let Some(c) = sec.take() else { break };
        match browse(&tok, json!({"context": ctx(), "continuation": c})) {
            Ok(v) => {
                let (r, s) = shelves(&v);
                rows.extend(r);
                sec = s;
            }
            Err(e) => {
                println!("accueil : page suivante : {e}");
                break;
            }
        }
    }
    // une page de vidéos en plus par rangée, en parallèle
    std::thread::scope(|sc| {
        for (sh, cont) in rows.iter_mut() {
            let Some(c) = cont.take() else { continue };
            let tok = &tok;
            sc.spawn(move || {
                if let Ok(v) = browse(tok, json!({"context": ctx(), "continuation": c})) {
                    let mut more = Vec::new();
                    tiles(&v["continuationContents"], &mut more);
                    let have: std::collections::HashSet<String> = sh.items.iter().map(|t| t.id.clone()).collect();
                    sh.items.extend(more.into_iter().filter(|t| !have.contains(&t.id)));
                    sh.more = next_cont(find(&v["continuationContents"], "horizontalListContinuation").unwrap_or(&v["continuationContents"])).unwrap_or_default();
                }
            });
        }
    });
    let mut out: Vec<Shelf> = rows.into_iter().map(|r| r.0).filter(|s| !s.items.is_empty()).collect();
    for s in out.iter_mut().filter(|s| s.title.is_empty()) {
        s.title = "Pour vous".into();
    }
    println!(
        "accueil « {} » : {} rangées, {} vidéos en {} ms (connecté : {logged})",
        a.name,
        out.len(),
        out.iter().map(|s| s.items.len()).sum::<usize>(),
        t0.elapsed().as_millis()
    );
    Ok(out)
}

/// Vidéos entamées ou vues (id -> part regardée en %), d'après la première page de l'historique ; 60 s.
pub fn watched(a: &Acct) -> std::collections::HashMap<String, u8> {
    static W: Mutex<Option<HashMap<String, (Instant, std::collections::HashMap<String, u8>)>>> = Mutex::new(None);
    if let Some((t, m)) = W.lock().unwrap().get_or_insert_default().get(&a.id) {
        if t.elapsed() < Duration::from_secs(60) {
            return m.clone();
        }
    }
    let m: std::collections::HashMap<String, u8> = acct::token(a)
        .and_then(|tok| browse(&tok, json!({"context": ctx(), "browseId": "FEhistory"})))
        .map(|v| {
            let mut items: Vec<Tile> = shelves(&v).0.into_iter().flat_map(|(s, _)| s.items).collect();
            // l'historique est souvent une grille plutôt que des rangées
            if let Some(g) = find(&v, "gridRenderer") {
                tiles(g, &mut items);
            }
            items.iter().filter(|t| t.pct > 0).map(|t| (t.id.clone(), t.pct as u8)).collect()
        })
        .unwrap_or_default();
    W.lock().unwrap().get_or_insert_default().insert(a.id.clone(), (Instant::now(), m.clone()));
    m
}

/// Accueil en mémoire oublié (administration : toutes les TV le rechargent).
pub fn clear_cache() {
    *CACHE.lock().unwrap() = None;
}

/// Accueil du compte, gardé 5 min (`fresh` : redemandé à YouTube, la progression des vidéos a pu changer).
pub fn get(a: &Acct, fresh: bool) -> Result<Arc<Vec<Shelf>>, String> {
    if let Some((t, v)) = CACHE.lock().unwrap().get_or_insert_default().get(&a.id) {
        if !fresh && t.elapsed() < Duration::from_secs(crate::admin::get_u64("home_cache").max(30)) {
            return Ok(v.clone());
        }
    }
    let v = Arc::new(fetch(a)?);
    CACHE.lock().unwrap().get_or_insert_default().insert(a.id.clone(), (Instant::now(), v.clone()));
    let ids: Vec<String> = v.iter().flat_map(|s| s.items.iter().take(8)).filter(|t| !t.live).map(|t| t.id.clone()).take(40).collect();
    std::thread::spawn(move || crate::yt::prefetch(ids));
    Ok(v)
}

/// Suite d'une rangée de l'accueil (défilement vers la droite) : cartes « h » comme /v1/home, puis « S jeton ».
/// `page` : format des pages (rubriques : « r », cartes comme `rows_txt`), sinon celui de l'accueil.
pub fn row_more(a: &Acct, c: &str, page: bool) -> Result<String, String> {
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "continuation": c}))?;
    let mut items = Vec::new();
    tiles(&v["continuationContents"], &mut items);
    if items.is_empty() {
        tiles(&v["onResponseReceivedActions"], &mut items);
    }
    save_menus(a);
    let mut o = String::new();
    if page {
        rows_txt(&[(Shelf { title: String::new(), items: items.clone(), more: String::new() }, None)], &mut o);
    } else {
        for x in &items {
            crate::yt::warm_thumb(&x.id, x.short || x.badges.contains("REEL"));
            o.push_str(&format!("h\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.id, clean(&x.dur), x.live as u8, clean(&x.ch), clean(&x.meta), clean(&x.title), x.pct, x.start, clean(&x.badges), x.short as u8, clean(&x.th)));
        }
    }
    if let Some(n) = next_cont(find(&v["continuationContents"], "horizontalListContinuation").unwrap_or(&v["continuationContents"])).or_else(|| any_cont(&v["continuationContents"])).or_else(|| any_cont(&v["onResponseReceivedActions"])) {
        o.push_str(&format!("S\t{n}\n"));
    }
    println!("accueil « {} » : suite de rangée, {} vidéos", a.name, items.len());
    let ids: Vec<String> = items.iter().filter(|t| !t.live).map(|t| t.id.clone()).take(6).collect();
    std::thread::spawn(move || crate::yt::prefetch(ids));
    Ok(o)
}

/// Suggestions sous le lecteur (InnerTube `next`, comme l'appli TV) : rangées de cartes + vidéo lue ensuite.
pub fn next(a: &Acct, id: &str) -> Result<(Vec<Shelf>, Option<String>), String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = call("next", &tok, json!({"context": ctx(), "videoId": id}))?;
    let (rows, _) = shelves(&v);
    save_menus(a);
    let mut out: Vec<Shelf> = rows.into_iter().map(|r| r.0).filter(|s| !s.items.is_empty()).collect();
    // la vidéo elle-même n'est pas une suggestion
    for s in out.iter_mut() {
        s.items.retain(|t| t.id != id);
    }
    out.retain(|s| !s.items.is_empty());
    if out.is_empty() {
        // réponse sans rangées : toutes les cartes à plat
        let mut items = Vec::new();
        tiles(&v, &mut items);
        items.retain(|t| t.id != id);
        if !items.is_empty() {
            out.push(Shelf { title: String::new(), items, more: String::new() });
        }
    }
    let auto = find(&v, "autoplayVideo")
        .and_then(|x| find(x, "videoId"))
        .and_then(|x| x.as_str())
        .map(str::to_owned)
        .or_else(|| out.first().and_then(|s| s.items.iter().find(|t| !t.live)).map(|t| t.id.clone()));
    println!(
        "suggestions {id} « {} » : {} rangées ({}), {} vidéos, suivante {:?} en {} ms",
        a.name,
        out.len(),
        out.iter().map(|s| s.title.as_str()).collect::<Vec<_>>().join(" | "),
        out.iter().map(|s| s.items.len()).sum::<usize>(),
        auto,
        t0.elapsed().as_millis()
    );
    let ids: Vec<String> = out.iter().flat_map(|s| s.items.iter().take(6)).filter(|t| !t.live).map(|t| t.id.clone()).take(12).collect();
    std::thread::spawn(move || crate::yt::prefetch(ids));
    Ok((out, auto))
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\r'], " ").replace('\n', " ⏎ ")
}

/// Page de chaîne telle que l'appli TV la reçoit (browse TVHTML5 sur l'id de la chaîne) :
/// en-tête « n nom », « H @identifiant », « s 2,11 M d'abonnés », « S 0/1 », « d description » (⏎ = saut de ligne),
/// « A avatar », « B bannière 1280 », « m vidéo du mix », puis « r TAB titre » et les cartes comme /v1/home (+ Short).
pub fn channel(a: &Acct, ch: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "browseId": ch}))?;
    // page d'un jeu (« Top des jeux en direct ») : en-tête tvSurfaceHeaderRenderer (bannière, avatar, nom,
    // S'abonner), puis ses rangées (Direct, Recommandations…) : affichée comme une chaîne
    if find(&v, "channelHeaderRenderer").is_none() {
        let h = find(&v, "tvSurfaceHeaderRenderer").ok_or("en-tête de chaîne absent")?;
        let mut o = String::with_capacity(32 << 10);
        // G : page d'un jeu (mise en page propre : bannière fine, nom et S'abonner sur une ligne)
        o.push_str("G 1\n");
        let av = &h["avatar"]["avatarLockupRenderer"];
        o.push_str(&format!("n {}\n", clean(&text(&av["title"]))));
        o.push_str("d \n");
        if let Some(u) = av["thumbnail"]["thumbnails"].as_array().and_then(|t| t.last()).and_then(|x| x["url"].as_str()) {
            o.push_str(&format!("A {}\n", u.replace("=s72-", "=s176-")));
        }
        if let Some(u) = h["banner"]["thumbnails"].as_array().and_then(|t| t.iter().find(|i| i["width"].as_u64() >= Some(1280)).or(t.last())).and_then(|i| i["url"].as_str()) {
            o.push_str(&format!("B {u}\n"));
        }
        for b in h["buttons"].as_array().into_iter().flatten() {
            if let Some(sb) = b["subscribeButtonRenderer"]["subscribed"].as_bool() {
                o.push_str(&format!("S {}\n", sb as u8));
            }
        }
        let (rows, _) = shelves(&v);
        let n = rows_txt(&rows, &mut o);
        save_menus(a);
        println!("jeu {ch} « {} » : {} rangées, {n} vidéos en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
        return Ok(o);
    }
    let h = find(&v, "channelHeaderRenderer").ok_or("en-tête de chaîne absent")?;
    let mut o = String::with_capacity(32 << 10);
    o.push_str(&format!("n {}\n", clean(&text(&h["title"]))));
    for it in h["subtitle"]["lineRenderer"]["items"].as_array().into_iter().flatten() {
        let t = text(&it["lineItemRenderer"]["text"]);
        if t.starts_with('@') {
            o.push_str(&format!("H {}\n", clean(&t)));
        } else if t.contains("abonné") {
            o.push_str(&format!("s {}\n", clean(&t.replace(['\u{a0}', '\u{202f}'], " "))));
        }
    }
    let desc = find(&h["selectableDescription"], "aboutChannelViewModel")
        .and_then(|m| m["description"].as_str().map(str::to_owned))
        .unwrap_or_else(|| text(&h["selectableDescription"]["selectableTextRenderer"]["compactDescription"]));
    o.push_str(&format!("d {}\n", clean(desc.trim())));
    let thumb = |x: &Value, w: u64| {
        x["thumbnails"].as_array().and_then(|t| t.iter().find(|i| i["width"].as_u64() >= Some(w)).or(t.last())).and_then(|i| i["url"].as_str()).map(str::to_owned)
    };
    if let Some(u) = thumb(&h["avatar"], 176) {
        o.push_str(&format!("A {u}\n"));
    }
    if let Some(u) = thumb(&h["backgroundImage"], 1280) {
        o.push_str(&format!("B {u}\n"));
    }
    for b in h["buttons"].as_array().into_iter().flatten() {
        if b["buttonRenderer"]["icon"]["iconType"].as_str() == Some("MIX") {
            if let Some(id) = b["buttonRenderer"]["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str() {
                o.push_str(&format!("m {id}\n"));
            }
        }
        if let Some(s) = b["subscribeButtonRenderer"]["subscribed"].as_bool() {
            o.push_str(&format!("S {}\n", s as u8));
        }
    }
    // sa propre chaîne : pas d'abonnement possible (pas de bouton)
    if a.id == ch {
        o.push_str("O 1
");
    }
    if let Ok(c) = crate::api::channel_info(&tok, ch, "snippet,statistics") {
        let pubd = c["snippet"]["publishedAt"].as_str().unwrap_or("");
        let mois = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
        let n = |a: usize, b: usize| pubd.get(a..b).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        if n(5, 7) >= 1 {
            o.push_str(&format!("J {} {} {}\n", n(8, 10), mois[(n(5, 7) - 1).min(11)], n(0, 4)));
        }
        let st = &c["statistics"];
        let num = |k: &str| st[k].as_str().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        o.push_str(&format!("V {}\nW {}\n", num("videoCount"), num("viewCount")));
    }
    let (rows, _) = shelves(&v);
    let n = rows_txt(&rows, &mut o);
    save_menus(a);
    println!("chaîne {ch} « {} » : {} rangées, {n} vidéos en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
    Ok(o)
}

/// Carte d'une page du site web (historique) : videoRenderer, lockupViewModel ou Short (shortsLockupViewModel),
/// les Shorts marqués comme tels (cartes verticales, lecteur Shorts).
fn web_tiles(v: &Value, out: &mut Vec<Tile>) {
    match v {
        Value::Object(m) => {
            if let Some(r) = m.get("videoRenderer") {
                if let Some(id) = r["videoId"].as_str() {
                    let ov = r["thumbnailOverlays"].as_array().cloned().unwrap_or_default();
                    let live = ov.iter().any(|o| o["thumbnailOverlayTimeStatusRenderer"]["style"].as_str() == Some("LIVE"))
                        || r["badges"].to_string().contains("LIVE_NOW");
                    let ch = [&r["ownerText"], &r["shortBylineText"], &r["longBylineText"]].iter().map(|x| text(x)).find(|s| !s.is_empty()).unwrap_or_default();
                    out.push(Tile {
                        id: id.to_owned(),
                        title: text(&r["title"]),
                        ch,
                        meta: [text(&r["viewCountText"]), text(&r["publishedTimeText"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • "),
                        dur: text(&r["lengthText"]),
                        live,
                        // Short de plus d'une minute : le site le donne comme une vidéo, mais avec une miniature
                        // verticale (« oar… ») ou une adresse /shorts/
                        short: !r["navigationEndpoint"]["reelWatchEndpoint"].is_null()
                            || r["thumbnail"].to_string().contains("/oar")
                            || r["navigationEndpoint"]["commandMetadata"]["webCommandMetadata"]["url"].as_str().is_some_and(|u| u.starts_with("/shorts/")),
                        pct: find(&Value::Array(ov), "percentDurationWatched").and_then(|p| p.as_u64()).unwrap_or(0).min(100) as u8,
                        th: String::new(),
                        start: r["navigationEndpoint"]["watchEndpoint"]["startTimeSeconds"].as_u64().unwrap_or(0) as u32,
                        badges: String::new(),
                    });
                }
                return;
            }
            if let Some(l) = m.get("lockupViewModel") {
                if let Some(mut t) = lockup(l) {
                    // tout Short de l'historique est un Short, même présenté en 16:9
                    t.short |= l["contentType"].as_str() == Some("LOCKUP_CONTENT_TYPE_SHORT") || find(l, "reelWatchEndpoint").is_some();
                    if t.id.len() == 11 {
                        out.push(t);
                    }
                }
                return;
            }
            if let Some(s) = m.get("shortsLockupViewModel") {
                let id = s["onTap"]["innertubeCommand"]["reelWatchEndpoint"]["videoId"].as_str().map(str::to_owned).or_else(|| s["entityId"].as_str().and_then(|e| e.rsplit('-').next()).filter(|x| x.len() == 11).map(str::to_owned));
                if let Some(id) = id {
                    out.push(Tile {
                        id,
                        title: s["overlayMetadata"]["primaryText"]["content"].as_str().unwrap_or("").to_owned(),
                        ch: String::new(),
                        meta: s["overlayMetadata"]["secondaryText"]["content"].as_str().unwrap_or("").to_owned(),
                        dur: String::new(),
                        live: false,
                        short: true,
                        pct: 0,
                        th: String::new(),
                        start: 0,
                        badges: String::new(),
                    });
                }
                return;
            }
            for x in m.values() {
                web_tiles(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| web_tiles(x, out)),
        _ => {}
    }
}

/// Historique du site web : (en-tête du jour tel que YouTube l'écrit, vidéos de ce jour dans l'ordre), jeton de suite.
pub fn web_history(v: &Value) -> (Vec<(String, Vec<Tile>)>, Option<String>) {
    let items = find(v, "sectionListRenderer")
        .map(|s| &s["contents"])
        .or_else(|| find(v, "appendContinuationItemsAction").map(|a| &a["continuationItems"]))
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default();
    let mut days: Vec<(String, Vec<Tile>)> = Vec::new();
    let mut cont = None;
    for it in &items {
        if let Some(c) = it.get("continuationItemRenderer") {
            cont = find(c, "token").and_then(|t| t.as_str()).map(str::to_owned);
            continue;
        }
        let Some(sec) = it.get("itemSectionRenderer") else { continue };
        // premier texte de l'en-tête, quel que soit son modèle (itemSectionHeaderRenderer, sectionHeaderViewModel…)
        fn first_text(v: &Value) -> Option<String> {
            match v {
                Value::Object(m) => {
                    if let Some(s) = m.get("simpleText").and_then(|s| s.as_str()).or_else(|| m.get("content").and_then(|s| s.as_str())) {
                        return Some(s.to_owned());
                    }
                    if m.contains_key("runs") {
                        return Some(text(v)).filter(|s| !s.is_empty());
                    }
                    m.get("title").and_then(first_text).or_else(|| m.values().find_map(first_text))
                }
                Value::Array(a) => a.iter().find_map(first_text),
                _ => None,
            }
        }
        let h = first_text(&sec["header"]).unwrap_or_default();
        let mut tl = Vec::new();
        web_tiles(&sec["contents"], &mut tl);
        if tl.is_empty() {
            continue;
        }
        match days.last_mut() {
            Some(d) if h.is_empty() || d.0 == h => d.1.extend(tl),
            _ => days.push((h, tl)),
        }
    }
    // recherche dans l'historique : la suite est rangée plus profondément (dans la dernière section)
    if cont.is_none() {
        cont = find(v, "continuationItemRenderer").and_then(|c| find(c, "token")).and_then(|t| t.as_str()).map(str::to_owned);
    }
    (days, cont)
}

/// Rangées au format texte (pour d'autres modules).
pub fn rows_text(rows: Vec<(String, Vec<Tile>)>, o: &mut String) -> usize {
    let rows: Vec<(Shelf, Option<String>)> = rows.into_iter().map(|(title, items)| (Shelf { title, items, more: String::new() }, None)).collect();
    rows_txt(&rows, o)
}

/// Rangées au format texte (« r TAB titre », puis « h TAB id TAB durée TAB direct TAB chaîne TAB méta TAB titre TAB short »).
fn rows_txt(rows: &[(Shelf, Option<String>)], o: &mut String) -> usize {
    let mut n = 0;
    for (sh, cont) in rows.iter().filter(|r| !r.0.items.is_empty()) {
        o.push_str(&format!("r\t{}\n", clean(&sh.title)));
        for x in &sh.items {
            n += 1;
            crate::yt::warm_thumb(&x.id, x.short || x.badges.contains("REEL"));
            o.push_str(&format!("h\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.id, clean(&x.dur), x.live as u8, clean(&x.ch), clean(&x.meta), clean(&x.title), x.short as u8, x.pct, x.th, x.start, clean(&x.badges)));
        }
        // suite de la rangée (défilement sans fin vers la droite)
        if let Some(c) = cont.as_deref().filter(|c| c.len() < 4000 && !c.contains(['\n', '\r', '\t'])) {
            o.push_str(&format!("S\t{c}\n"));
        }
    }
    n
}

/// Page générique de l'appli TV (Bibliothèque, Historique, À regarder plus tard, playlist…) :
/// « T titre », puis les rangées ; une grille ou une liste de playlist devient des rangées de 3 sans titre.
/// Pages suivantes d'une liste (playlist, grille) à partir du jeton `c` : au plus `pages` pages ; renvoie le
/// jeton qui reste (liste plus longue).
fn list_more(tok: &str, mut c: Option<String>, pages: usize, items: &mut Vec<Tile>) -> Option<String> {
    for _ in 0..pages {
        let t = c.take()?;
        let Ok(v2) = browse(tok, json!({"context": ctx(), "continuation": t})) else { return None };
        let g2 = find(&v2, "playlistVideoListContinuation").or_else(|| find(&v2, "gridContinuation"))?;
        let n0 = items.len();
        tiles(g2, items);
        if items.len() == n0 {
            return None;
        }
        c = next_cont(g2);
    }
    c
}

/// Suite d'une page longue (jeton « C » de `page`) : rangées suivantes, et « C » s'il en reste.
/// À regarder plus tard : YouTube y donne les Shorts comme des vidéos (miniature 16:9, lecture normale). Ceux de
/// 3 min au plus qui ont une miniature verticale sont marqués REEL (carte 16:9 avec l'image verticale et le logo
/// Shorts, ouverts dans le lecteur de Shorts). Vérifiés en parallèle.
fn mark_reels(rows: &mut [(Shelf, Option<String>)]) {
    let secs = |d: &str| d.split(':').try_fold(0u32, |a, x| x.trim().parse::<u32>().ok().map(|v| a * 60 + v));
    let mut todo: Vec<&mut Tile> = rows
        .iter_mut()
        .flat_map(|r| r.0.items.iter_mut())
        .filter(|t| t.id.len() == 11 && !t.short && !t.live && !t.badges.contains("REEL") && (t.dur.is_empty() || secs(&t.dur).is_some_and(|s| s > 0 && s <= 180)))
        .collect();
    let found: Vec<bool> = std::thread::scope(|sc| {
        let hs: Vec<_> = todo
            .iter()
            .map(|t| {
                let id = t.id.clone();
                sc.spawn(move || crate::yt::is_short(&id))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or(false)).collect()
    });
    for (t, f) in todo.iter_mut().zip(found) {
        if f {
            t.badges = if t.badges.is_empty() { "REEL".into() } else { format!("REEL,{}", t.badges) };
            t.dur.clear();
        }
    }
}

pub fn page_more(a: &Acct, b: &str, c: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let mut items = Vec::new();
    let rest = list_more(&tok, Some(c.to_owned()), 20, &mut items);
    let per = if b.starts_with("VL") { 1 } else if !items.is_empty() && items.iter().all(|t| t.short) { 5 } else { 3 };
    let mut rows: Vec<(Shelf, Option<String>)> = items.chunks(per).map(|c| (Shelf { title: String::new(), items: c.to_vec(), more: String::new() }, None)).collect();
    if b.starts_with("FEmy_youtube~cAc") {
        mark_reels(&mut rows);
    }
    let mut o = String::with_capacity(64 << 10);
    let n = rows_txt(&rows, &mut o);
    if let Some(t) = rest.filter(|t| t.len() < 4000 && !t.contains(['\n', '\r', '\t'])) {
        o.push_str(&format!("C {t}\n"));
    }
    println!("page {b} « {} », suite : {n} cartes en {} ms", a.name, t0.elapsed().as_millis());
    save_menus(a);
    Ok(o)
}

/// Mix de YouTube Music ouvert depuis sa carte (« Mix Récent », « Supermix »…) : la playlist est régénérée à chaque
/// appel et ne contient pas toujours la musique de l'image. Comme l'appli TV (lecture du mix depuis cette musique),
/// `next` avec la vidéo de l'image et la playlist donne le mix qui commence par elle. En-tête (titre…) de la page
/// normale, puis une vidéo par rangée ; repli sur la page normale si la réponse est vide.
pub fn mix_page(a: &Acct, b: &str, seed: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let base = page(a, b)?;
    let tok = acct::token(a)?;
    let list = b.trim_start_matches("VL");
    let v = match call("next", &tok, json!({"context": ctx(), "videoId": seed, "playlistId": list})) {
        Ok(v) => v,
        Err(e) => {
            println!("mix {b} depuis {seed} : {e}");
            return Ok(base);
        }
    };
    fn panel<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        match v {
            Value::Object(m) => {
                if let Some(p) = m.get("playlistPanelVideoRenderer") {
                    out.push(p);
                    return;
                }
                m.values().for_each(|x| panel(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| panel(x, out)),
            _ => {}
        }
    }
    let mut ps = Vec::new();
    panel(&v, &mut ps);
    let mut items: Vec<Tile> = Vec::new();
    for p in ps {
        let Some(id) = p["videoId"].as_str().filter(|i| i.len() == 11) else { continue };
        if items.iter().any(|t| t.id == id) {
            continue;
        }
        let ch = [&p["shortBylineText"], &p["longBylineText"]].iter().map(|x| text(x)).find(|s| !s.is_empty()).unwrap_or_default();
        items.push(Tile { id: id.to_owned(), title: text(&p["title"]), ch, meta: String::new(), dur: text(&p["lengthText"]), live: false, short: false, pct: 0, th: String::new(), start: 0, badges: String::new() });
    }
    if items.is_empty() {
        // client TV : le mix est une rangée de cartes (tileRenderer) ; celle qui commence par la vidéo de l'image
        let (rows, _) = shelves(&v);
        for r in &rows {
            println!("mix {b} : rangée « {} » : {}", r.0.title, r.0.items.iter().take(3).map(|t| t.id.as_str()).collect::<Vec<_>>().join(","));
        }
        if let Some(r) = rows.iter().find(|r| r.0.items.iter().any(|t| t.id == seed)) {
            let i = r.0.items.iter().position(|t| t.id == seed).unwrap_or(0);
            items = r.0.items[i..].to_vec();
        }
    }
    if items.first().is_none_or(|t| t.id != seed) {
        println!("mix {b} depuis {seed} : {} vidéos, sans la vidéo de l'image en tête : page normale", items.len());
        return Ok(base);
    }
    let mut o: String = base.lines().filter(|l| !l.starts_with("r\t") && !l.starts_with("h\t") && !l.starts_with("C ")).map(|l| format!("{l}\n")).collect();
    let rows: Vec<(Shelf, Option<String>)> = items.chunks(1).map(|c| (Shelf { title: String::new(), items: c.to_vec(), more: String::new() }, None)).collect();
    let n = rows_txt(&rows, &mut o);
    println!("mix {b} depuis {seed} « {} » : {n} vidéos en {} ms", a.name, t0.elapsed().as_millis());
    Ok(o)
}

pub fn page(a: &Acct, b: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    // onglet d'une chaîne (« Vidéos », « Playlists ») : id~params~libellé
    let (b, params, label) = match b.split('~').collect::<Vec<_>>()[..] {
        [id, p, l] => (id, Some(crate::pct(p)), crate::pct(l)),
        _ => (b, None, String::new()),
    };
    let body = match &params {
        // bouton de tri : rechargement par continuation
        Some(p) if p.starts_with("c:") => json!({"context": ctx(), "continuation": &p[2..]}),
        Some(p) => json!({"context": ctx(), "browseId": b, "params": p}),
        None => json!({"context": ctx(), "browseId": b}),
    };
    let v = browse(&tok, body)?;
    let mut rest = None;
    let mut o = String::with_capacity(64 << 10);
    // onglet de chaîne : boutons de tri (« Les plus récentes », « Populaires »…) : « K titre TAB params TAB choisi »
    if params.is_some() {
        if let Some(nav) = find(&v, "tvSecondaryNavRenderer") {
            fn tabs<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
                match v {
                    Value::Object(m) => {
                        if let Some(t) = m.get("tabRenderer") {
                            out.push(t);
                            return;
                        }
                        m.values().for_each(|x| tabs(x, out));
                    }
                    Value::Array(a) => a.iter().for_each(|x| tabs(x, out)),
                    _ => {}
                }
            }
            let mut ts = Vec::new();
            tabs(nav, &mut ts);
            for t in ts {
                let tok = find(&t["content"], "reloadContinuationData").and_then(|r| r["continuation"].as_str());
                if let (Some(title), Some(c)) = (t["title"].as_str(), tok) {
                    o.push_str(&format!("K {}\tc:{c}\t{}\n", clean(title), (t["selected"].as_bool() == Some(true)) as u8));
                }
            }
        }
    }
    let em = find(&v, "entityMetadataRenderer");
    let title = em.map(|e| text(&e["title"])).unwrap_or_default();
    let title = if title.is_empty() { label } else { title };
    if !title.is_empty() {
        o.push_str(&format!("T {}\n", clean(&title)));
    }
    // playlist : propriétaire / visibilité, description
    if let Some(e) = em {
        let by: Vec<String> = e["bylines"].as_array().into_iter().flatten().map(|l| l["lineRenderer"]["items"].as_array().into_iter().flatten().map(|i| text(&i["lineItemRenderer"]["text"])).filter(|s| !s.trim().is_empty() && s.trim() != "•").collect::<Vec<_>>().join(" • ")).filter(|s| !s.is_empty()).collect();
        if !by.is_empty() {
            o.push_str(&format!("B {}\n", clean(&by.join(" • "))));
        }
        let d = text(&e["description"]);
        if !d.is_empty() {
            o.push_str(&format!("D {}\n", clean(&d)));
        }
    }
    let (mut rows, mut sec) = shelves(&v);
    // rubriques (Jeux vidéo, Musique…) : rangées suivantes, comme en descendant dans l'appli TV
    if !rows.is_empty() && params.is_none() {
        for _ in 0..4 {
            let Some(c) = sec.take() else { break };
            match browse(&tok, json!({"context": ctx(), "continuation": c})) {
                Ok(v2) => {
                    let (r, s2) = shelves(&v2);
                    if r.is_empty() {
                        break;
                    }
                    rows.extend(r);
                    sec = s2;
                }
                Err(e) => {
                    println!("page {b} : rangées suivantes : {e}");
                    break;
                }
            }
        }
    }
    if rows.iter().all(|r| r.0.items.is_empty()) {
        let mut items = Vec::new();
        if let Some(g) = find(&v, "gridRenderer").or_else(|| find(&v, "playlistVideoListRenderer")).or_else(|| find(&v, "gridContinuation")) {
            tiles(g, &mut items);
            // suite de la liste (playlists, historique) : 10 pages tout de suite, le reste en descendant (« C »)
            // playlist : une page de suite seulement (affichage rapide), le reste en descendant
            rest = list_more(&tok, next_cont(g), if b.starts_with("VL") { 1 } else { 10 }, &mut items);
        }
        // onglet trié (réponse de continuation) : cartes où qu'elles soient
        if items.is_empty() && params.as_deref().is_some_and(|p| p.starts_with("c:")) {
            tiles(&v, &mut items);
        }
        // playlist : une vidéo par rangée (liste verticale de l'appli TV) ; grille de Shorts : 5 ; ailleurs, 3
        let per = if b.starts_with("VL") { 1 } else if !items.is_empty() && items.iter().all(|t| t.short) { 5 } else { 3 };
        rows = items.chunks(per).map(|c| (Shelf { title: String::new(), items: c.to_vec(), more: String::new() }, None)).collect();
    }
    // À regarder plus tard (FEmy_youtube, params « cAc= ») : Shorts reconnus
    if params.as_deref() == Some("cAc=") {
        mark_reels(&mut rows);
    }
    let n = rows_txt(&rows, &mut o);
    if let Some(t) = rest.filter(|t| t.len() < 4000 && !t.contains(['\n', '\r', '\t'])) {
        o.push_str(&format!("C {t}\n"));
    }
    println!("page {b} « {} » : {} rangées, {n} cartes en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
    save_menus(a);
    Ok(o)
}

/// Recherche (InnerTube `search` client TV) : rangées comme l'appli (résultats, déjà regardées…).
pub fn search(a: &Acct, q: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = call("search", &tok, json!({"context": ctx(), "query": q}))?;
    let (mut rows, _) = shelves(&v);
    // Shorts donnés comme des vidéos (sans durée ou courts, miniature verticale) : REEL, séparés ensuite par la TV
    mark_reels(&mut rows);
    save_menus(a);
    let mut o = String::with_capacity(64 << 10);
    let n = rows_txt(&rows, &mut o);
    println!("recherche « {q} » ({}) : {} rangées, {n} cartes en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
    Ok(o)
}

/// Jeux vus dans les pages (titre normalisé -> carte du jeu).
static GAMES: Mutex<Option<HashMap<String, Tile>>> = Mutex::new(None);
/// Recherches par rubrique gardées 30 min (l'API officielle compte 100 unités par recherche).
static SCOPED: Mutex<Option<HashMap<String, (Instant, String)>>> = Mutex::new(None);

/// Minuscules, sans accents ni ponctuation (comparaison de titres).
fn norm(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Recherche par l'API officielle (filtres de catégorie et de direct) : vidéos dans l'ordre de pertinence.
fn api_search(q: &str, extra: &str) -> Result<Vec<Tile>, String> {
    let v = acct::api_get(&format!("https://www.googleapis.com/youtube/v3/search?part=id&type=video&maxResults=30&regionCode=FR&relevanceLanguage=fr&q={}{extra}", enc(q)), "")?;
    let ids: Vec<&str> = v["items"].as_array().into_iter().flatten().filter_map(|i| i["id"]["videoId"].as_str()).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let d = acct::api_get(&format!("https://www.googleapis.com/youtube/v3/videos?part=snippet,contentDetails,statistics&hl=fr&id={}", ids.join(",")), "")?;
    let mut by: HashMap<String, Tile> = d["items"].as_array().into_iter().flatten().filter_map(crate::api::popular_tile).map(|t| (t.id.clone(), t)).collect();
    Ok(ids.iter().filter_map(|i| by.remove(*i)).collect())
}

/// Recherche du site web (sans compte), avec un filtre du site (`params`).
fn web_search(q: &str, params: &str) -> Result<Value, String> {
    let body = json!({"context": {"client": {"clientName": "WEB", "clientVersion": "2.20251201.01.00", "hl": "fr", "gl": "FR"}}, "query": q, "params": params});
    let mut r = agent()
        .post("https://www.youtube.com/youtubei/v1/search?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("Origin", "https://www.youtube.com")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

/// Podcasts (playlists marquées podcast) d'une recherche du site.
fn web_podcasts(v: &Value, out: &mut Vec<Tile>) {
    match v {
        Value::Object(m) => {
            if let Some(l) = m.get("lockupViewModel") {
                if l["contentType"].as_str() == Some("LOCKUP_CONTENT_TYPE_PODCAST") {
                    if let Some(id) = l["contentId"].as_str() {
                        let md = &l["metadata"]["lockupMetadataViewModel"];
                        let ch = md["metadata"]["contentMetadataViewModel"]["metadataRows"][0]["metadataParts"][0]["text"]["content"].as_str().unwrap_or("").to_owned();
                        let img = l["contentImage"].to_string();
                        let cover = img.split("/vi/").nth(1).and_then(|r| r.get(..11)).unwrap_or("").to_owned();
                        let count = find(&l["contentImage"], "thumbnailBadgeViewModel").and_then(|b| b["text"].as_str()).unwrap_or("").to_owned();
                        out.push(Tile { id: format!("VL{id}"), title: md["title"]["content"].as_str().unwrap_or("").to_owned(), ch, meta: String::new(), dur: count, live: false, short: false, pct: 0, th: cover, start: 0, badges: String::new() });
                    }
                }
                return;
            }
            m.values().for_each(|x| web_podcasts(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| web_podcasts(x, out)),
        _ => {}
    }
}

/// Titres de YouTube Music (filtre « Titres ») : la musique elle-même, pas un clip qui lui ressemble.
fn music_songs(q: &str) -> Result<Vec<Tile>, String> {
    let body = json!({"context": {"client": {"clientName": "WEB_REMIX", "clientVersion": "1.20251201.01.00", "hl": "fr", "gl": "FR"}}, "query": q, "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA=="});
    let mut r = agent()
        .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
        .header("Content-Type", "application/json")
        .header("Origin", "https://music.youtube.com")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    fn walk(v: &Value, out: &mut Vec<Tile>) {
        match v {
            Value::Object(m) => {
                if let Some(r) = m.get("musicResponsiveListItemRenderer") {
                    let Some(id) = r["playlistItemData"]["videoId"].as_str() else { return };
                    let col = |i: usize| r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"].as_array().cloned().unwrap_or_default();
                    let title: String = col(0).iter().filter_map(|x| x["text"].as_str()).collect();
                    let c1: Vec<String> = col(1).iter().filter_map(|x| x["text"].as_str().map(str::to_owned)).collect();
                    let joined = c1.join("");
                    let parts: Vec<&str> = joined.split(" • ").map(str::trim).collect();
                    let dur = parts.last().filter(|p| p.contains(':') && p.chars().all(|c| c.is_ascii_digit() || c == ':')).map(|p| p.to_string()).unwrap_or_default();
                    let artist = parts.first().map(|p| p.to_string()).unwrap_or_default();
                    let album = if parts.len() >= 3 { parts[1].to_string() } else { String::new() };
                    let th = r["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"].as_array().and_then(|a| a.last()).and_then(|x| x["url"].as_str()).unwrap_or("");
                    let th = match th.rsplit_once('=') {
                        Some((b, _)) if th.contains("googleusercontent") => format!("{b}=w544-h544-l90-rj"),
                        _ => th.to_owned(),
                    };
                    out.push(Tile { id: id.to_owned(), title, ch: artist, meta: album, dur, live: false, short: false, pct: 0, th, start: 0, badges: "SQUARE,AUDIO".into() });
                    return;
                }
                m.values().for_each(|x| walk(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    walk(&v, &mut out);
    out.truncate(30);
    Ok(out)
}

/// Recherche limitée à une rubrique : jeux vidéo, directs, podcasts, musique, actualités, sport.
/// `scope` : gaming, live, podcasts, music, news, sports ; autre chose : recherche générale.
pub fn search_in(a: &Acct, q: &str, scope: &str) -> Result<String, String> {
    if !matches!(scope, "gaming" | "live" | "podcasts" | "music" | "news" | "sports") {
        return search(a, q);
    }
    let key = format!("{scope}\t{}", norm(q));
    if let Some((t, o)) = SCOPED.lock().unwrap().get_or_insert_default().get(&key) {
        if t.elapsed() < Duration::from_secs(1800) {
            return Ok(o.clone());
        }
    }
    let t0 = Instant::now();
    let mut rows: Vec<Shelf> = Vec::new();
    let row = |title: &str, items: Vec<Tile>| Shelf { title: title.into(), items, more: String::new() };
    let r: Result<(), String> = (|| {
        match scope {
            "gaming" => {
                // jeux : connus par la page Jeux vidéo (lue si besoin), le plus proche de la saisie en premier
                if GAMES.lock().unwrap().as_ref().is_none_or(|g| g.is_empty()) {
                    let _ = page(a, "FEtopics_gaming");
                }
                let n = norm(q);
                let mut g: Vec<(usize, Tile)> = GAMES
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map(|m| m.iter().filter(|(k, _)| k.contains(&n) || (k.len() >= 3 && n.contains(k.as_str()))).map(|(k, t)| (if *k == n { 0 } else if k.starts_with(&n) { 1 } else { 2 + k.len() }, t.clone())).collect())
                    .unwrap_or_default();
                g.sort_by_key(|x| x.0);
                let games: Vec<Tile> = g.into_iter().map(|x| x.1).take(12).collect();
                if !games.is_empty() {
                    rows.push(row("Jeux", games));
                }
                rows.push(row("Vidéos de jeux vidéo", api_search(q, "&videoCategoryId=20")?));
            }
            "live" => {
                rows.push(row("En direct", api_search(q, "&eventType=live")?));
                rows.push(row("Diffusés récemment", api_search(q, "&eventType=completed&order=date")?));
            }
            "news" => rows.push(row("Actualités", api_search(q, "&videoCategoryId=25")?)),
            "sports" => rows.push(row("Sport", api_search(q, "&videoCategoryId=17")?)),
            "music" => {
                rows.push(row("Titres", music_songs(q)?));
                if let Ok(v) = api_search(q, "&videoCategoryId=10") {
                    rows.push(row("Clips et vidéos musicales", v));
                }
            }
            _ => {
                let mut p = Vec::new();
                web_podcasts(&web_search(&format!("{q} podcast"), "EgIQAw==")?, &mut p);
                if p.len() < 6 {
                    web_podcasts(&web_search(q, "EgIQAw==")?, &mut p);
                }
                let mut seen = std::collections::HashSet::new();
                p.retain(|t| seen.insert(t.id.clone()));
                rows.push(row("Podcasts", p));
                let mut ep = Vec::new();
                web_tiles(&web_search(&format!("{q} podcast"), "EgIQAQ==")?, &mut ep);
                ep.retain(|t| !t.short);
                rows.push(row("Épisodes", ep));
            }
        }
        Ok(())
    })();
    if let Err(e) = r {
        // quota de l'API épuisé, site indisponible… : recherche générale plutôt qu'une page vide
        println!("recherche {scope} « {q} » : {e} ; recherche générale à la place");
        return search(a, q);
    }
    rows.retain(|r| !r.items.is_empty());
    let mut rows: Vec<(Shelf, Option<String>)> = rows.into_iter().map(|r| (r, None)).collect();
    mark_reels(&mut rows);
    let mut o = String::with_capacity(64 << 10);
    let n = rows_txt(&rows, &mut o);
    println!("recherche {scope} « {q} » ({}) : {} rangées, {n} cartes en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
    let mut g = SCOPED.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.len() > 500 {
        m.clear();
    }
    m.insert(key, (Instant::now(), o.clone()));
    Ok(o)
}

/// Suggestions de recherche (service public de complétion YouTube).
pub fn suggest(q: &str) -> Result<String, String> {
    let enc: String = q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let mut r = agent()
        .get(&format!("https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl=fr&gl=fr&q={enc}"))
        .call()
        .map_err(|e| e.to_string())?;
    let s = r.body_mut().with_config().limit(1 << 20).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let mut o = String::new();
    for x in v[1].as_array().into_iter().flatten().filter_map(|x| x.as_str()).take(10) {
        o.push_str(&format!("q {}\n", clean(x)));
    }
    Ok(o)
}

/// Page Abonnements de l'appli TV : liste des chaînes (« c TAB genre TAB jeton TAB nom TAB avatar TAB nouveau »,
/// genre all = Tous, ch = chaîne, hdr = intertitre « A-Z »), puis le contenu de « Tous » (+ une page de suite).
/// Chaînes avec une nouvelle vidéo (pastille bleue de la page Abonnements), par compte : reprises sur les
/// cartes de chaîne des autres pages (« Nouvelle vidéo »).
static NEWCH: std::sync::Mutex<Option<HashMap<String, std::collections::HashSet<String>>>> = std::sync::Mutex::new(None);

pub fn has_new(acct: &str, name: &str) -> bool {
    NEWCH.lock().unwrap().as_ref().and_then(|m| m.get(acct)).is_some_and(|s| s.contains(name.trim()))
}

pub fn subs_page(a: &Acct) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "browseId": "FEsubscriptions"}))?;
    let nav = find(&v, "tvSecondaryNavRenderer").ok_or("page Abonnements inattendue")?;
    let tabs = nav["sections"][0]["tvSecondaryNavSectionRenderer"]["tabs"].as_array().ok_or("liste des chaînes absente")?;
    let mut o = String::with_capacity(256 << 10);
    let mut all = None;
    let mut newset = std::collections::HashSet::new();
    for (i, t) in tabs.iter().enumerate() {
        let tr = &t["tabRenderer"];
        let title = clean(tr["title"].as_str().unwrap_or("").trim());
        if i == 0 {
            o.push_str(&format!("c\tall\t\t{title}\t\t0\n"));
            all = Some(&tr["content"]);
            continue;
        }
        if i == 2 {
            println!("SONDE onglet : {}", serde_json::to_string(tr).unwrap_or_default().chars().take(3000).collect::<String>());
        }
        match tr["content"]["tvSurfaceContentRenderer"]["continuation"]["reloadContinuationData"]["continuation"].as_str() {
            Some(c) => {
                let th = tr["thumbnail"]["thumbnails"].as_array().and_then(|t| t.last()).and_then(|t| t["url"].as_str()).unwrap_or("");
                let th = if th.starts_with("//") { format!("https:{th}") } else { th.to_owned() };
                let new = tr["presentationStyle"]["style"].as_str() == Some("NEW_CONTENT");
                if new {
                    newset.insert(title.trim().to_owned());
                }
                o.push_str(&format!("c\tch\t{c}\t{title}\t{th}\t{}\n", new as u8));
            }
            None => o.push_str(&format!("c\thdr\t\t{title}\t\t0\n")),
        }
    }
    NEWCH.lock().unwrap().get_or_insert_default().insert(a.id.clone(), newset);
    let mut n = 0;
    if let Some(c) = all {
        let (rows, cont) = shelves(c);
        n += rows_txt(&rows, &mut o);
        if let Some(c) = cont {
            if let Ok(v) = browse(&tok, json!({"context": ctx(), "continuation": c})) {
                n += rows_txt(&shelves(&v).0, &mut o);
            }
        }
    }
    save_menus(a);
    println!("abonnements « {} » : {} chaînes, {n} vidéos en {} ms", a.name, tabs.len().saturating_sub(2), t0.elapsed().as_millis());
    Ok(o)
}

/// Contenu d'une chaîne dans la page Abonnements (jeton de la liste).
pub fn subs_tab(a: &Acct, c: &str) -> Result<String, String> {
    if c.is_empty() || !c.bytes().all(|b| b.is_ascii_alphanumeric() || b"%_-=".contains(&b)) {
        return Err("jeton invalide".into());
    }
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "continuation": c}))?;
    // SONDE TEMPORAIRE : où sont l'identifiant UC et le @ de la chaîne
    fn walk(v: &Value, path: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => for (k, x) in m { if out.len() < 40 { walk(x, &format!("{path}.{k}"), out) } },
            Value::Array(a) => for (i, x) in a.iter().enumerate().take(3) { walk(x, &format!("{path}[{i}]"), out) },
            Value::String(t) if (t.starts_with('@') || (t.starts_with("UC") && t.len() == 24) || t.starts_with("/@")) => out.push(format!("{path} = {t}")),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&v, "", &mut out);
    println!("SONDE subtab : {}", out.iter().take(25).cloned().collect::<Vec<_>>().join(" | "));
    let mut o = String::with_capacity(32 << 10);
    rows_txt(&shelves(&v).0, &mut o);
    save_menus(a);
    Ok(o)
}

/// Fil de Shorts de l'appli TV (entrée « Shorts » du menu : lecture sans graine), puis la suite.
/// « v id » par Short, « c jeton » pour la page suivante (jeton = sequenceParams).
pub fn shorts(a: &Acct, cont: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let mut o = String::with_capacity(4 << 10);
    let mut ids: Vec<String> = Vec::new();
    let seq = if cont.is_empty() {
        let v = call("reel/reel_item_watch", &tok, json!({"context": ctx(), "params": "CA8=", "inputType": "REEL_WATCH_INPUT_TYPE_SEEDLESS", "disablePlayerResponse": true}))?;
        if let Some(id) = find(&v["replacementEndpoint"], "videoId").or_else(|| find(&v, "videoId")).and_then(|x| x.as_str()) {
            ids.push(id.to_owned());
        }
        find(&v, "sequenceContinuation").and_then(|x| x.as_str()).map(str::to_owned).ok_or_else(|| {
            format!("Shorts : suite absente ({})", v.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>().join(",")).unwrap_or_default())
        })?
    } else {
        cont.to_owned()
    };
    let v = call("reel/reel_watch_sequence", &tok, json!({"context": ctx(), "sequenceParams": seq}))?;
    for e in v["entries"].as_array().into_iter().flatten() {
        if let Some(id) = find(e, "videoId").and_then(|x| x.as_str()) {
            if !ids.iter().any(|i| i == id) {
                ids.push(id.to_owned());
            }
        }
    }
    for id in &ids {
        o.push_str(&format!("v {id}\n"));
    }
    if let Some(c) = v["continuationEndpoint"]["continuationCommand"]["token"].as_str().or_else(|| find(&v, "sequenceContinuation").and_then(|x| x.as_str())) {
        o.push_str(&format!("c {c}\n"));
    }
    println!("shorts « {} » : {} vidéos en {} ms", a.name, ids.len(), t0.elapsed().as_millis());
    let pre: Vec<String> = ids.iter().take(6).cloned().collect();
    std::thread::spawn(move || crate::yt::prefetch(pre));
    Ok(o)
}

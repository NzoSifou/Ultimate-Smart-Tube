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
}

#[derive(Clone)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<Tile>,
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Arc<Vec<Shelf>>)>>> = Mutex::new(None);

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

fn tile(t: &Value) -> Option<Tile> {
    let oc = &t["onSelectCommand"];
    let hd = &t["header"]["tileHeaderRenderer"];
    let pct = find(&hd["thumbnailOverlays"], "percentDurationWatched").and_then(|p| p.as_u64()).unwrap_or(0).min(100) as u8;
    if let Some(b) = oc["browseEndpoint"]["browseId"].as_str().filter(|b| b.starts_with("FE")) {
        // tuile « trou de ver » (Historique, À regarder plus tard…) : dégradé CSS « #7B3EDB 0%, #36008C 100% »
        let g = hd["backgroundGradient"].as_str().unwrap_or("");
        let cols: Vec<&str> = g.split('#').skip(1).filter_map(|c| c.get(..6)).collect();
        let title = find(&hd["thumbnailOverlays"], "title").map(text).unwrap_or_default();
        return Some(Tile { id: b.to_owned(), title, ch: String::new(), meta: String::new(), dur: String::new(), live: false, short: false, pct: 0, th: cols.join(" "), start: 0 });
    }
    if let Some(b) = oc["browseEndpoint"]["browseId"].as_str().filter(|b| b.starts_with("VL")) {
        // playlist : couverture = première vidéo, badge « 1 288 vidéos »
        let md = &t["metadata"]["tileMetadataRenderer"];
        let lines: Vec<String> = md["lines"].as_array().into_iter().flatten().map(|l| l["lineRenderer"]["items"].as_array().into_iter().flatten().map(|i| text(&i["lineItemRenderer"]["text"])).filter(|s| !s.trim().is_empty() && s.trim() != "•").collect::<Vec<_>>().join(" • ")).filter(|s| !s.is_empty()).collect();
        let cover = find(&hd["thumbnail"], "url").and_then(|u| u.as_str()).and_then(|u| u.split("/vi/").nth(1)).and_then(|r| r.get(..11)).unwrap_or("").to_owned();
        let count = find(&hd["thumbnailOverlays"], "thumbnailOverlayTimeStatusRenderer").map(|o| text(&o["text"])).unwrap_or_default();
        return Some(Tile { id: b.to_owned(), title: text(&md["title"]), ch: lines.first().cloned().unwrap_or_default(), meta: lines.get(1..).map(|l| l.join(" • ")).unwrap_or_default(), dur: count, live: false, short: false, pct: 0, th: cover, start: 0 });
    }
    // carte verticale seulement pour le style « Shorts » (ailleurs l'appli TV les montre en 16:9)
    let short = t["style"].as_str() == Some("TILE_STYLE_YTLR_SHORTS");
    let chan = oc["browseEndpoint"]["browseId"].as_str().filter(|b| b.len() == 24 && b.starts_with("UC"));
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
    Some(Tile { id, title: text(&md["title"]), ch, meta: lines.join(" • "), dur, live, short, pct, th: String::new(), start })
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
    })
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
                    out.push((Shelf { title, items }, None));
                    return;
                }
                if let Some(sh) = m.get("shelfRenderer") {
                    let title = find(&sh["headerRenderer"], "title").map(text).unwrap_or_default();
                    let mut items = Vec::new();
                    tiles(&sh["content"], &mut items);
                    let cont = find(&sh["content"], "horizontalListRenderer").and_then(next_cont);
                    out.push((Shelf { title, items }, cont));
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

fn browse(tok: &str, body: Value) -> Result<Value, String> {
    call("browse", tok, body)
}

fn call(ep: &str, tok: &str, body: Value) -> Result<Value, String> {
    let mut r = agent()
        .post(&format!("https://www.youtube.com/youtubei/v1/{ep}?prettyPrint=false"))
        .header("Authorization", &format!("Bearer {tok}"))
        .header("User-Agent", TV_UA)
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "7")
        .header("X-Youtube-Client-Version", &tv_ver())
        .header("Origin", "https://www.youtube.com")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    let s = r.body_mut().with_config().limit(16 << 20).read_to_string().map_err(|e| e.to_string())?;
    if st != 200 {
        return Err(format!("{ep} {st} : {}", s.chars().take(300).collect::<String>()));
    }
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn ctx() -> Value {
    json!({"client": {"clientName": "TVHTML5", "clientVersion": tv_ver(), "userAgent": TV_UA, "hl": "fr", "gl": "FR"}})
}

const MAX_PAGES: usize = 4;

fn fetch(a: &Acct) -> Result<Vec<Shelf>, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "browseId": "default"}))?;
    let logged = v["responseContext"]["serviceTrackingParams"].to_string().contains("logged_in\",\"value\":\"1");
    let (mut rows, mut sec) = shelves(&v);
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

/// Accueil du compte, gardé 5 min.
pub fn get(a: &Acct) -> Result<Arc<Vec<Shelf>>, String> {
    if let Some((t, v)) = CACHE.lock().unwrap().get_or_insert_default().get(&a.id) {
        if t.elapsed() < Duration::from_secs(300) {
            return Ok(v.clone());
        }
    }
    let v = Arc::new(fetch(a)?);
    CACHE.lock().unwrap().get_or_insert_default().insert(a.id.clone(), (Instant::now(), v.clone()));
    let ids: Vec<String> = v.iter().flat_map(|s| s.items.iter().take(8)).filter(|t| !t.live).map(|t| t.id.clone()).take(40).collect();
    std::thread::spawn(move || crate::yt::prefetch(ids));
    Ok(v)
}

/// Suggestions sous le lecteur (InnerTube `next`, comme l'appli TV) : rangées de cartes + vidéo lue ensuite.
pub fn next(a: &Acct, id: &str) -> Result<(Vec<Shelf>, Option<String>), String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = call("next", &tok, json!({"context": ctx(), "videoId": id}))?;
    let (rows, _) = shelves(&v);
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
            out.push(Shelf { title: String::new(), items });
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
    let (rows, _) = shelves(&v);
    let n = rows_txt(&rows, &mut o);
    println!("chaîne {ch} « {} » : {} rangées, {n} vidéos en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
    Ok(o)
}

/// Rangées au format texte (« r TAB titre », puis « h TAB id TAB durée TAB direct TAB chaîne TAB méta TAB titre TAB short »).
fn rows_txt(rows: &[(Shelf, Option<String>)], o: &mut String) -> usize {
    let mut n = 0;
    for (sh, _) in rows.iter().filter(|r| !r.0.items.is_empty()) {
        o.push_str(&format!("r\t{}\n", clean(&sh.title)));
        for x in &sh.items {
            n += 1;
            o.push_str(&format!("h\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.id, clean(&x.dur), x.live as u8, clean(&x.ch), clean(&x.meta), clean(&x.title), x.short as u8, x.pct, x.th, x.start));
        }
    }
    n
}

/// Page générique de l'appli TV (Bibliothèque, Historique, À regarder plus tard, playlist…) :
/// « T titre », puis les rangées ; une grille ou une liste de playlist devient des rangées de 3 sans titre.
pub fn page(a: &Acct, b: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "browseId": b}))?;
    let mut o = String::with_capacity(64 << 10);
    let title = find(&v, "entityMetadataRenderer").map(|e| text(&e["title"])).unwrap_or_default();
    if !title.is_empty() {
        o.push_str(&format!("T {}\n", clean(&title)));
    }
    let (mut rows, _) = shelves(&v);
    if rows.iter().all(|r| r.0.items.is_empty()) {
        let mut items = Vec::new();
        if let Some(g) = find(&v, "gridRenderer").or_else(|| find(&v, "playlistVideoListRenderer")) {
            tiles(g, &mut items);
        }
        rows = items.chunks(3).map(|c| (Shelf { title: String::new(), items: c.to_vec() }, None)).collect();
    }
    let n = rows_txt(&rows, &mut o);
    println!("page {b} « {} » : {} rangées, {n} cartes en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
    Ok(o)
}

/// Recherche (InnerTube `search` client TV) : rangées comme l'appli (résultats, déjà regardées…).
pub fn search(a: &Acct, q: &str) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = call("search", &tok, json!({"context": ctx(), "query": q}))?;
    let (rows, _) = shelves(&v);
    let mut o = String::with_capacity(64 << 10);
    let n = rows_txt(&rows, &mut o);
    println!("recherche « {q} » ({}) : {} rangées, {n} cartes en {} ms", a.name, rows.len(), t0.elapsed().as_millis());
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
    for x in v[1].as_array().into_iter().flatten().filter_map(|x| x.as_str()).take(8) {
        o.push_str(&format!("q {}\n", clean(x)));
    }
    Ok(o)
}

/// Page Abonnements de l'appli TV : liste des chaînes (« c TAB genre TAB jeton TAB nom TAB avatar TAB nouveau »,
/// genre all = Tous, ch = chaîne, hdr = intertitre « A-Z »), puis le contenu de « Tous » (+ une page de suite).
pub fn subs_page(a: &Acct) -> Result<String, String> {
    let t0 = Instant::now();
    let tok = acct::token(a)?;
    let v = browse(&tok, json!({"context": ctx(), "browseId": "FEsubscriptions"}))?;
    let nav = find(&v, "tvSecondaryNavRenderer").ok_or("page Abonnements inattendue")?;
    let tabs = nav["sections"][0]["tvSecondaryNavSectionRenderer"]["tabs"].as_array().ok_or("liste des chaînes absente")?;
    let mut o = String::with_capacity(256 << 10);
    let mut all = None;
    for (i, t) in tabs.iter().enumerate() {
        let tr = &t["tabRenderer"];
        let title = clean(tr["title"].as_str().unwrap_or("").trim());
        if i == 0 {
            o.push_str(&format!("c\tall\t\t{title}\t\t0\n"));
            all = Some(&tr["content"]);
            continue;
        }
        match tr["content"]["tvSurfaceContentRenderer"]["continuation"]["reloadContinuationData"]["continuation"].as_str() {
            Some(c) => {
                let th = tr["thumbnail"]["thumbnails"].as_array().and_then(|t| t.last()).and_then(|t| t["url"].as_str()).unwrap_or("");
                let th = if th.starts_with("//") { format!("https:{th}") } else { th.to_owned() };
                let new = tr["presentationStyle"]["style"].as_str() == Some("NEW_CONTENT");
                o.push_str(&format!("c\tch\t{c}\t{title}\t{th}\t{}\n", new as u8));
            }
            None => o.push_str(&format!("c\thdr\t\t{title}\t\t0\n")),
        }
    }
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
    let mut o = String::with_capacity(32 << 10);
    rows_txt(&shelves(&v).0, &mut o);
    Ok(o)
}

// ---------- historique : progression envoyée à YouTube (comme l'appli TV) ----------

struct Watch {
    cpn: String,
    watchtime: String,
    last: f64,
    at: Instant,
}

static WATCH: Mutex<Option<HashMap<String, Watch>>> = Mutex::new(None);

/// Identifiant de lecture (16 caractères, alphabet de YouTube).
fn cpn() -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) ^ 0x9E37_79B9_7F4A_7C15;
    (0..16)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            A[(x & 63) as usize] as char
        })
        .collect()
}

fn ping(tok: &str, url: &str) -> Result<u16, String> {
    let r = agent()
        .get(url)
        .header("Authorization", &format!("Bearer {tok}"))
        .header("User-Agent", TV_UA)
        .header("Origin", "https://www.youtube.com")
        .call()
        .map_err(|e| e.to_string())?;
    Ok(r.status().as_u16())
}

fn embedded_player(tok: &str, id: &str) -> Result<Value, String> {
    let emb = json!({"client": {"clientName": "TVHTML5_SIMPLY_EMBEDDED_PLAYER", "clientVersion": "2.0", "hl": "fr", "gl": "FR"}, "thirdParty": {"embedUrl": "https://www.youtube.com/"}});
    let mut r = agent()
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("Authorization", &format!("Bearer {tok}"))
        .header("Content-Type", "application/json")
        .header("X-Youtube-Client-Name", "85")
        .header("X-Youtube-Client-Version", "2.0")
        .header("Origin", "https://www.youtube.com")
        .send(json!({"context": emb, "videoId": id, "racyCheckOk": true, "contentCheckOk": true}).to_string())
        .map_err(|e| e.to_string())?;
    let body = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

/// Début, progression ou fin d'une lecture : `ev` = start | tick | end, `t` et `len` en secondes.
/// start : « vue » (videostatsPlaybackUrl) ; ensuite : temps regardé (videostatsWatchtimeUrl), qui sert aussi
/// de position de reprise sur les autres appareils.
pub fn watch(a: &Acct, id: &str, ev: &str, t: f64, len: f64) -> Result<String, String> {
    let tok = acct::token(a)?;
    let key = format!("{}/{id}", a.id);
    if ev == "start" {
        // client TV d'abord, client TV intégré en repli
        let v = call("player", &tok, json!({"context": ctx(), "videoId": id, "racyCheckOk": true, "contentCheckOk": true}))?;
        let v = if v["playbackTracking"]["videostatsPlaybackUrl"]["baseUrl"].is_string() {
            v
        } else {
            let ps = v["playabilityStatus"].to_string();
            println!("suivi : client TV {} : {} | clés {:?}", v["playabilityStatus"]["status"], ps.split("\"text\":\"").skip(1).filter_map(|x| x.split('"').next()).collect::<Vec<_>>().join(" | "), v.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()));
            embedded_player(&tok, id)?
        };
        let pt = &v["playbackTracking"];
        let (Some(pb), Some(wt)) = (pt["videostatsPlaybackUrl"]["baseUrl"].as_str(), pt["videostatsWatchtimeUrl"]["baseUrl"].as_str()) else {
            return Err(format!("suivi absent ({} : {})", v["playabilityStatus"]["status"].as_str().unwrap_or("?"), {
                let ps = v["playabilityStatus"].to_string();
                ps.split("\"text\":\"").skip(1).filter_map(|x| x.split('"').next()).collect::<Vec<_>>().join(" | ").chars().take(400).collect::<String>()
            }));
        };
        let c = cpn();
        let st = ping(&tok, &format!("{pb}&ver=2&cpn={c}&cmt={t:.3}&len={len:.3}&fs=0&rtn=0&rt=0"))?;
        println!("historique : vue {id} à {t:.0} s ({st}, compte « {} »)", a.name);
        WATCH.lock().unwrap().get_or_insert_default().insert(key, Watch { cpn: c, watchtime: wt.to_owned(), last: t, at: Instant::now() });
        return Ok(format!("s {st}\n"));
    }
    let (c, wt, last, el) = {
        let g = WATCH.lock().unwrap();
        let w = g.as_ref().and_then(|m| m.get(&key)).ok_or("lecture inconnue")?;
        (w.cpn.clone(), w.watchtime.clone(), w.last, w.at.elapsed().as_secs_f64())
    };
    let state = if ev == "end" { "paused" } else { "playing" };
    let st = ping(&tok, &format!("{wt}&ver=2&cpn={c}&cmt={t:.3}&st={last:.3}&et={t:.3}&len={len:.3}&state={state}&rt={el:.1}&rtn={el:.1}&final={}", (ev == "end") as u8))?;
    println!("historique : {id} {last:.0} → {t:.0} s ({st})");
    let mut g = WATCH.lock().unwrap();
    if let Some(m) = g.as_mut() {
        if ev == "end" {
            m.remove(&key);
        } else if let Some(w) = m.get_mut(&key) {
            w.last = t;
        }
        m.retain(|_, w| w.at.elapsed() < Duration::from_secs(12 * 3600));
    }
    Ok(format!("s {st}\n"))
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

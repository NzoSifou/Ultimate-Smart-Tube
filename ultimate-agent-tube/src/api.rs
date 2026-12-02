//! Fonctions « YouTube complet » via l'API officielle YouTube Data v3 (documentée, stable) :
//! fiche vidéo (description, compteurs, note, chaîne, abonnement), commentaires, page de chaîne,
//! actions (j'aime / je n'aime pas, s'abonner / se désabonner). Les actions ne sont faites qu'à la
//! demande explicite de l'utilisateur (bouton pressé sur la TV).
use crate::acct::{self, Acct, api_get};
use crate::feed::{self, Vid};
use crate::yt::agent;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;

const API: &str = "https://www.googleapis.com/youtube/v3";

/// URL d'avatar par chaîne (pour /v1/avatar)
static AVATARS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn clean(s: &str) -> String {
    s.replace(['\t', '\r'], " ")
}

fn num(v: &Value) -> u64 {
    v.as_str().and_then(|s| s.parse().ok()).or(v.as_u64()).unwrap_or(0)
}

/// Carte d'une vidéo de l'API officielle (vidéos tendance de l'accueil invité).
pub fn popular_tile(it: &Value) -> Option<crate::home::Tile> {
    let id = it["id"].as_str()?.to_owned();
    let sn = &it["snippet"];
    let views = num(&it["statistics"]["viewCount"]);
    let v = match views {
        0..1000 => format!("{views} vues"),
        1000..1_000_000 => format!("{} k vues", views / 1000),
        _ => format!("{},{} M de vues", views / 1_000_000, views % 1_000_000 / 100_000),
    };
    let live = sn["liveBroadcastContent"].as_str() == Some("live");
    Some(crate::home::Tile {
        id,
        title: clean(sn["localized"]["title"].as_str().or(sn["title"].as_str()).unwrap_or("")).replace('\n', " "),
        ch: clean(sn["channelTitle"].as_str().unwrap_or("")),
        meta: v.replace(".", " "),
        dur: if live { String::new() } else { iso_dur(it["contentDetails"]["duration"].as_str().unwrap_or("")) },
        live,
        short: false,
        pct: 0,
        th: String::new(),
        start: 0,
        badges: String::new(),
    })
}

/// "PT1H2M3S" -> "1:02:03"
fn iso_dur(s: &str) -> String {
    let (mut h, mut m, mut sec, mut n) = (0u64, 0u64, 0u64, 0u64);
    for c in s.chars() {
        match c {
            '0'..='9' => n = n * 10 + c.to_digit(10).unwrap() as u64,
            'H' => (h, n) = (n, 0),
            'M' => (m, n) = (n, 0),
            'S' => (sec, n) = (n, 0),
            _ => n = 0,
        }
    }
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

/// "2026-11-16T10:00:03Z" -> secondes Unix
fn ts(s: &str) -> i64 {
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (y, mo, d) = (n(0, 4), n(5, 7), n(8, 10));
    let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    (era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468) * 86400 + n(11, 13) * 3600 + n(14, 16) * 60 + n(17, 19)
}

fn send(method: &str, url: &str, tok: &str, body: Option<Value>) -> Result<u16, String> {
    let auth = format!("Bearer {tok}");
    let r = match method {
        "DELETE" => agent().delete(url).header("Authorization", &auth).call(),
        _ => match body {
            Some(b) => agent().post(url).header("Authorization", &auth).header("Content-Type", "application/json").send(b.to_string()),
            None => agent().post(url).header("Authorization", &auth).header("Content-Length", "0").send_empty(),
        },
    };
    let mut r = r.map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    if st >= 400 {
        let s = r.body_mut().read_to_string().unwrap_or_default();
        return Err(format!("API {st} : {}", s.chars().take(200).collect::<String>()));
    }
    Ok(st)
}

/// Abonné ? Page de la chaîne (client TV) d'abord, l'API Data en secours.
fn is_subbed(tok: &str, ch: &str) -> Result<bool, String> {
    match crate::home::subscribed(tok, ch) {
        Some(b) => Ok(b),
        None => Ok(subscription_id(tok, ch)?.is_some()),
    }
}

fn subscription_id(tok: &str, ch: &str) -> Result<Option<String>, String> {
    let v = api_get(&format!("{API}/subscriptions?part=id&mine=true&forChannelId={ch}"), tok)?;
    Ok(v["items"][0]["id"].as_str().map(str::to_owned))
}

pub(crate) fn channel_info(tok: &str, ch: &str, parts: &str) -> Result<Value, String> {
    let v = api_get(&format!("{API}/channels?part={parts}&id={ch}&hl=fr"), tok)?;
    let c = v["items"][0].clone();
    if let Some(u) = c["snippet"]["thumbnails"]["medium"]["url"].as_str().or(c["snippet"]["thumbnails"]["default"]["url"].as_str()) {
        AVATARS.lock().unwrap().get_or_insert_default().insert(ch.to_owned(), u.to_owned());
    }
    Ok(c)
}

/// Fiche d'une vidéo : lignes « clé valeur », la description en lignes « D … ».
pub fn video(a: &Acct, id: &str) -> Result<String, String> {
    let tok = acct::token(a)?;
    let v = api_get(&format!("{API}/videos?part=snippet,statistics&id={id}&hl=fr"), &tok)?;
    let it = &v["items"][0];
    let sn = &it["snippet"];
    let ch = sn["channelId"].as_str().ok_or("vidéo introuvable")?.to_owned();
    let st = &it["statistics"];
    let c = channel_info(&tok, &ch, "snippet,statistics")?;
    let (rating, subbed) = if tok.is_empty() {
        ("none".to_owned(), false)
    } else {
        (api_get(&format!("{API}/videos/getRating?id={id}"), &tok)?["items"][0]["rating"].as_str().unwrap_or("none").to_owned(), is_subbed(&tok, &ch)?)
    };
    let mut o = format!(
        "t {}\nc {}\nn {}\ns {}\nS {}\nv {}\nl {}\nr {}\np {}\n",
        clean(sn["localized"]["title"].as_str().or(sn["title"].as_str()).unwrap_or("")).replace('\n', " "),
        ch,
        clean(c["snippet"]["title"].as_str().unwrap_or("")).replace('\n', " "),
        num(&c["statistics"]["subscriberCount"]),
        subbed as u8,
        num(&st["viewCount"]),
        num(&st["likeCount"]),
        rating,
        ts(sn["publishedAt"].as_str().unwrap_or("")),
    );
    // vidéo de sa propre chaîne : pas de bouton S'abonner
    if a.id == ch {
        o.push_str("O 1
");
    }
    // nombre de commentaires et @identifiant de la chaîne (fiche façon appli TV)
    o.push_str(&format!("m {}\nh {}\n", num(&st["commentCount"]), clean(c["snippet"]["customUrl"].as_str().unwrap_or(""))));
    // catégorie (10 = Musique) : mode audio seul proposé pour les musiques
    o.push_str(&format!("k {}\n", sn["categoryId"].as_str().unwrap_or("")));
    for l in sn["localized"]["description"].as_str().or(sn["description"].as_str()).unwrap_or("").lines() {
        o.push_str("D ");
        o.push_str(&clean(l));
        o.push('\n');
    }
    Ok(o)
}

/// Commentaires (les plus pertinents d'abord) : « m TAB auteur TAB j'aime TAB date TAB réponses TAB texte », puis « n jeton ».
/// Commentaires du compte sur chaque vidéo (compte, vidéo → identifiants), gardés pour toujours
/// (data/mycomments.txt) : comme sur YouTube, on voit toujours les siens en tête, même des années après.
static MINE: Mutex<Option<HashMap<(String, String), Vec<String>>>> = Mutex::new(None);
const MINE_F: &str = "data/mycomments.txt";

fn mine_load() {
    let mut g = MINE.lock().unwrap();
    if g.is_none() {
        let mut m: HashMap<(String, String), Vec<String>> = HashMap::new();
        for l in std::fs::read_to_string(MINE_F).unwrap_or_default().lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() == 3 {
                m.entry((f[0].to_owned(), f[1].to_owned())).or_default().push(f[2].to_owned());
            }
        }
        *g = Some(m);
    }
}

/// Ajoute (ou retire) des commentaires du compte ; le fichier est réécrit si la liste change.
fn mine_update(acct: &str, v: &str, add: &[String], del: &[String]) -> Vec<String> {
    mine_load();
    let mut g = MINE.lock().unwrap();
    let m = g.as_mut().unwrap();
    let e = m.entry((acct.to_owned(), v.to_owned())).or_default();
    let before = e.clone();
    for c in add.iter().rev() {
        if !c.is_empty() && !e.contains(c) {
            e.insert(0, c.clone());
        }
    }
    e.retain(|c| !del.contains(c));
    let out = e.clone();
    if out != before {
        let s: String = m.iter().flat_map(|((a, v), ids)| ids.iter().map(move |c| format!("{a}\t{v}\t{c}\n"))).collect();
        let _ = std::fs::write(MINE_F, s);
    }
    out
}

/// Commentaire publié depuis la TV : gardé tout de suite (identifiant donné par YouTube).
pub fn my_comment(a: &Acct, v: &str, cid: &str, _text: &str) {
    mine_update(&a.id, v, &[cid.to_owned()], &[]);
}

/// Ligne « m » d'un fil de commentaires de l'API.
fn thread_line(it: &Value) -> String {
    let c = &it["snippet"]["topLevelComment"]["snippet"];
    format!(
        "m\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        clean(c["authorDisplayName"].as_str().unwrap_or("")).replace('\n', " "),
        num(&c["likeCount"]),
        ts(c["publishedAt"].as_str().unwrap_or("")),
        num(&it["snippet"]["totalReplyCount"]),
        clean(c["textDisplay"].as_str().unwrap_or("")).replace('\n', " ⏎ "),
        clean(c["authorProfileImageUrl"].as_str().unwrap_or("")),
        it["id"].as_str().unwrap_or("")
    )
}

pub fn comments(a: &Acct, dev: &str, id: &str, page: &str) -> Result<String, String> {
    // lecture des commentaires : l'autorisation OAuth « appareil » ne la permet pas (youtube.force-ssl refusé),
    // les commentaires étant publics, une clé d'API du projet suffit (secrets/api_key.txt)
    let key = std::fs::read_to_string("secrets/api_key.txt").map(|k| k.trim().to_owned()).unwrap_or_default();
    if key.is_empty() {
        return Err("commentaires : clé d'API absente (secrets/api_key.txt)".into());
    }
    let pt = if page.is_empty() { String::new() } else { format!("&pageToken={page}") };
    let get = |q: &str| -> Result<Value, String> {
        let mut r = agent().get(&format!("{API}/commentThreads?part=snippet&textFormat=plainText&key={key}&{q}")).call().map_err(|e| e.to_string())?;
        let st = r.status().as_u16();
        let body = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        if st >= 400 {
            return Err(format!("commentaires : {}", v["error"]["message"].as_str().unwrap_or("erreur")));
        }
        Ok(v)
    };
    // première page : les commentaires du compte vus sur le site (session web, en parallèle)
    let web = if page.is_empty() {
        let (dev, id, me) = (dev.to_owned(), id.to_owned(), a.id.clone());
        Some(std::thread::spawn(move || crate::history::own_web_comments(&dev, &id, &me)))
    } else {
        None
    };
    let v = get(&format!("videoId={id}&maxResults=25&order=relevance{pt}"))?;
    let mut o = String::new();
    let items: Vec<&Value> = v["items"].as_array().map(|x| x.iter().collect()).unwrap_or_default();
    let me = |it: &&Value| it["snippet"]["topLevelComment"]["snippet"]["authorChannelId"]["value"].as_str() == Some(a.id.as_str());
    let seen: Vec<String> = items.iter().filter(|it| me(it)).filter_map(|it| it["id"].as_str().map(str::to_owned)).collect();
    let web: Vec<String> = web.and_then(|h| h.join().ok()).unwrap_or_default();
    let mine = mine_update(&a.id, id, &[web, seen].concat(), &[]);
    let mut first: Vec<&Value> = Vec::new();
    let mut rest: Vec<&Value> = Vec::new();
    for it in items {
        let tid = it["id"].as_str().unwrap_or("");
        if mine.iter().any(|m| m == tid) {
            // les siens : en tête sur la première page, plus ensuite
            if page.is_empty() {
                first.push(it);
            }
        } else {
            rest.push(it);
        }
    }
    if page.is_empty() {
        // les siens absents de cette page : demandés par identifiant (supprimés : oubliés)
        let missing: Vec<&String> = mine.iter().filter(|m| !first.iter().any(|it| it["id"].as_str() == Some(m.as_str()))).take(20).collect();
        if !missing.is_empty() {
            let ids: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
            if let Ok(x) = get(&format!("id={}", ids.join(","))) {
                let got: Vec<Value> = x["items"].as_array().cloned().unwrap_or_default();
                let gone: Vec<String> = missing.iter().filter(|m| !got.iter().any(|g| g["id"].as_str() == Some(m.as_str()))).map(|m| (*m).clone()).collect();
                if !gone.is_empty() {
                    mine_update(&a.id, id, &[], &gone);
                }
                for g in &got {
                    o.push_str(&thread_line(g));
                }
            }
        }
    }
    let mut out = String::new();
    for it in first {
        out.push_str(&thread_line(it));
    }
    out.push_str(&o);
    for it in rest {
        out.push_str(&thread_line(it));
    }
    let mut o = out;
    if let Some(n) = v["nextPageToken"].as_str() {
        o.push_str(&format!("n {n}\n"));
    }
    Ok(o)
}

/// Réponses à un commentaire (API officielle, clé du projet), plus anciennes d'abord comme l'appli TV.
pub fn replies(id: &str, page: &str) -> Result<String, String> {
    let key = std::fs::read_to_string("secrets/api_key.txt").map(|k| k.trim().to_owned()).unwrap_or_default();
    if key.is_empty() {
        return Err("réponses : clé d'API absente".into());
    }
    let pt = if page.is_empty() { String::new() } else { format!("&pageToken={page}") };
    let mut r = agent()
        .get(&format!("{API}/comments?part=snippet&parentId={id}&maxResults=100&textFormat=plainText&key={key}{pt}"))
        .call()
        .map_err(|e| e.to_string())?;
    let st = r.status().as_u16();
    let body = r.body_mut().with_config().limit(8 << 20).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    if st >= 400 {
        return Err(format!("réponses : {}", v["error"]["message"].as_str().unwrap_or("erreur")));
    }
    let mut o = String::new();
    for it in v["items"].as_array().into_iter().flatten() {
        let c = &it["snippet"];
        o.push_str(&format!(
            "m\t{}\t{}\t{}\t0\t{}\t{}\t{}\n",
            clean(c["authorDisplayName"].as_str().unwrap_or("")).replace('\n', " "),
            num(&c["likeCount"]),
            ts(c["publishedAt"].as_str().unwrap_or("")),
            clean(c["textDisplay"].as_str().unwrap_or("")).replace('\n', " ⏎ "),
            clean(c["authorProfileImageUrl"].as_str().unwrap_or("")),
            it["id"].as_str().unwrap_or(""),
        ));
    }
    if let Some(n) = v["nextPageToken"].as_str() {
        o.push_str(&format!("n {n}\n"));
    }
    Ok(o)
}

/// Note : like / dislike / none.
pub fn rate(a: &Acct, id: &str, r: &str) -> Result<String, String> {
    if !matches!(r, "like" | "dislike" | "none") {
        return Err("note invalide".into());
    }
    let tok = acct::token(a)?;
    send("POST", &format!("{API}/videos/rate?id={id}&rating={r}"), &tok, None)?;
    println!("note « {r} » sur {id} (compte « {} »)", a.name);
    Ok(format!("r {r}\n"))
}

/// Motifs de signalement (API officielle, en français) : « r id TAB libellé » puis « s parent TAB id TAB libellé »
/// pour les motifs secondaires. Gardés 24 h.
pub fn abuse_reasons(a: &Acct) -> Result<String, String> {
    static C: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);
    if let Some((t, s)) = C.lock().unwrap().as_ref() {
        if t.elapsed() < std::time::Duration::from_secs(86400) {
            return Ok(s.clone());
        }
    }
    let tok = acct::token(a)?;
    let v = api_get(&format!("{API}/videoAbuseReportReasons?part=snippet&hl=fr"), &tok)?;
    // l'API répond en anglais malgré hl : libellés français pour les motifs connus
    let fr = |id: &str, en: &str| -> String {
        match id {
            "N" => "Contenu à caractère sexuel",
            "V" => "Contenu violent, haineux ou dangereux",
            "35" => "Incitation à la violence ou à la haine",
            "38" => "Suicide ou automutilation",
            "39" => "Médicaments ou consommation de drogues",
            "41" => "Violence explicite",
            "43" => "Armes",
            "44" => "Sécurité numérique",
            "40" => "Autres actes violents, haineux ou dangereux",
            "C" => "Maltraitance d'enfants",
            "M" => "Désinformation médicale",
            "E" => "Extrémisme violent",
            "H" => "Harcèlement ou intimidation",
            "S" => "Spam ou contenu trompeur",
            "L" => "Problème juridique",
            _ => en,
        }
        .to_owned()
    };
    let mut o = String::new();
    for it in v["items"].as_array().into_iter().flatten() {
        let id = it["id"].as_str().unwrap_or("");
        o.push_str(&format!("r {id}\t{}\n", clean(&fr(id, it["snippet"]["label"].as_str().unwrap_or("")))));
        for s in it["snippet"]["secondaryReasons"].as_array().into_iter().flatten() {
            let sid = s["id"].as_str().unwrap_or("");
            o.push_str(&format!("s {id}\t{sid}\t{}\n", clean(&fr(sid, s["label"].as_str().unwrap_or("")))));
        }
    }
    *C.lock().unwrap() = Some((std::time::Instant::now(), o.clone()));
    Ok(o)
}

/// Signale une vidéo à YouTube (motif, motif secondaire facultatif).
pub fn report(a: &Acct, id: &str, r: &str, s: &str) -> Result<String, String> {
    let tok = acct::token(a)?;
    let mut b = json!({"videoId": id, "reasonId": r, "language": "fr"});
    if !s.is_empty() {
        b["secondaryReasonId"] = json!(s);
    }
    send("POST", &format!("{API}/videos/reportAbuse"), &tok, Some(b))?;
    println!("signalement de {id} : motif {r} {s} (compte « {} »)", a.name);
    Ok("ok\n".into())
}

/// S'abonner (on) / se désabonner.
pub fn subscribe(a: &Acct, ch: &str, on: bool) -> Result<String, String> {
    let tok = acct::token(a)?;
    if crate::home::set_subscribed(&tok, ch, on).is_ok() {
        println!("abonnement {} à {ch} (compte « {} »)", if on { "ajouté" } else { "retiré" }, a.name);
        return Ok(format!("S {}
", on as u8));
    }
    let cur = subscription_id(&tok, ch)?;
    match (on, cur) {
        (true, None) => {
            send("POST", &format!("{API}/subscriptions?part=snippet"), &tok, Some(json!({"snippet": {"resourceId": {"kind": "youtube#channel", "channelId": ch}}})))?;
        }
        (false, Some(sid)) => {
            send("DELETE", &format!("{API}/subscriptions?id={sid}"), &tok, None)?;
        }
        _ => {}
    }
    println!("abonnement {} à {ch} (compte « {} »)", if on { "ajouté" } else { "retiré" }, a.name);
    Ok(format!("S {}\n", on as u8))
}

/// Page de chaîne : en-tête puis vidéos récentes (mêmes lignes « f » que /v1/subs, + durée).
pub fn channel(a: &Acct, ch: &str) -> Result<String, String> {
    let tok = acct::token(a)?;
    let c = channel_info(&tok, ch, "snippet,statistics,contentDetails")?;
    let name = clean(c["snippet"]["title"].as_str().unwrap_or("")).replace('\n', " ");
    let up = c["contentDetails"]["relatedPlaylists"]["uploads"].as_str().ok_or("chaîne introuvable")?.to_owned();
    let subbed = is_subbed(&tok, ch)?;
    let mut o = format!(
        "n {name}\ns {}\nS {}\nk {}\nh {}\n",
        num(&c["statistics"]["subscriberCount"]),
        subbed as u8,
        num(&c["statistics"]["videoCount"]),
        clean(c["snippet"]["customUrl"].as_str().unwrap_or("")),
    );
    let pl = api_get(&format!("{API}/playlistItems?part=snippet&playlistId={up}&maxResults=50"), &tok)?;
    let mut vids: Vec<Vid> = Vec::new();
    for it in pl["items"].as_array().into_iter().flatten() {
        let s = &it["snippet"];
        if let Some(id) = s["resourceId"]["videoId"].as_str() {
            vids.push(Vid { id: id.to_owned(), ts: ts(s["publishedAt"].as_str().unwrap_or("")), views: 0, ch: name.clone(), title: s["title"].as_str().unwrap_or("").to_owned(), short: false });
        }
    }
    // vues et durées : 1 requête pour 50 vidéos
    let ids: Vec<&str> = vids.iter().map(|v| v.id.as_str()).collect();
    let mut dur: HashMap<String, String> = HashMap::new();
    if !ids.is_empty() {
        let d = api_get(&format!("{API}/videos?part=statistics,contentDetails&id={}", ids.join(",")), &tok)?;
        for it in d["items"].as_array().into_iter().flatten() {
            let id = it["id"].as_str().unwrap_or("");
            if let Some(v) = vids.iter_mut().find(|v| v.id == id) {
                v.views = num(&it["statistics"]["viewCount"]);
            }
            dur.insert(id.to_owned(), iso_dur(it["contentDetails"]["duration"].as_str().unwrap_or("")));
        }
    }
    feed::mark_shorts(&mut vids);
    for v in &vids {
        o.push_str(&format!(
            "f\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            v.id,
            v.ts,
            v.views,
            clean(&v.ch),
            clean(&v.title).replace('\n', " "),
            v.short as u8,
            dur.get(&v.id).map(String::as_str).unwrap_or("")
        ));
    }
    println!("chaîne « {name} » : {} vidéos", vids.len());
    Ok(o)
}

/// Avatar de chaîne (JPEG 176x176), d'après l'URL vue lors d'une fiche vidéo / chaîne.
pub fn avatar(a: &Acct, ch: &str) -> Result<Vec<u8>, String> {
    let u = AVATARS.lock().unwrap().get_or_insert_default().get(ch).cloned();
    let u = match u {
        Some(u) => u,
        None => {
            let tok = acct::token(a)?;
            let found = channel_info(&tok, ch, "snippet").ok().and_then(|_| AVATARS.lock().unwrap().get_or_insert_default().get(ch).cloned());
            match found {
                Some(u) => u,
                // compte de la TV sans chaîne YouTube : photo de son compte Google
                None => {
                    let acc = acct::accounts().into_iter().find(|x| x.id == ch).ok_or("avatar introuvable")?;
                    let u = crate::home::account_ids(&acc)?.photo.ok_or("avatar introuvable")?;
                    AVATARS.lock().unwrap().get_or_insert_default().insert(ch.to_owned(), u.clone());
                    u
                }
            }
        }
    };
    square_jpeg(&u)
}

/// Avatar quelconque (auteurs des commentaires) : uniquement les serveurs d'images de profil de Google.
pub fn img(u: &str, w: u32, h: u32) -> Result<Vec<u8>, String> {
    if u.starts_with("https://i.ytimg.com/vi/") && w <= 336 && !u.contains(['\r', '\n', ' ']) {
        // miniature de chapitre : recadrée au centre en 336×188 (certaines sont en 4:3 avec bandes noires)
        return sized_jpeg(u, 336, 188);
    }
    // images de l'appli TV officielle (fond de l'écran de connexion…) : telles quelles
    if (u.starts_with("https://i.ytimg.com/sb/") || u.starts_with("https://www.gstatic.com/ytlr/img/")) && !u.contains(['\r', '\n', ' ']) {
        // planche de miniatures : telle quelle (JPEG de YouTube)
        let mut r = agent().get(u).call().map_err(|e| e.to_string())?;
        return r.body_mut().with_config().limit(4 << 20).read_to_vec().map_err(|e| e.to_string());
    }
    // couvertures de playlists (i.ytimg.com/pl_c/…, i9.ytimg.com/s_p/…) et avatars
    let ok = ["https://yt3.ggpht.com/", "https://yt3.googleusercontent.com/", "https://i.ytimg.com/", "https://i9.ytimg.com/", "https://music.youtube.com/image/", "https://lh3.googleusercontent.com/"].iter().any(|p| u.starts_with(p));
    if !ok || u.contains(['\r', '\n', ' ']) {
        return Err("adresse d'image refusée".into());
    }
    sized_jpeg(u, w, h)
}

fn square_jpeg(u: &str) -> Result<Vec<u8>, String> {
    sized_jpeg(u, 176, 176)
}

/// Télécharge une image et la renvoie en JPEG w×h (recadrée au centre si les proportions diffèrent).
fn sized_jpeg(u: &str, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut r = agent().get(u).call().map_err(|e| e.to_string())?;
    let b = r.body_mut().with_config().limit(4 << 20).read_to_vec().map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&b).map_err(|e| e.to_string())?;
    let rgb = img.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

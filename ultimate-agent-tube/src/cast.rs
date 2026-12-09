//! Cast depuis l'appli YouTube du téléphone : la TV est un « écran » du protocole Lounge de YouTube.
//! Le serveur tient la session avec YouTube (bind longue durée) pour chaque TV et lui relaie les commandes
//! en lignes simples (/v1/cast/poll) ; la TV renvoie son état (/v1/cast/state), retransmis aux téléphones.
//! Découverte sur le réseau (DIAL) : faite par la TV, qui transmet ici le code d'association reçu.
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use ureq::Agent;

const BASE: &str = "https://www.youtube.com/api/lounge";
/// Nom d'appli de l'écran : celui de l'appli YouTube officielle sur TV (le téléphone en déduit ce qu'il propose)
const APP: &str = "lb-v4";
/// Capacités de l'écran : celles de l'appli YouTube officielle sur cette TV (lues dans son « loungeStatus »),
/// plus « vsp » (vitesse). Sans elles, le téléphone grise qualité (« svq »), volume stable, file d'attente…
const CAPS: &str = "dsp%2Cdpa%2Cmic%2Cntb%2Cvsp%2Cads%2Casw%2Capw%2Cpas%2Cdcn%2Cdcp%2Cdrq%2Csvq%2Csads%2Cque%2Cmus";

fn agent() -> &'static Agent {
    static A: OnceLock<Agent> = OnceLock::new();
    A.get_or_init(|| {
        Agent::config_builder()
            .ip_family(ureq::config::IpFamily::Ipv4Only)
            // écoute longue : YouTube garde la requête ouverte plusieurs minutes
            .timeout_global(Some(Duration::from_secs(600)))
            .timeout_connect(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .into()
    })
}

#[derive(Default)]
struct St {
    screen: String,
    uuid: String,
    name: String,
    token: String,
    token_at: Option<Instant>,
    sid: String,
    gsid: String,
    rid: u64,
    aid: i64,
    ofs: u64,
    /// commandes pour la TV
    cmds: VecDeque<String>,
    last_poll: Option<Instant>,
    running: bool,
    stop: bool,
    /// état de la TV : (vidéo, position s, durée s, état, indice)
    now: (String, f64, f64, i32, i64),
    list_id: String,
    remotes: Vec<String>,
    /// volume de la TV (%), sous-titres affichés (langue, vide : aucun), vitesse de lecture
    vol: u32,
    cc: String,
    /// sous-titres générés automatiquement (vss_id « a.fr » au lieu de « .fr »)
    cc_asr: bool,
    /// choix du téléphone récent : l'état de la TV ne le contredit pas tout de suite (piste pas encore chargée)
    cc_at: Option<Instant>,
    speed: f64,
    /// lecture en boucle ; qualité (hauteur, 0 auto) et qualités proposées
    looping: bool,
    /// mode de boucle tel que le téléphone l'a nommé (« LOOP_MODE_SINGLE »…), renvoyé tel quel
    loop_mode: String,
    qual: u32,
    quals: String,
}

struct Screen {
    st: Mutex<St>,
    cv: Condvar,
}

static SCREENS: Mutex<Option<HashMap<String, Arc<Screen>>>> = Mutex::new(None);

fn path(dev: &str) -> String {
    format!("data/cast_{dev}.txt")
}

fn rnd() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let mut x = t.as_nanos() as u64 ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^ (x >> 29)
}

fn zx() -> String {
    format!("{:012x}", rnd() & 0xffff_ffff_ffff)
}

fn new_screen_id() -> Result<String, String> {
    let mut r = agent().get(&format!("{BASE}/pairing/generate_screen_id")).call().map_err(|e| e.to_string())?;
    let s = r.body_mut().read_to_string().map_err(|e| e.to_string())?.trim().to_owned();
    if s.is_empty() || s.len() > 200 || s.contains(['<', ' ']) {
        return Err(format!("identifiant d'écran invalide : {}", &s[..s.len().min(80)]));
    }
    Ok(s)
}

/// Écran de cette TV (créé au besoin, gardé dans data/cast_<dev>.txt : identifiant d'écran, uuid).
fn screen(dev: &str) -> Result<Arc<Screen>, String> {
    if let Some(s) = SCREENS.lock().unwrap().get_or_insert_default().get(dev) {
        return Ok(s.clone());
    }
    let saved = std::fs::read_to_string(path(dev)).unwrap_or_default();
    let mut l = saved.lines();
    let (mut sid, mut uuid) = (l.next().unwrap_or("").to_owned(), l.next().unwrap_or("").to_owned());
    if sid.is_empty() {
        sid = new_screen_id()?;
        uuid = format!("{:016x}{:016x}", rnd(), rnd() ^ 0x5555);
        let _ = std::fs::write(path(dev), format!("{sid}\n{uuid}\n"));
        println!("cast {dev} : nouvel écran {sid}");
    }
    let s = Arc::new(Screen { st: Mutex::new(St { screen: sid, uuid, rid: 41000 + rnd() % 8000, aid: 3, vol: 50, speed: 1.0, ..Default::default() }), cv: Condvar::new() });
    SCREENS.lock().unwrap().get_or_insert_default().insert(dev.to_owned(), s.clone());
    Ok(s)
}

fn token(s: &Screen) -> Result<String, String> {
    let sid = {
        let g = s.st.lock().unwrap();
        if g.token_at.is_some_and(|t| t.elapsed() < Duration::from_secs(6 * 3600)) && !g.token.is_empty() {
            return Ok(g.token.clone());
        }
        g.screen.clone()
    };
    let mut r = agent().post(&format!("{BASE}/pairing/get_lounge_token_batch")).send_form([("screen_ids", sid.as_str())]).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&r.body_mut().read_to_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let t = v["screens"][0]["loungeToken"].as_str().ok_or("pas de jeton lounge")?.to_owned();
    let mut g = s.st.lock().unwrap();
    g.token = t.clone();
    g.token_at = Some(Instant::now());
    Ok(t)
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

const DEVINFO: &str = r#"{"brand":"Xiaomi","model":"Ultimate Smart Tube","year":0,"os":"Android","osVersion":"10","chipset":"","clientName":"TVHTML5","clientVersion":"7.20261123.19.00","dialAdditionalDataSupportLevel":"unsupported","mdxDialServerType":"MDX_DIAL_SERVER_TYPE_UNKNOWN"}"#;

/// Paramètres de bind : 0 ouverture de session, 1 envoi, 2 écoute.
fn bind_url(g: &mut St, kind: u8) -> String {
    let mut u = format!(
        "{BASE}/bc/bind?device=LOUNGE_SCREEN&id={}&obfuscatedGaiaId=&name={}&app={APP}&theme=cl&capabilities={CAPS}&cst=m&mdxVersion=2&loungeIdToken={}&VER=8&v=2&zx={}&t=1",
        enc(&g.uuid),
        enc(&g.name),
        enc(&g.token),
        zx()
    );
    match kind {
        0 => {
            u.push_str(&format!("&deviceInfo={}&RID={}&CVER=1", enc(DEVINFO), g.rid));
            g.rid += 1;
        }
        1 => {
            u.push_str(&format!("&deviceInfo={}&SID={}&RID={}&AID={}&gsessionid={}", enc(DEVINFO), enc(&g.sid), g.rid, g.aid, enc(&g.gsid)));
            g.rid += 1;
        }
        _ => u.push_str(&format!("&RID=rpc&SID={}&CI=0&AID={}&gsessionid={}&TYPE=xmlhttp", enc(&g.sid), g.aid, enc(&g.gsid))),
    }
    u
}

/// Envoie des messages aux téléphones : (nom, [(clé, valeur)]).
fn send(s: &Screen, msgs: &[(&str, Vec<(&str, String)>)]) {
    // comme l'appli officielle : le mode de boucle accompagne toujours le mode de la liste
    // (onLoopModeChanged, LOOP_MODE_ONE / ALL / OFF : la boucle du téléphone s'appuie dessus)
    let extra;
    let msgs = if msgs.iter().any(|m| m.0 == "onPlaylistModeChanged") && !msgs.iter().any(|m| m.0 == "onLoopModeChanged") {
        let lm = loop_msg(&s.st.lock().unwrap());
        extra = msgs.iter().cloned().chain(std::iter::once(lm)).collect::<Vec<_>>();
        &extra[..]
    } else {
        msgs
    };
    let (url, form) = {
        let mut g = s.st.lock().unwrap();
        if g.sid.is_empty() {
            return;
        }
        let url = bind_url(&mut g, 1);
        let mut f: Vec<(String, String)> = vec![("count".into(), msgs.len().to_string()), ("ofs".into(), g.ofs.to_string())];
        for (i, (name, kv)) in msgs.iter().enumerate() {
            f.push((format!("req{i}__sc"), name.to_string()));
            for (k, v) in kv {
                f.push((format!("req{i}_{k}"), v.clone()));
            }
        }
        g.ofs += msgs.len() as u64;
        (url, f)
    };
    let body: String = form.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    match agent().post(&url).header("Content-Type", "application/x-www-form-urlencoded").send(body) {
        Ok(r) if r.status().as_u16() >= 400 => println!("cast : envoi {} : HTTP {}", msgs.first().map_or("", |m| m.0), r.status()),
        Err(e) => println!("cast : envoi : {e}"),
        _ => {}
    }
}

fn now_playing(g: &St) -> Vec<(&'static str, String)> {
    let (v, t, d, st, i) = &g.now;
    if v.is_empty() {
        return vec![];
    }
    let mut kv = vec![
        ("videoId", v.clone()),
        ("currentTime", format!("{t:.3}")),
        ("duration", format!("{d:.3}")),
        ("cpn", "ust".into()),
        ("loadedTime", format!("{d:.3}")),
        ("state", st.to_string()),
        ("seekableStartTime", "0".into()),
        ("seekableEndTime", format!("{d:.3}")),
        // champs de l'appli officielle (lus dans son nowPlaying) : sans eux le téléphone croit la vidéo non lisible
        // et grise ses réglages (qualité…)
        ("playabilityStatus", "OK".into()),
        ("allowLike", "true".into()),
        ("allowDislike", "true".into()),
        ("allowComment", "true".into()),
        ("allowSubscribe", "true".into()),
        ("allowYouChat", "false".into()),
    ];
    if !g.list_id.is_empty() {
        kv.push(("listId", g.list_id.clone()));
        kv.push(("currentIndex", i.to_string()));
    }
    kv
}

fn state_change(g: &St) -> Vec<(&'static str, String)> {
    let (_, t, d, st, _) = &g.now;
    vec![
        ("state", st.to_string()),
        ("currentTime", format!("{t:.3}")),
        ("duration", format!("{d:.3}")),
        ("cpn", "ust".into()),
        ("loadedTime", format!("{d:.3}")),
        ("seekableStartTime", "0".into()),
        ("seekableEndTime", format!("{d:.3}")),
        ("playabilityStatus", "OK".into()),
    ]
}

fn push(s: &Screen, cmd: String) {
    let mut g = s.st.lock().unwrap();
    if g.cmds.len() > 50 {
        g.cmds.pop_front();
    }
    g.cmds.push_back(cmd);
    s.cv.notify_all();
}

fn field(p: &Value, k: &str) -> String {
    match &p[k] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

fn vol_msg(g: &St) -> (&'static str, Vec<(&'static str, String)>) {
    ("onVolumeChanged", vec![("volume", g.vol.to_string()), ("muted", (g.vol == 0).to_string())])
}

/// Sous-titres affichés, au format de l'appli TV (comme SmartTube : vss_id et langue obligatoires, sinon le
/// téléphone croit l'essai raté et les recoupe).
fn cc_msg(g: &St) -> (&'static str, Vec<(&'static str, String)>) {
    if g.cc.is_empty() {
        return ("onSubtitlesTrackChanged", vec![("videoId", g.now.0.clone())]);
    }
    let vss = format!("{}.{}", if g.cc_asr { "a" } else { "" }, g.cc);
    (
        "onSubtitlesTrackChanged",
        vec![
            ("videoId", g.now.0.clone()),
            ("trackName", String::new()),
            ("languageCode", g.cc.clone()),
            ("sourceLanguageCode", g.cc.clone()),
            ("languageName", g.cc.clone()),
            ("kind", if g.cc_asr { "asr".into() } else { String::new() }),
            ("vss_id", vss),
        ],
    )
}

/// Lecture en boucle (capacité « mlm » de l'écran : le téléphone envoie « loopMode » avec la liste et attend
/// « onLoopModeChanged », comme dans la télécommande web de YouTube).
/// Mode de boucle, valeurs de l'appli officielle : LOOP_MODE_ONE (vidéo), LOOP_MODE_ALL (liste), LOOP_MODE_OFF.
fn loop_msg(g: &St) -> (&'static str, Vec<(&'static str, String)>) {
    let m = if !g.looping {
        "LOOP_MODE_OFF"
    } else if g.loop_mode == "LOOP_MODE_ALL" {
        "LOOP_MODE_ALL"
    } else {
        "LOOP_MODE_ONE"
    };
    ("onLoopModeChanged", vec![("loopMode", m.to_owned())])
}

fn mode_msg(g: &St) -> (&'static str, Vec<(&'static str, String)>) {
    // comme l'appli officielle : mode de la liste (boucle, lecture aléatoire)
    ("onPlaylistModeChanged", vec![("shuffleEnabled", "false".into()), ("loopEnabled", g.looping.to_string())])
}

/// « loopMode » reçu (n'importe quel message) : boucle de la vidéo ou non.
fn loop_in(s: &Screen, name: &str, p: &Value) -> bool {
    let Some(m) = p.get("loopMode").and_then(|x| x.as_str()) else { return false };
    let on = m != "LOOP_MODE_OFF" && !m.is_empty();
    println!("cast : {name} loopMode={m}");
    push(s, format!("loop\t{}", on as u8));
    let msg = {
        let mut g = s.st.lock().unwrap();
        g.looping = on;
        g.loop_mode = m.to_owned();
        mode_msg(&g)
    };
    send(s, &[msg]);
    true
}

/// Qualité de la vidéo et qualités proposées (« [0,2160,1080,…] », 0 : automatique).
fn qual_msg(g: &St) -> (&'static str, Vec<(&'static str, String)>) {
    let qs = if g.quals.is_empty() { "0,2160,1440,1080,720,480,360".to_owned() } else { g.quals.clone() };
    ("onVideoQualityChanged", vec![("videoId", g.now.0.clone()), ("qualityLevel", g.qual.to_string()), ("availableQualityLevels", format!("[{qs}]"))])
}

fn speed_msg(g: &St) -> (&'static str, Vec<(&'static str, String)>) {
    let sp = if g.speed > 0.0 { g.speed } else { 1.0 };
    ("onPlaybackSpeedChanged", vec![("playbackSpeed", format!("{sp}")), ("playbackSpeedInfo", format!("{{\"playbackSpeed\":{sp},\"isContentSupportVSP\":true}}"))])
}

/// Texte d'une recherche vocale du téléphone (champ texte le plus long des paramètres).
fn voice_text(p: &Value) -> String {
    let mut best = String::new();
    if let Some(m) = p.as_object() {
        for (k, v) in m {
            let k = k.to_lowercase();
            if let Some(s) = v.as_str().filter(|_| k.contains("query") || k.contains("transcript") || k.contains("text")) {
                if s.len() > best.len() {
                    best = s.to_owned();
                }
            }
        }
    }
    best
}

/// Message reçu d'un téléphone.
fn handle(s: &Screen, name: &str, p: &Value) {
    // journal complet de ce qu'envoie le téléphone (recherche des messages de boucle / volume stable / qualité)
    if !matches!(name, "noop" | "dpadCommand" | "voiceCommand" | "c" | "S") {
        println!("cast ← {name} {}", p.to_string().chars().take(500).collect::<String>());
    }
    match name {
        "c" => s.st.lock().unwrap().sid = p.as_array().and_then(|a| a.first()).and_then(|x| x.as_str()).unwrap_or("").to_owned(),
        "S" => s.st.lock().unwrap().gsid = p.as_str().or_else(|| p.as_array().and_then(|a| a.first()).and_then(|x| x.as_str())).unwrap_or("").to_owned(),
        "loungeStatus" => {
            let devs: Value = serde_json::from_str(p["devices"].as_str().unwrap_or("[]")).unwrap_or(Value::Null);
            let names: Vec<String> = devs.as_array().into_iter().flatten().filter(|d| d["type"] == "REMOTE_CONTROL").filter_map(|d| d["name"].as_str().map(str::to_owned)).collect();
            for d in devs.as_array().into_iter().flatten().filter(|d| d["type"] == "REMOTE_CONTROL") {
                println!("cast : téléphone « {} » app {} capacités {}", d["name"].as_str().unwrap_or(""), d["app"], d["capabilities"]);
            }
            s.st.lock().unwrap().remotes = names;
            let (np, vm, sm) = {
                let g = s.st.lock().unwrap();
                (now_playing(&g), vol_msg(&g), speed_msg(&g))
            };
            let (mm, qm) = {
                let g = s.st.lock().unwrap();
                (mode_msg(&g), qual_msg(&g))
            };
            send(s, &[("onHasPreviousNextChanged", vec![("hasPrevious", "true".into()), ("hasNext", "true".into())]), ("nowPlaying", np), vm, sm, mm, qm]);
        }
        "remoteConnected" => {
            let n = field(p, "name");
            println!("cast : {n} connecté");
            push(s, format!("conn\t{n}"));
            let (np, vm, cm, sm) = {
                let g = s.st.lock().unwrap();
                (now_playing(&g), vol_msg(&g), cc_msg(&g), speed_msg(&g))
            };
            let (mm, qm) = {
                let g = s.st.lock().unwrap();
                (mode_msg(&g), qual_msg(&g))
            };
            send(s, &[("nowPlaying", np), vm, cm, sm, mm, qm]);
        }
        "remoteDisconnected" => push(s, format!("disc\t{}", field(p, "name"))),
        "getNowPlaying" => {
            let np = now_playing(&s.st.lock().unwrap());
            send(s, &[("nowPlaying", np)]);
        }
        "setPlaylist" | "updatePlaylist" => {
            let (v, t, i, ids, list) = (field(p, "videoId"), field(p, "currentTime"), field(p, "currentIndex"), field(p, "videoIds"), field(p, "listId"));
            // lecture en boucle choisie sur le téléphone (« loopMode » avec la liste)
            loop_in(s, name, p);
            if let Some(m) = p.as_object() {
                let extra: Vec<String> = m.iter().filter(|(k, _)| !matches!(k.as_str(), "videoId" | "currentTime" | "currentIndex" | "videoIds" | "listId" | "ctt" | "params" | "playerParams" | "eventDetails" | "audioOnly" | "prioritizeMobileSenderPlaybackStateOnConnection")).map(|(k, v)| format!("{k}={v}")).collect();
                if !extra.is_empty() {
                    println!("cast : {name} {}", extra.join(" ").chars().take(300).collect::<String>());
                }
            }
            s.st.lock().unwrap().list_id = list;
            if name == "setPlaylist" && v.len() == 11 {
                push(s, format!("p\t{v}\t{}\t{}\t{ids}", t.parse::<f64>().unwrap_or(0.0), i.parse::<i64>().unwrap_or(0)));
            } else if !ids.is_empty() {
                push(s, format!("q\t{ids}"));
            }
        }
        "play" => push(s, "play".into()),
        "pause" => push(s, "pause".into()),
        "stopVideo" => push(s, "stop".into()),
        "next" => push(s, "next".into()),
        "previous" => push(s, "prev".into()),
        "seekTo" => push(s, format!("seek\t{}", field(p, "newTime").parse::<f64>().unwrap_or(0.0))),
        "setVolume" => {
            let v = field(p, "volume");
            push(s, format!("vol\t{v}"));
            if let Ok(x) = v.parse::<f64>() {
                s.st.lock().unwrap().vol = x.round().clamp(0.0, 100.0) as u32;
            }
            send(s, &[("onVolumeChanged", vec![("volume", v), ("muted", "false".into())])]);
        }
        // sous-titres choisis sur le téléphone : langue transmise à la TV (vide = désactivés)
        "setSubtitlesTrack" => {
            println!("cast : setSubtitlesTrack {}", p.to_string().chars().take(300).collect::<String>());
            let lang = field(p, "languageCode");
            let vss = field(p, "vssId") + &field(p, "vss_id");
            let asr = vss.starts_with("a.") || field(p, "kind") == "asr";
            push(s, format!("cc\t{lang}\t{}", asr as u8));
            let m = {
                let mut g = s.st.lock().unwrap();
                g.cc = lang;
                g.cc_asr = asr;
                g.cc_at = Some(Instant::now());
                cc_msg(&g)
            };
            send(s, &[m]);
        }
        // le téléphone demande l'état : ce qui est vraiment affiché sur la TV (sans réponse, il les croit coupés)
        "getSubtitlesTrack" => {
            let m = cc_msg(&s.st.lock().unwrap());
            send(s, &[m]);
        }
        "getVolume" => {
            let m = vol_msg(&s.st.lock().unwrap());
            send(s, &[m]);
        }
        "setPlaybackSpeed" => {
            let sp = field(p, "playbackSpeed").parse::<f64>().unwrap_or(1.0).clamp(0.25, 4.0);
            push(s, format!("speed\t{sp}"));
            let m = {
                let mut g = s.st.lock().unwrap();
                g.speed = sp;
                speed_msg(&g)
            };
            send(s, &[m]);
        }
        "getPlaybackSpeed" => {
            let m = speed_msg(&s.st.lock().unwrap());
            send(s, &[m]);
        }
        // télécommande du téléphone : flèches, OK, retour
        "dpadCommand" => {
            let k = field(p, "key");
            if matches!(k.as_str(), "UP" | "DOWN" | "LEFT" | "RIGHT" | "ENTER" | "BACK") {
                push(s, format!("key\t{k}"));
            } else {
                println!("cast : dpadCommand inconnu {p}");
            }
        }
        // recherche vocale du téléphone : INITIATED, UPDATED (texte partiel), COMPLETED (texte final → recherche)
        "voiceCommand" => {
            let t = voice_text(p);
            match field(p, "status").as_str() {
                "INITIATED" => push(s, "vlisten".into()),
                "COMPLETED" if !t.trim().is_empty() => push(s, format!("vq\t{}", t.replace(['\t', '\n'], " "))),
                "UPDATED" => {}
                _ => println!("cast : voiceCommand {}", p.to_string().chars().take(300).collect::<String>()),
            }
        }
        "onUserActivity" | "getDiscoveryDeviceId" | "getPartyGamesMode" => {}
        "getReceiverStatus" => send(s, &[("receiverStatus", vec![])]),
        "getLoopMode" => {
            let m = loop_msg(&s.st.lock().unwrap());
            send(s, &[m]);
        }
        "setAutoplayMode" => {
            println!("cast : setAutoplayMode {p}");
            send(s, &[("onAutoplayModeChanged", vec![("autoplayMode", field(p, "autoplayMode"))])]);
        }
        "noop" => {}
        // boucle (« loopMode », « loopEnabled ») ou qualité (« qualityLevel »), quel que soit le nom du message
        _ if p.get("loopMode").is_some() => {
            loop_in(s, name, p);
        }
        _ if p.get("loopEnabled").is_some() => {
            let on = field(p, "loopEnabled") == "true";
            println!("cast : {name} boucle {on}");
            push(s, format!("loop\t{}", on as u8));
            let m = {
                let mut g = s.st.lock().unwrap();
                g.looping = on;
                mode_msg(&g)
            };
            send(s, &[m]);
        }
        _ if p.get("qualityLevel").is_some() => {
            let q = field(p, "qualityLevel").trim_end_matches('p').parse::<u32>().unwrap_or(0);
            println!("cast : {name} qualité {q}");
            push(s, format!("qual\t{q}"));
            let m = {
                let mut g = s.st.lock().unwrap();
                g.qual = q;
                qual_msg(&g)
            };
            send(s, &[m]);
        }
        _ => println!("cast : message {name} ignoré ({})", p.to_string().chars().take(300).collect::<String>()),
    }
}

/// Découpe le flux du bind (« longueur\n[[aid,[nom,…]],…] ») en messages complets.
fn parse(buf: &mut String, s: &Screen) {
    loop {
        let t = buf.trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
        let skip = buf.len() - t.len();
        if !t.starts_with('[') {
            buf.drain(..skip);
            return;
        }
        // fin du tableau de premier niveau (crochets hors chaînes)
        let (mut depth, mut instr, mut esc, mut end) = (0i32, false, false, None);
        for (i, ch) in t.char_indices() {
            if instr {
                if esc {
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    instr = false;
                }
                continue;
            }
            match ch {
                '"' => instr = true,
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(e) = end else { return };
        let chunk = t[..e].to_owned();
        buf.drain(..skip + e);
        let Ok(Value::Array(v)) = serde_json::from_str::<Value>(&chunk) else { continue };
        for m in v {
            let aid = m[0].as_i64().unwrap_or(0);
            let Some(arr) = m[1].as_array() else { continue };
            let name = arr.first().and_then(|x| x.as_str()).unwrap_or("");
            let p = match arr.len() {
                0 | 1 => Value::Null,
                2 => arr[1].clone(),
                _ => Value::Array(arr[1..].to_vec()),
            };
            {
                let mut g = s.st.lock().unwrap();
                g.aid = g.aid.max(aid);
            }
            handle(s, name, &p);
        }
    }
}

/// Session Lounge d'une TV : ouverture, puis écoutes successives ; s'arrête quand la TV ne demande plus rien.
fn run(dev: String, s: Arc<Screen>) {
    let mut fails = 0u32;
    loop {
        {
            let g = s.st.lock().unwrap();
            if g.stop || g.last_poll.is_none_or(|t| t.elapsed() > Duration::from_secs(90)) {
                drop(g);
                let mut g = s.st.lock().unwrap();
                g.running = false;
                g.sid.clear();
                println!("cast {dev} : session fermée");
                return;
            }
        }
        if fails > 0 {
            std::thread::sleep(Duration::from_secs((2u64 << fails.min(5)).min(60)));
        }
        let r = (|| -> Result<(), String> {
            token(&s)?;
            let need_init = s.st.lock().unwrap().sid.is_empty();
            if need_init {
                let url = {
                    let mut g = s.st.lock().unwrap();
                    g.ofs = 0;
                    g.aid = 3;
                    bind_url(&mut g, 0)
                };
                let mut r = agent().post(&url).header("Content-Type", "application/x-www-form-urlencoded").send("count=0").map_err(|e| e.to_string())?;
                if r.status().as_u16() >= 400 {
                    // jeton refusé : on le redemande
                    s.st.lock().unwrap().token_at = None;
                    return Err(format!("ouverture : HTTP {}", r.status()));
                }
                let mut b = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
                parse(&mut b, &s);
                let g = s.st.lock().unwrap();
                if g.sid.is_empty() || g.gsid.is_empty() {
                    return Err("session sans identifiant".into());
                }
                println!("cast {dev} : session ouverte");
            }
            let url = bind_url(&mut s.st.lock().unwrap(), 2);
            let mut r = agent().get(&url).call().map_err(|e| e.to_string())?;
            if r.status().as_u16() >= 400 {
                // session expirée : on en rouvre une
                s.st.lock().unwrap().sid.clear();
                return Err(format!("écoute : HTTP {}", r.status()));
            }
            let mut rd = r.body_mut().as_reader();
            let (mut buf, mut tmp) = (String::new(), [0u8; 8192]);
            let mut pend: Vec<u8> = Vec::new();
            loop {
                let n = rd.read(&mut tmp).map_err(|e| e.to_string())?;
                if n == 0 {
                    return Ok(());
                }
                pend.extend_from_slice(&tmp[..n]);
                // UTF-8 complet seulement
                let ok = match std::str::from_utf8(&pend) {
                    Ok(_) => pend.len(),
                    Err(e) => e.valid_up_to(),
                };
                buf.push_str(std::str::from_utf8(&pend[..ok]).unwrap_or(""));
                pend.drain(..ok);
                parse(&mut buf, &s);
                let g = s.st.lock().unwrap();
                if g.stop || g.last_poll.is_none_or(|t| t.elapsed() > Duration::from_secs(90)) {
                    return Ok(());
                }
            }
        })();
        match r {
            Ok(()) => fails = 0,
            Err(e) => {
                fails += 1;
                println!("cast {dev} : {e} (essai {fails})");
            }
        }
    }
}

fn ensure(dev: &str, name: &str) -> Result<Arc<Screen>, String> {
    let s = screen(dev)?;
    let start = {
        let mut g = s.st.lock().unwrap();
        g.last_poll = Some(Instant::now());
        g.stop = false;
        if !name.is_empty() {
            g.name = name.chars().take(60).collect();
        }
        if g.name.is_empty() {
            g.name = "Ultimate Smart Tube".into();
        }
        !std::mem::replace(&mut g.running, true)
    };
    if start {
        let (d, s2) = (dev.to_owned(), s.clone());
        std::thread::spawn(move || run(d, s2));
    }
    Ok(s)
}

/// Commandes pour la TV (attend jusqu'à 25 s) ; garde la session ouverte.
pub fn poll(dev: &str, name: &str) -> Result<String, String> {
    let s = ensure(dev, name)?;
    let t0 = Instant::now();
    let mut g = s.st.lock().unwrap();
    while g.cmds.is_empty() && t0.elapsed() < Duration::from_secs(25) {
        g = s.cv.wait_timeout(g, Duration::from_secs(1)).unwrap().0;
        g.last_poll = Some(Instant::now());
    }
    let o: String = g.cmds.drain(..).map(|c| c + "\n").collect();
    Ok(o)
}

/// État de la lecture sur la TV, retransmis aux téléphones connectés.
pub fn state(dev: &str, v: &str, t: f64, d: f64, st: i32, i: i64, vol: Option<u32>, cc: Option<&str>, q: Option<(u32, String, bool)>) -> Result<String, String> {
    let s = screen(dev)?;
    let (np, sc, extra) = {
        let mut g = s.st.lock().unwrap();
        let changed = g.now.0 != v;
        // Home Assistant : vidéo, état ou volume changé, ou saut dans la vidéo
        let jump = (t - g.now.1).abs() > 12.0;
        if changed || g.now.3 != st || vol.is_some_and(|x| x != g.vol) || jump || g.last_poll.is_none_or(|x| x.elapsed() > Duration::from_secs(40)) {
            ha_bump();
        }
        g.now = (v.to_owned(), t, d, st, i);
        // volume et sous-titres de la TV : les téléphones suivent (changés sur la TV elle-même aussi)
        let mut extra = Vec::new();
        if let Some(x) = vol.filter(|x| *x != g.vol) {
            g.vol = x;
            extra.push(vol_msg(&g));
        }
        // sous-titres : « fr » ou « fr|a » (automatiques) ; pas tout de suite après un choix du téléphone
        let fresh = g.cc_at.is_some_and(|t| t.elapsed() < Duration::from_secs(8));
        if let Some((c, asr)) = cc.map(|c| c.split_once('|').map_or((c, false), |(l, k)| (l, k == "a"))).filter(|x| (x.0 != g.cc || x.1 != g.cc_asr) && !fresh) {
            g.cc = c.to_owned();
            g.cc_asr = asr;
            extra.push(cc_msg(&g));
        }
        // piste audio (l'appli officielle l'annonce à chaque vidéo)
        if changed {
            extra.push(("onAudioTrackChanged", vec![("audioTrackId", "und".to_owned()), ("videoId", v.to_owned())]));
        }
        if let Some((qual, quals, lp)) = q {
            if qual != g.qual || quals != g.quals || changed {
                g.qual = qual;
                g.quals = quals;
                extra.push(qual_msg(&g));
            }
            if lp != g.looping {
                g.looping = lp;
                extra.push(mode_msg(&g));
            }
        }
        if g.sid.is_empty() {
            return Ok(String::new());
        }
        (if changed { now_playing(&g) } else { vec![] }, state_change(&g), extra)
    };
    let s2 = s.clone();
    std::thread::spawn(move || {
        let mut m = Vec::new();
        if !np.is_empty() {
            m.push(("nowPlaying", np));
        }
        m.push(("onStateChange", sc));
        m.extend(extra);
        send(&s2, &m);
    });
    Ok(String::new())
}

/// Code à saisir dans l'appli YouTube (Regarder sur la TV → Associer avec un code TV).
pub fn code(dev: &str, name: &str) -> Result<String, String> {
    let s = ensure(dev, name)?;
    let tok = token(&s)?;
    let (sid, uuid, name) = {
        let g = s.st.lock().unwrap();
        (g.screen.clone(), g.uuid.clone(), g.name.clone())
    };
    let mut r = agent()
        .post(&format!("{BASE}/pairing/get_pairing_code?ctx=pair"))
        .send_form([("access_type", "permanent"), ("app", APP), ("lounge_token", tok.as_str()), ("screen_id", sid.as_str()), ("screen_name", name.as_str()), ("device_id", uuid.as_str())])
        .map_err(|e| e.to_string())?;
    let c = r.body_mut().read_to_string().map_err(|e| e.to_string())?.trim().to_owned();
    if c.len() < 8 || !c.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("code refusé ({})", &c[..c.len().min(60)]));
    }
    Ok(format!("c {c}\n"))
}

/// Code d'association envoyé par un téléphone (lancement DIAL sur le réseau local).
pub fn pair(dev: &str, code: &str, name: &str) -> Result<String, String> {
    if code.is_empty() || code.len() > 64 || !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("code invalide".into());
    }
    let s = ensure(dev, name)?;
    let (sid, uuid, name) = {
        let g = s.st.lock().unwrap();
        (g.screen.clone(), g.uuid.clone(), g.name.clone())
    };
    let r = agent()
        .post(&format!("{BASE}/pairing/register_pairing_code"))
        .send_form([("access_type", "permanent"), ("app", APP), ("pairing_code", code), ("screen_id", sid.as_str()), ("screen_name", name.as_str()), ("device_id", uuid.as_str())])
        .map_err(|e| e.to_string())?;
    println!("cast {dev} : association DIAL : HTTP {}", r.status());
    if r.status().as_u16() >= 400 { Err(format!("association refusée (HTTP {})", r.status())) } else { Ok("ok\n".into()) }
}

/// Oublie tous les téléphones associés : nouvel écran (les anciennes associations ne mènent plus nulle part).
pub fn forget(dev: &str) -> Result<String, String> {
    if let Some(s) = SCREENS.lock().unwrap().get_or_insert_default().remove(dev) {
        let mut g = s.st.lock().unwrap();
        g.stop = true;
        s.cv.notify_all();
    }
    let _ = std::fs::remove_file(path(dev));
    screen(dev)?;
    println!("cast {dev} : appareils oubliés (nouvel écran)");
    Ok("ok\n".into())
}

/// Cast désactivé sur la TV : la session se ferme.
pub fn stop(dev: &str) -> Result<String, String> {
    if let Some(s) = SCREENS.lock().unwrap().get_or_insert_default().get(dev) {
        s.st.lock().unwrap().stop = true;
        s.cv.notify_all();
    }
    Ok("ok\n".into())
}

// ---------- télécommande web (page /tele du serveur) ----------

/// Clé d'une TV pour la page : jamais l'identifiant de la TV lui-même (il donne accès à l'API du compte).
fn tele_key(dev: &str) -> String {
    let h = ring::digest::digest(&ring::digest::SHA256, format!("tele:{dev}:{}", crate::link::token()).as_bytes());
    h.as_ref()[..6].iter().map(|b| format!("{b:02x}")).collect()
}

/// TV qui écoutent (cast activé, appli ouverte : interrogation il y a moins de 90 s) :
/// « t clé nom état » (état : vidéo en cours et position).
pub fn tele_tvs() -> String {
    let screens: Vec<(String, Arc<Screen>)> = SCREENS.lock().unwrap().get_or_insert_default().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut o = String::new();
    for (dev, s) in screens {
        let g = s.st.lock().unwrap();
        if g.last_poll.is_none_or(|t| t.elapsed() > Duration::from_secs(90)) {
            continue;
        }
        let acct = crate::acct::account_of(&dev).map(|a| a.name).unwrap_or_default();
        let tv = crate::link::tv_label(&dev);
        let name = if acct.is_empty() { tv } else { format!("{tv} · {acct}") };
        let (v, t, d, st, _) = &g.now;
        let state = if v.is_empty() || *st == 0 {
            String::new()
        } else {
            let mmss = |x: f64| format!("{}:{:02}", (x as u64) / 60, (x as u64) % 60);
            format!("{} {} / {} (youtu.be/{v})", if *st == 2 { "En pause" } else { "En lecture" }, mmss(*t), mmss(*d))
        };
        o.push_str(&format!("t\t{}\t{}\t{}\n", tele_key(&dev), name.replace(['\t', '\n'], " "), state));
    }
    o
}

/// TV d'une clé de la page.
pub fn tele_dev(key: &str) -> Result<String, String> {
    let devs: Vec<String> = SCREENS.lock().unwrap().get_or_insert_default().keys().cloned().collect();
    devs.into_iter().find(|d| tele_key(d) == key).ok_or_else(|| "TV inconnue : actualisez la liste".to_owned())
}

/// Commande pour une TV (Home Assistant) : refusée si l'appli n'y est pas ouverte.
pub fn push_cmd(dev: &str, cmd: &str) -> Result<(), String> {
    let s = SCREENS.lock().unwrap().get_or_insert_default().get(dev).cloned().ok_or("TV jamais vue par le cast")?;
    let mut g = s.st.lock().unwrap();
    if g.last_poll.is_none_or(|t| t.elapsed() > Duration::from_secs(40)) {
        return Err("appli fermée".into());
    }
    g.cmds.push_back(cmd.to_owned());
    s.cv.notify_all();
    Ok(())
}

/// Commande de la page pour une TV : « p » + vidéo (lecture), play, pause, next, prev, stop.
pub fn tele_send(key: &str, c: &str, id: &str) -> Result<String, String> {
    let dev = tele_dev(key)?;
    let cmd = match c {
        "p" if id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => format!("p\t{id}\t0\t\t{id}"),
        "play" | "pause" | "next" | "prev" | "stop" => c.to_owned(),
        _ => return Err("commande inconnue".into()),
    };
    let s = screen(&dev)?;
    let mut g = s.st.lock().unwrap();
    // appli fermée : la commande ne doit pas attendre (elle se lancerait à la prochaine ouverture)
    if g.last_poll.is_none_or(|t| t.elapsed() > Duration::from_secs(40)) {
        return Err("l'appli n'est pas ouverte sur cette TV".into());
    }
    g.cmds.push_back(cmd);
    s.cv.notify_all();
    println!("télécommande web : « {c} » {id} pour la TV {dev}");
    Ok("ok\n".into())
}

// ---- Home Assistant : état de toutes les TV en direct (attente longue) et commandes par TV ----

/// version de l'état des TV vue par Home Assistant, augmentée à chaque changement (vidéo, état, volume, saut)
static HA_V: Mutex<u64> = Mutex::new(1);
static HA_CV: Condvar = Condvar::new();
/// fiche des vidéos jouées (titre, chaîne, date, vues…), lue une fois
static HA_INFO: Mutex<Option<HashMap<String, Value>>> = Mutex::new(None);
/// volume d'avant la sourdine, par TV
static HA_MUTE: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);

pub fn ha_bump() {
    *HA_V.lock().unwrap() += 1;
    HA_CV.notify_all();
}

fn ha_info(dev: &str, v: &str) -> Value {
    let mut m = HA_INFO.lock().unwrap();
    let m = m.get_or_insert_default();
    if let Some(t) = m.get(v) {
        return t.clone();
    }
    if m.len() > 500 {
        m.clear();
    }
    m.insert(v.to_owned(), Value::Null);
    let (v, dev) = (v.to_owned(), dev.to_owned());
    std::thread::spawn(move || {
        let mut o = serde_json::Map::new();
        // fiche de l'API YouTube (compte de la TV) : chaîne, date, vues, j'aime ; sinon le titre du lecteur
        if let Some(Ok(s)) = crate::acct::account_of(&dev).map(|a| crate::api::video(&a, &v)) {
            for l in s.lines() {
                let (k, x) = l.split_at(l.len().min(2));
                let k = k.trim();
                let num = || x.trim().parse::<i64>().map(Value::from).unwrap_or(Value::Null);
                match k {
                    "t" => drop(o.insert("title".into(), x.into())),
                    "n" => drop(o.insert("channel".into(), x.into())),
                    "c" => drop(o.insert("channel_id".into(), x.into())),
                    "h" => drop(o.insert("channel_handle".into(), x.into())),
                    "s" => drop(o.insert("subscribers".into(), num())),
                    "v" => drop(o.insert("views".into(), num())),
                    "l" => drop(o.insert("likes".into(), num())),
                    "m" => drop(o.insert("comments".into(), num())),
                    "p" => drop(o.insert("published".into(), num())),
                    _ => {}
                }
            }
        }
        if let Ok((p, _)) = crate::yt::player(&v) {
            o.entry("title").or_insert(p.title.into());
            o.insert("live".into(), p.live.into());
        }
        HA_INFO.lock().unwrap().get_or_insert_default().insert(v, Value::Object(o));
        ha_bump();
    });
    Value::Null
}

/// État de toutes les TV vues par le cast (JSON) ; attend jusqu'à 25 s un changement si `since` est la version en cours.
pub fn ha_tvs(since: u64) -> String {
    {
        let t0 = Instant::now();
        let mut g = HA_V.lock().unwrap();
        while *g == since && t0.elapsed() < Duration::from_secs(25) {
            g = HA_CV.wait_timeout(g, Duration::from_secs(25)).unwrap().0;
        }
    }
    let ver = *HA_V.lock().unwrap();
    let screens: Vec<(String, Arc<Screen>)> = SCREENS.lock().unwrap().get_or_insert_default().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut tvs = Vec::new();
    for (dev, s) in screens {
        let (online, v, t, d, st, vol, cc, lp, qual, qi) = {
            let g = s.st.lock().unwrap();
            let on = g.last_poll.is_some_and(|t| t.elapsed() < Duration::from_secs(40));
            (on, g.now.0.clone(), g.now.1, g.now.2, g.now.3, g.vol, g.cc.clone(), g.looping, g.qual, g.now.4)
        };
        let state = match (online, st) {
            (false, _) => "off",
            (_, _) if v.is_empty() => "idle",
            (_, 1) => "playing",
            (_, 2) => "paused",
            (_, 3) => "buffering",
            _ => "idle",
        };
        let info = if v.is_empty() { Value::Null } else { ha_info(&dev, &v) };
        let muted = HA_MUTE.lock().unwrap().get_or_insert_default().contains_key(&dev) && vol == 0;
        let acct = crate::acct::account_of(&dev).map(|a| a.name).unwrap_or_default();
        tvs.push(serde_json::json!({
            "id": tele_key(&dev), "name": if acct.is_empty() { crate::link::tv_label(&dev) } else { format!("{} · {acct}", crate::link::tv_label(&dev)) }, "account": acct, "state": state,
            "video": v, "info": info, "position": t, "duration": d, "volume": vol, "muted": muted, "cc": cc,
            "loop": lp, "quality": qual, "index": qi,
        }));
    }
    serde_json::json!({"v": ver, "tvs": tvs}).to_string()
}

/// Commande de Home Assistant pour une TV (clé de ha_tvs) : play, pause, stop, next, prev, open (id),
/// seek (secondes), vol (0-100).
pub fn ha_cmd(tv: &str, c: &str, arg: &str) -> Result<String, String> {
    let dev = tele_dev(tv)?;
    let num = || arg.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(|| "valeur invalide".to_owned());
    let cmd = match c {
        "open" if arg.len() == 11 && arg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => format!("p\t{arg}\t0\t\t{arg}"),
        "play" | "pause" | "next" | "prev" | "stop" => c.to_owned(),
        "seek" => format!("seek\t{}\tkeep", num()?),
        "vol" => format!("vol\t{}", num()?.min(100.0).round()),
        "loop" => format!("loop\t{}", (arg == "1") as u8),
        "qnext" | "qadd" if arg.len() == 11 && arg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') => format!("qa\t{arg}\t{}", if c == "qnext" { "next" } else { "add" }),
        // sourdine : volume à 0, puis celui d'avant
        "mute" => {
            let s = screen(&dev)?;
            let cur = s.st.lock().unwrap().vol;
            let mut m = HA_MUTE.lock().unwrap();
            let m = m.get_or_insert_default();
            let to = if arg == "1" {
                if cur > 0 {
                    m.insert(dev.clone(), cur);
                }
                0
            } else {
                m.remove(&dev).unwrap_or(cur.max(20))
            };
            s.st.lock().unwrap().vol = to;
            ha_bump();
            format!("vol\t{to}")
        }
        _ => return Err("commande inconnue (play, pause, stop, next, prev, open, seek, vol, mute, loop, qnext, qadd)".into()),
    };
    push_cmd(&dev, &cmd).map_err(|e| format!("TV injoignable : {e}"))?;
    if c == "loop" {
        screen(&dev)?.st.lock().unwrap().looping = arg == "1";
        ha_bump();
    }
    if c == "vol" {
        HA_MUTE.lock().unwrap().get_or_insert_default().remove(&dev);
        if let Ok(x) = num() {
            screen(&dev)?.st.lock().unwrap().vol = x.min(100.0).round() as u32;
            ha_bump();
        }
    }
    println!("Home Assistant : « {c} » pour la TV {}", crate::link::tv_label(&dev));
    Ok("ok\n".into())
}

/// Contenus pour « Parcourir » de Home Assistant (compte de la TV) : home, subs, search (q).
pub fn ha_browse(tv: &str, what: &str, q: &str) -> Result<String, String> {
    let dev = tele_dev(tv)?;
    let a = crate::acct::account_of(&dev).ok_or("TV non connectée à un compte")?;
    let item = |id: &str, title: &str, ch: &str| serde_json::json!({"id": id, "title": title, "channel": ch});
    let mut v = Vec::new();
    match what {
        "subs" => {
            for x in crate::feed::get(&a)?.iter().filter(|x| !x.short).take(60) {
                v.push(item(&x.id, &x.title, &x.ch));
            }
        }
        "home" => {
            for sh in crate::home::get(&a, false)?.iter() {
                for x in sh.items.iter().filter(|x| x.id.len() == 11 && !x.short) {
                    v.push(item(&x.id, &x.title, &x.ch));
                }
            }
            v.truncate(60);
        }
        "search" if !q.trim().is_empty() && q.len() <= 200 => {
            for l in crate::home::search(&a, q.trim())?.lines() {
                let f: Vec<&str> = l.split('\t').collect();
                if f.len() > 6 && f[0] == "h" && f[1].len() == 11 && f[7] != "1" {
                    v.push(item(f[1], f[6], f[4]));
                }
            }
            v.truncate(60);
        }
        _ => return Err("liste inconnue (home, subs, search)".into()),
    }
    Ok(serde_json::json!({"items": v}).to_string())
}

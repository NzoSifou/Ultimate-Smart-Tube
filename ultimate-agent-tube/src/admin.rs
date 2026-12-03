//! Administration du serveur depuis la TV (Paramètres › Système › Administration du serveur).
//!
//! Droits : data/admins.txt, modifiable seulement sur le serveur (relu à chaque demande, aucun redémarrage).
//! Une règle croise un compte (e-mail du compte Google, ou *) et une ou plusieurs TV (nom de code, nom donné
//! dans le fichier, ou *). Les TV connues et leurs comptes sont listés dans data/tvs.txt (écrit par le serveur).
//!
//! Identité d'une TV : en-tête « X-UT-TV: <identifiant> <version> <nom> » envoyé par l'appli à chaque requête ;
//! nom de code = 6 premiers caractères de l'identifiant (affiché dans l'appli). Même modèle de confiance que le
//! reste du serveur : réseau local, identifiants non devinables.
//!
//! Réglages du serveur : data/server.txt (clé = valeur), modifiés depuis la TV par un administrateur ou à la main.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const RULES: &str = "data/admins.txt";
const TVS_TXT: &str = "data/tvs.txt";
const TVS_DB: &str = "data/tvs.json";
const CFG: &str = "data/server.txt";

const HELP: &str = "# Droits d'administrateur du serveur Ultimate Agent Tube
# (Paramètres › Système › Administration du serveur, sur la TV). Fichier relu à chaque demande.
#
# Une règle par ligne :   <compte>   <TV>[, <TV>…]
#   compte : adresse e-mail du compte Google connecté sur la TV, ou * pour n'importe quel compte (invité compris)
#   TV     : nom de code de la TV (affiché sur la TV dans Paramètres › Système › Administration du serveur,
#            et listé avec ses comptes dans data/tvs.txt), un nom défini plus bas, ou * pour toutes les TV
#
# Noms (facultatif) :     <nom> = <nom de code>
#   salon = a1b2c3
#   chambre = d4e5f6
#
# Exemples :
#   moi@gmail.com   salon, chambre    ce compte, seulement sur ces deux TV (pas sur celle de la cuisine)
#   moi@gmail.com   *                 ce compte, sur n'importe quelle TV reliée au serveur
#   *               salon             n'importe quel compte sur la TV du salon
#   *               salon, chambre    n'importe quel compte sur ces deux TV
#
# Les lignes commençant par # sont ignorées.
#
# Sécurité : chaque TV reçoit du serveur une clé secrète à son premier contact (gardée dans l'appli) et doit la
# présenter pour avoir ses droits. Appli effacée ou réinstallée sur une TV déjà connue : retirer la valeur
# « key » de cette TV dans data/tvs.json, puis relancer l'appli (elle en reçoit une nouvelle).
";

pub fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Nom de code d'une TV : les 6 premiers caractères de son identifiant.
pub fn code(tv: &str) -> String {
    tv.chars().take(6).collect::<String>().to_ascii_lowercase()
}

/// Fichier des droits créé (vide, avec son mode d'emploi) au premier démarrage.
pub fn init() {
    let _ = fs::create_dir_all("data");
    if !std::path::Path::new(RULES).exists() {
        let _ = fs::write(RULES, HELP);
        println!("administration : {RULES} créé (aucun administrateur)");
    }
}

// ---------- TV connues ----------

/// TV connues pour le panneau : (identifiant, nom, version, nombre de profils, dernière visite unix).
pub fn tvs_list() -> Vec<(String, String, String, usize, u64)> {
    let mut v: Vec<_> = with_tvs(|m| m.iter().map(|(k, t)| (k.clone(), t.name.clone(), t.ver.clone(), t.devs.len(), t.seen)).collect());
    v.sort_by(|a, b| b.4.cmp(&a.4));
    v
}

#[derive(Clone, Default)]
struct Tv {
    name: String,
    ver: String,
    devs: Vec<String>,
    seen: u64,
    /// empreinte (SHA-256) de la clé secrète donnée à la TV à son premier contact (vide : pas encore donnée)
    key: String,
}

static TVS: Mutex<Option<HashMap<String, Tv>>> = Mutex::new(None);
static TVS_SAVED: Mutex<Option<Instant>> = Mutex::new(None);

fn with_tvs<R>(f: impl FnOnce(&mut HashMap<String, Tv>) -> R) -> R {
    let mut g = TVS.lock().unwrap();
    if g.is_none() {
        let mut m = HashMap::new();
        if let Ok(v) = fs::read_to_string(TVS_DB).map_err(|_| ()).and_then(|s| serde_json::from_str::<Value>(&s).map_err(|_| ())) {
            for (k, t) in v.as_object().into_iter().flatten() {
                m.insert(
                    k.clone(),
                    Tv {
                        name: t["name"].as_str().unwrap_or("").into(),
                        ver: t["ver"].as_str().unwrap_or("").into(),
                        devs: t["devs"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(str::to_owned)).collect(),
                        seen: t["seen"].as_u64().unwrap_or(0),
                        key: t["key"].as_str().unwrap_or("").into(),
                    },
                );
            }
        }
        *g = Some(m);
    }
    f(g.as_mut().unwrap())
}


/// Requête d'une TV (en-tête X-UT-TV) pour un de ses profils : mémorisée (liste des TV, droits).
/// En-tête X-UT-TV : « identifiant version nom clé » (nom encodé, sans espace ; clé : vide avant le premier
/// contact).
fn hdr_parts(hdr: &str) -> (String, String, String, String) {
    let mut it = hdr.split(' ');
    let tv: String = it.next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect();
    let ver: String = it.next().unwrap_or("").chars().filter(|c| !c.is_control()).take(40).collect();
    let name = it.next().filter(|n| *n != "-").unwrap_or("").to_owned();
    let key: String = it.next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect();
    (tv, ver, name, key)
}

fn sha(s: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, s.as_bytes()).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// La TV de l'en-tête présente-t-elle bien sa clé ? (une TV qui n'en a pas encore reçu n'est pas reconnue)
pub fn trusted(hdr: &str) -> bool {
    let (tv, _, _, key) = hdr_parts(hdr);
    !key.is_empty() && with_tvs(|m| m.get(&tv).is_some_and(|t| !t.key.is_empty() && t.key == sha(&key)))
}

/// Clé secrète d'une TV, donnée une seule fois (premier contact) : la TV la garde et la joint à ses requêtes ;
/// ses droits d'administrateur en dépendent (un appareil qui imite son identifiant n'a pas la clé).
pub fn tv_key(hdr: &str) -> Result<String, String> {
    let (tv, ..) = hdr_parts(hdr);
    if tv.len() < 6 {
        return Err("TV inconnue".into());
    }
    let mut b = [0u8; 24];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b).map_err(|_| "aléa indisponible".to_owned())?;
    let key: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let ok = with_tvs(|m| {
        let t = m.entry(tv.clone()).or_default();
        if t.key.is_empty() {
            t.key = sha(&key);
            true
        } else {
            false
        }
    });
    if !ok {
        return Err("clé déjà donnée à cette TV".into());
    }
    std::thread::spawn(save_tvs);
    println!("TV {} : clé donnée (premier contact)", code(&tv));
    Ok(format!("k {key}\n"))
}

pub fn seen(hdr: &str, dev: &str) {
    let (tv, ver, name, _) = hdr_parts(hdr);
    if tv.len() < 6 {
        return;
    }
    // TV qui a déjà sa clé : une requête sans la bonne clé n'est pas prise en compte (identifiant imité)
    if with_tvs(|m| m.get(&tv).is_some_and(|t| !t.key.is_empty())) && !trusted(hdr) {
        return;
    }
    // « nom donné à la TV|fabricant modèle » : « nom (modèle) »
    let name = crate::pct(&name);
    let name = match name.split_once('|') {
        Some((n, m)) if !n.trim().is_empty() => format!("{} ({})", n.trim(), m.trim()),
        Some((_, m)) => m.trim().to_owned(),
        None => name,
    };
    let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
    let changed = with_tvs(|m| {
        let t = m.entry(tv.clone()).or_default();
        let new = !t.devs.iter().any(|d| d == dev) || t.ver != ver || (t.name != name && !name.is_empty());
        if !t.devs.iter().any(|d| d == dev) {
            t.devs.push(dev.to_owned());
        }
        t.ver = ver;
        if !name.is_empty() {
            t.name = name;
        }
        t.seen = unix();
        new
    });
    // enregistré au plus toutes les 5 min (dernière visite), tout de suite pour une nouveauté
    let due = TVS_SAVED.lock().unwrap().is_none_or(|t| t.elapsed() > Duration::from_secs(300));
    if changed || due {
        *TVS_SAVED.lock().unwrap() = Some(Instant::now());
        std::thread::spawn(save_tvs);
    }
}

fn save_tvs() {
    let snap = with_tvs(|m| m.clone());
    let v: serde_json::Map<String, Value> = snap.iter().map(|(k, t)| (k.clone(), json!({"name": t.name, "ver": t.ver, "devs": t.devs, "seen": t.seen, "key": t.key}))).collect();
    if fs::write(format!("{TVS_DB}.tmp"), serde_json::to_string_pretty(&Value::Object(v)).unwrap_or_default()).is_ok() {
        let _ = fs::rename(format!("{TVS_DB}.tmp"), TVS_DB);
    }
    // version lisible, pour écrire admins.txt : nom de code, nom de la TV, comptes (e-mails)
    let mut tvs: Vec<_> = snap.into_iter().collect();
    tvs.sort_by_key(|t| std::cmp::Reverse(t.1.seen));
    let mut o = String::from("# TV connues du serveur (fichier écrit par le serveur : ne pas modifier).\n# Nom de code à utiliser dans admins.txt.\n#\n# nom de code   dernière visite    TV   —   comptes\n");
    for (k, t) in &tvs {
        let mails: Vec<String> = t.devs.iter().filter_map(|d| email_of(d)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        o.push_str(&format!("{:<14} {}   {} ({})   —   {}\n", code(k), ago(t.seen), if t.name.is_empty() { "?" } else { &t.name }, t.ver, if mails.is_empty() { "aucun compte".into() } else { mails.join(", ") }));
    }
    let _ = fs::write(TVS_TXT, o);
}

fn ago(t: u64) -> String {
    let d = unix().saturating_sub(t);
    match d {
        0..120 => "à l'instant".into(),
        120..7200 => format!("il y a {} min", d / 60),
        7200..172800 => format!("il y a {} h", d / 3600),
        _ => format!("il y a {} j", d / 86400),
    }
}

/// E-mail du compte Google d'un profil (gardé 1 h côté home::account_ids) ; « invité » pour le profil invité.
fn email_of(dev: &str) -> Option<String> {
    let a = crate::acct::account_of(dev)?;
    if a.id == crate::acct::GUEST {
        return Some("invité".into());
    }
    crate::home::account_ids(&a).ok()?.email.map(|e| e.to_ascii_lowercase())
}

// ---------- droits ----------

/// Droits d'un profil sur la TV `tv` : la règle qui les donne (texte), ou None.
pub fn rule_for(tv: &str, dev: &str) -> Option<String> {
    let s = fs::read_to_string(RULES).unwrap_or_default();
    let lines: Vec<&str> = s.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()).collect();
    let mut names: HashMap<String, String> = HashMap::new();
    for l in &lines {
        if let Some((n, c)) = l.split_once('=') {
            names.insert(n.trim().to_lowercase(), c.trim().to_lowercase());
        }
    }
    let me = code(tv);
    let mut mail: Option<Option<String>> = None;
    for l in lines.iter().filter(|l| !l.contains('=')) {
        let (who, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let tvs: Vec<String> = rest.split([',', ' ', '\t', ';']).map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()).collect();
        let tv_ok = tvs.iter().any(|t| {
            let t = names.get(t).cloned().unwrap_or_else(|| t.clone());
            t == "*" || t == me || t == tv.to_ascii_lowercase()
        });
        if !tv_ok {
            continue;
        }
        let ok = who == "*" || {
            let m = mail.get_or_insert_with(|| email_of(dev));
            m.as_deref().is_some_and(|m| m.eq_ignore_ascii_case(who))
        };
        if ok {
            return Some(l.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    None
}

// ---------- réglages du serveur ----------

static CFG_C: Mutex<Option<(Instant, Option<SystemTime>, HashMap<String, String>)>> = Mutex::new(None);

fn cfg_all() -> HashMap<String, String> {
    let mut g = CFG_C.lock().unwrap();
    // relu au plus toutes les 3 s, et seulement s'il a changé
    if let Some((t, _, m)) = g.as_ref() {
        if t.elapsed() < Duration::from_secs(3) {
            return m.clone();
        }
    }
    let mt = fs::metadata(CFG).and_then(|m| m.modified()).ok();
    if let Some((_, old, m)) = g.as_ref() {
        if *old == mt {
            let m = m.clone();
            *g = Some((Instant::now(), mt, m.clone()));
            return m;
        }
    }
    let m: HashMap<String, String> = fs::read_to_string(CFG)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())))
        .collect();
    *g = Some((Instant::now(), mt, m.clone()));
    m
}

/// Réglage du serveur (data/server.txt), sinon sa valeur par défaut.
pub fn get(k: &str) -> String {
    cfg_all().get(k).cloned().filter(|v| !v.is_empty()).unwrap_or_else(|| OPTS.iter().find(|o| o.0 == k).map_or("", |o| o.4).to_owned())
}

pub fn get_u64(k: &str) -> u64 {
    get(k).parse().unwrap_or(0)
}

/// Réglage écrit tel quel (clés techniques : ha_key…).
pub fn set_raw(k: &str, v: &str) -> Result<(), String> {
    set(k, v)
}

/// Profils (identifiants serveur) des TV désignées : nom de code, nom défini dans admins.txt, ou « all ».
pub fn devs_of(tv: &str) -> Vec<String> {
    let tv = tv.trim().to_lowercase();
    let names: HashMap<String, String> = fs::read_to_string(RULES)
        .unwrap_or_default()
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter_map(|l| l.split_once('=').map(|(n, c)| (n.trim().to_lowercase(), c.trim().to_lowercase())))
        .collect();
    let want = names.get(&tv).cloned().unwrap_or(tv);
    with_tvs(|m| m.iter().filter(|(k, _)| want == "all" || want == "*" || code(k) == want).flat_map(|(_, t)| t.devs.clone()).collect())
}

fn set(k: &str, v: &str) -> Result<(), String> {
    let s = fs::read_to_string(CFG).unwrap_or_else(|_| "# Réglages du serveur Ultimate Agent Tube (clé = valeur), aussi modifiables depuis une TV administratrice.\n".into());
    let mut found = false;
    let mut o: Vec<String> = s
        .lines()
        .map(|l| match l.split_once('=') {
            Some((a, _)) if !l.trim_start().starts_with('#') && a.trim() == k => {
                found = true;
                format!("{k} = {v}")
            }
            _ => l.to_owned(),
        })
        .collect();
    if !found {
        o.push(format!("{k} = {v}"));
    }
    fs::write(format!("{CFG}.tmp"), o.join("\n") + "\n").and_then(|_| fs::rename(format!("{CFG}.tmp"), CFG)).map_err(|e| e.to_string())?;
    *CFG_C.lock().unwrap() = None;
    Ok(())
}

/// Réglages modifiables depuis la TV : clé, titre, description, choix (libellé, valeur), valeur par défaut.
type Opt = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)], &'static str);
pub const OPTS: &[Opt] = &[
    ("feed_refresh", "Actualisation des abonnements", "Fréquence à laquelle le serveur relit les nouvelles vidéos des abonnements de chaque compte", &[("Toutes les 5 minutes", "5"), ("Toutes les 10 minutes", "10"), ("Toutes les 20 minutes", "20"), ("Toutes les 30 minutes", "30")], "10"),
    ("home_cache", "Accueil gardé en mémoire", "Durée pendant laquelle l'accueil d'un compte est resservi sans redemander à YouTube", &[("1 minute", "60"), ("5 minutes", "300"), ("15 minutes", "900")], "300"),
    ("guest", "Mode invité", "Les TV peuvent « Regarder en tant qu'invité » (sans compte Google)", &[("Autorisé", "1"), ("Interdit", "0")], "1"),
    ("preload", "Préchargement « À regarder plus tard »", "Le serveur télécharge à l'avance les vidéos de la playlist « À regarder plus tard » de chaque compte : démarrage immédiat depuis le réseau local", &[("Désactivé", "0"), ("Début des vidéos (2 minutes)", "start"), ("Vidéos entières", "full")], "0"),
    ("preload_q", "Qualité préchargée", "Comme les TV : la qualité qu'elles choisiraient (jusqu'à la 4K). Sinon, qualité maximale : la version préchargée est lue à la place d'une meilleure (démarrage immédiat)", &[("Comme les TV", "tv"), ("720p", "720"), ("1080p", "1080"), ("1440p", "1440")], "tv"),
    ("preload_gb", "Place du préchargement", "Au-delà, les vidéos préchargées les plus anciennes sont effacées", &[("2 Go", "2"), ("5 Go", "5"), ("10 Go", "10"), ("20 Go", "20"), ("50 Go", "50")], "10"),
    ("notify", "Nouvelles vidéos des abonnements", "Les TV affichent une notification pour chaque nouvelle vidéo d'une chaîne dont la cloche est activée, ou de toutes les chaînes", &[("Chaînes avec la cloche", "bell"), ("Toutes les chaînes", "all"), ("Aucune notification", "0")], "bell"),
];

/// Page d'administration : droits, puis (administrateur) réglages, informations et actions.
///   A <0|1> TAB message      droits de ce profil sur cette TV
///   i TAB titre TAB valeur   information
///   c TAB clé TAB titre TAB description TAB valeur TAB libellé=valeur|…
///   a TAB id TAB titre TAB description TAB bouton TAB question de confirmation
pub fn page(hdr: &str, dev: &str) -> Result<String, String> {
    let tv = &hdr_parts(hdr).0;
    let mut o = String::new();
    let me = code(tv);
    if rule_for(tv, dev).is_some() && !trusted(hdr) {
        o.push_str(&format!("A 0\tCette TV ({me}) n'a pas présenté sa clé secrète : droits refusés. Si l'appli a été effacée, retirez sa clé (champ « key ») dans data/tvs.json sur le serveur, puis relancez l'appli\n"));
        o.push_str(&format!("i\tNom de code de cette TV\t{me}\n"));
        return Ok(o);
    }
    let Some(rule) = rule_for(tv, dev) else {
        o.push_str(&format!("A 0\tPas d'accès administrateur. Sur le serveur, ajoutez dans {RULES} une ligne avec l'e-mail du compte et le nom de code de cette TV : {me}\n"));
        o.push_str(&format!("i\tNom de code de cette TV\t{me}\n"));
        if let Some(m) = email_of(dev) {
            o.push_str(&format!("i\tCompte\t{m}\n"));
        }
        return Ok(o);
    };
    o.push_str(&format!("A 1\tAdministrateur (règle « {} »)\n", crate::clean(&rule)));
    o.push_str(&format!("i\tNom de code de cette TV\t{me}\n"));
    for (k, t, d, opts, _) in OPTS {
        let cur = get(k);
        o.push_str(&format!("c\t{k}\t{t}\t{d}\t{cur}\t{}\n", opts.iter().map(|(l, v)| format!("{l}={v}")).collect::<Vec<_>>().join("|")));
    }
    // informations
    let ha = if get("ha_url").is_empty() || get("ha_webhook").is_empty() { "Non configuré (ha_url et ha_webhook dans data/server.txt)".to_owned() } else { format!("Webhook {} sur {}", get("ha_webhook"), get("ha_url")) };
    o.push_str(&format!("i\tHome Assistant\t{ha}\n"));
    let pot = get("pot_url");
    let pot = if pot.is_empty() { "Non configuré (pot_url dans data/server.txt)".to_owned() } else { format!("{pot} ({} jeton(s) en cache)", crate::pot::count()) };
    o.push_str(&format!("i\tJetons PO\t{pot}\n"));
    o.push_str(&format!("i\tClé des commandes de Home Assistant\t{}\n", get("ha_key")));
    let (n, sz) = crate::preload::stats();
    o.push_str(&format!("i\tVidéos préchargées\t{n} ({:.1} Go)\n", sz as f64 / 1e9));
    let snap = with_tvs(|m| m.clone());
    let mut tvs: Vec<_> = snap.into_iter().collect();
    tvs.sort_by_key(|t| std::cmp::Reverse(t.1.seen));
    o.push_str(&format!("i\tTV connues\t{}\n", tvs.len()));
    for (k, t) in tvs.iter().take(8) {
        let mails: Vec<String> = t.devs.iter().filter_map(|d| email_of(d)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        o.push_str(&format!("i\t{} · {}\t{} · {} · {}\n", crate::clean(if t.name.is_empty() { "TV" } else { &t.name }), code(k), ago(t.seen), crate::clean(&t.ver), crate::clean(&if mails.is_empty() { "aucun compte".into() } else { mails.join(", ") })));
    }
    o.push_str(&format!("i\tComptes Google\t{}\n", crate::acct::accounts().len()));
    let fb = fs::read_to_string("data/feedback.txt").unwrap_or_default();
    o.push_str(&format!("i\tAvis reçus\t{}\n", fb.lines().count()));
    o.push_str(&format!("i\tServeur\tultimate-agent-tube {}\n", env!("CARGO_PKG_VERSION")));
    o.push_str("a\thome\tVider l'accueil en mémoire\tToutes les TV rechargeront leur accueil depuis YouTube\tVider\t\n");
    o.push_str("a\tpreload_clear\tEffacer les vidéos préchargées\tLe préchargement recommencera depuis le début\tEffacer\tEffacer toutes les vidéos préchargées ?\n");
    Ok(o)
}

fn need(hdr: &str, dev: &str) -> Result<String, String> {
    if !trusted(hdr) {
        return Err("TV non reconnue (clé absente ou fausse)".into());
    }
    rule_for(&hdr_parts(hdr).0, dev).ok_or_else(|| "accès administrateur refusé".to_owned())
}

/// Réglage modifié depuis la TV (administrateur seulement, valeur parmi les choix).
pub fn set_opt(hdr: &str, dev: &str, k: &str, v: &str) -> Result<String, String> {
    let rule = need(hdr, dev)?;
    let tv = &hdr_parts(hdr).0;
    let o = OPTS.iter().find(|o| o.0 == k).ok_or("réglage inconnu")?;
    if !o.3.iter().any(|x| x.1 == v) {
        return Err("valeur invalide".into());
    }
    set(k, v)?;
    println!("administration : {k} = {v} (TV {}, règle « {rule} »)", code(tv));
    Ok("ok\n".into())
}

/// Action depuis la TV (administrateur seulement).
pub fn act(hdr: &str, dev: &str, a: &str) -> Result<String, String> {
    let rule = need(hdr, dev)?;
    let tv = &hdr_parts(hdr).0;
    println!("administration : action {a} (TV {}, règle « {rule} »)", code(tv));
    match a {
        "home" => {
            crate::home::clear_cache();
            Ok("m Accueil vidé\n".into())
        }
        "preload_clear" => {
            crate::preload::clear();
            Ok("m Vidéos préchargées effacées\n".into())
        }
        _ => Err("action inconnue".into()),
    }
}

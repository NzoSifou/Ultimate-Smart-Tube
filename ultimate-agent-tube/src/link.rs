//! Liaison de la session web (historique YouTube) depuis un ordinateur, sur le serveur du home lab :
//! la TV demande un code (affiché à l'écran), la personne ouvre la page du serveur, saisit le code et donne
//! les cookies youtube.com ; le serveur les vérifie et les garde pour tout le compte de la TV.
//! Un code ne sert qu'une fois et expire au bout de 10 min : plusieurs personnes peuvent lier en même temps.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct Code {
    acct: String,
    tv_name: String,
    at: Instant,
    /// liée : nom du compte de la session web
    done: Option<String>,
}

static CODES: Mutex<Option<HashMap<String, Code>>> = Mutex::new(None);
/// essais de code faux (fenêtre de 10 min) : au-delà de 30, la page refuse
static FAILS: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));
const TTL: Duration = Duration::from_secs(600);
/// sans 0/O, 1/I/L : lisible sur la TV
const ALPHA: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

fn norm_code(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

/// Instance Ultimate Firefox : adresse de sa vue web (signal de vie du contrôleur), et connexions demandées
/// sur la page : jeton de la session -> (code de la TV, mot de passe de la vue, demandée à, transmise au contrôleur).
static FF_VIEW: Mutex<Option<(String, Instant)>> = Mutex::new(None);
struct FfSess {
    code: String,
    pw: String,
    at: Instant,
    sent: bool,
    done: bool,
}
static FF: Mutex<Option<HashMap<String, FfSess>>> = Mutex::new(None);
/// codes dont la fenêtre Firefox a été fermée avant la fin (la page de liaison l'affiche)
static FF_CANCELLED: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const FF_TTL: Duration = Duration::from_secs(15 * 60);

fn rnd(n: usize) -> String {
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 ^ (std::process::id() as u64) << 32 | 1;
    let mut s = String::new();
    // mélange avec l'adresse d'une variable (ASLR) : imprévisible d'un démarrage à l'autre
    x ^= &s as *const String as u64;
    for _ in 0..n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push(ALPHA[(x % ALPHA.len() as u64) as usize] as char);
    }
    s
}

/// Jeton du pont Firefox (data/push_token.txt, créé au premier démarrage, affiché dans la console).
pub fn token() -> String {
    if let Ok(t) = std::fs::read_to_string("data/push_token.txt") {
        if t.trim().len() >= 16 {
            return t.trim().to_owned();
        }
    }
    let t = rnd(24);
    let _ = std::fs::create_dir_all("data");
    let _ = std::fs::write("data/push_token.txt", &t);
    t
}

fn auth(tok: &str, view: &str) -> Result<(), String> {
    if tok.is_empty() || tok != token() {
        return Err("jeton du pont refusé".into());
    }
    let view = view.trim().trim_end_matches('/');
    if view.starts_with("http") && view.len() < 200 {
        *FF_VIEW.lock().unwrap() = Some((view.to_owned(), Instant::now()));
    }
    Ok(())
}

/// Contrôleur Firefox (toutes les 2 s) : « s jeton motdepasse » à ouvrir, « k jeton » à fermer.
pub fn ff_poll(tok: &str, view: &str) -> Result<String, String> {
    auth(tok, view)?;
    let mut g = FF.lock().unwrap();
    let m = g.get_or_insert_default();
    let mut o = String::from("ok\n");
    let gone: Vec<String> = m.iter().filter(|(_, x)| x.done || x.at.elapsed() > FF_TTL).map(|(k, _)| k.clone()).collect();
    for k in gone {
        m.remove(&k);
        o.push_str(&format!("k {k}\n"));
    }
    for (k, x) in m.iter_mut().filter(|(_, x)| !x.sent) {
        x.sent = true;
        o.push_str(&format!("s {k} {}\n", x.pw));
    }
    Ok(o)
}

/// Cookies d'un Firefox temporaire où la personne vient de se connecter : session liée au compte du code.
pub fn push(tok: &str, view: &str, sess: &str, body: &str) -> Result<String, String> {
    auth(tok, view)?;
    let code = FF.lock().unwrap().as_ref().and_then(|m| m.get(sess)).filter(|x| !x.done).map(|x| x.code.clone()).ok_or("connexion inconnue ou terminée")?;
    let c = norm_cookies(body).ok_or("cookies youtube.com incomplets")?;
    let n = complete_ff(&code, &c)?;
    if let Some(x) = FF.lock().unwrap().get_or_insert_default().get_mut(sess) {
        x.done = true;
    }
    Ok(format!("ok\nn {n}\n"))
}

/// Lie la session au compte du code (le serveur la renouvelle ensuite lui-même).
fn complete_ff(code: &str, c: &str) -> Result<String, String> {
    let acct = {
        let g = CODES.lock().unwrap();
        g.as_ref().and_then(|m| m.get(code)).filter(|x| x.at.elapsed() < TTL && x.done.is_none()).map(|x| x.acct.clone())
    }
    .ok_or("code expiré")?;
    let name = crate::history::link(&acct, c)?;
    crate::history::mark_ff(&acct, false);
    if let Some(x) = CODES.lock().unwrap().get_or_insert_default().get_mut(code) {
        x.done = Some(name.clone());
    }
    println!("liaison web : session de « {name} » liée depuis Firefox (code {code})");
    Ok(name)
}

/// Fenêtre Firefox fermée sur la page avant la fin : ce Firefox est fermé (le contrôleur reçoit « k jeton »).
pub fn ff_cancel(sess: &str) -> Result<String, String> {
    let mut g = FF.lock().unwrap();
    match g.get_or_insert_default().get_mut(sess) {
        Some(x) if !x.done => {
            x.done = true;
            println!("liaison web : connexion Firefox annulée (code {}, fenêtre fermée)", x.code);
            let mut c = FF_CANCELLED.lock().unwrap();
            let c = c.get_or_insert_default();
            c.retain(|_, t| t.elapsed() < TTL);
            c.insert(x.code.clone(), Instant::now());
            Ok("ok\n".into())
        }
        _ => Ok("ok\n".into()),
    }
}

/// Pour la page : « v adresse » si le contrôleur Firefox s'est signalé il y a moins d'une minute, sinon « v ».
pub fn ff_info() -> String {
    match FF_VIEW.lock().unwrap().as_ref().filter(|v| v.1.elapsed() < Duration::from_secs(60)) {
        Some((u, _)) => format!("v {u}\n"),
        None => "v\n".into(),
    }
}

/// Connexion Google demandée sur la page pour un code : un Firefox temporaire s'ouvre pour cette personne ;
/// renvoie « wait » et l'adresse de sa vue (jeton et mot de passe propres à cette connexion).
pub fn ff_start(body: &str) -> Result<String, String> {
    let field = |k: &str| body.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|x| x.strip_prefix('='))).map(form_dec).unwrap_or_default();
    let code = norm_code(&field("code"));
    let ok = CODES.lock().unwrap().as_ref().and_then(|m| m.get(&code)).is_some_and(|c| c.at.elapsed() < TTL && c.done.is_none());
    if !ok {
        FAILS.lock().unwrap().0 += 1;
        return Err("Code inconnu ou expiré : vérifiez le code affiché sur la TV.".into());
    }
    let view = FF_VIEW.lock().unwrap().as_ref().filter(|v| v.1.elapsed() < Duration::from_secs(60)).map(|v| v.0.clone()).ok_or("Navigateur du home lab indisponible : utilisez la méthode manuelle.")?;
    let mut g = FF.lock().unwrap();
    let m = g.get_or_insert_default();
    if m.values().filter(|x| !x.done).count() >= 6 {
        return Err("Trop de connexions en cours : réessayez dans quelques minutes.".into());
    }
    FF_CANCELLED.lock().unwrap().get_or_insert_default().remove(&code);
    // un seul Firefox par code (la page relancée réutilise le même)
    m.retain(|_, x| x.code != code || x.done);
    let (tok, pw) = (rnd(20), rnd(8));
    m.insert(tok.clone(), FfSess { code: code.clone(), pw: pw.clone(), at: Instant::now(), sent: false, done: false });
    println!("liaison web : connexion Firefox demandée (code {code})");
    let u = format!("{view}/ut.html?path=websockify%3Ftoken%3D{tok}&password={pw}");
    Ok(format!("wait\nu {u}\n"))
}

/// Nouveau code pour la TV : « c CODE », « u adresse de la page ».
pub fn new_code(dev: &str, host: &str) -> Result<String, String> {
    let a = crate::acct::account_of(dev).ok_or("TV non connectée à un compte")?;
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 ^ (dev.len() as u64) << 40 | 1;
    for b in dev.bytes() {
        x = x.rotate_left(5) ^ b as u64;
    }
    let mut g = CODES.lock().unwrap();
    let m = g.get_or_insert_default();
    m.retain(|_, c| c.at.elapsed() < TTL);
    // un seul code en cours par TV
    m.retain(|_, c| !(c.acct == a.id && c.done.is_none() && c.tv_name == dev));
    let code = loop {
        let c: String = (0..6)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                ALPHA[(x % ALPHA.len() as u64) as usize] as char
            })
            .collect();
        if !m.contains_key(&c) {
            break c;
        }
    };
    m.insert(code.clone(), Code { acct: a.id.clone(), tv_name: dev.to_owned(), at: Instant::now(), done: None });
    // nom local (mDNS + nginx sur l'hôte), et l'adresse IP en secours
    let url = std::env::var("UT_PUBLIC_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| "http://ultimate-smart-tube.local".into());
    println!("liaison web : code {code} pour « {} » ({dev})", a.name);
    Ok(format!("c {code}\nu {url}\ni http://{host}\n"))
}

/// État d'un code (la TV interroge pendant qu'elle l'affiche) : « s wait », « s ok » + « n nom », « s gone ».
pub fn status(code: &str) -> String {
    let code = norm_code(code);
    let cancelled = FF_CANCELLED.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(&code));
    let g = CODES.lock().unwrap();
    match g.as_ref().and_then(|m| m.get(&code)) {
        Some(c) if c.at.elapsed() < TTL => match &c.done {
            Some(n) => format!("s ok\nn {n}\n"),
            None if cancelled => "s cancel\n".into(),
            None => "s wait\n".into(),
        },
        _ => "s gone\n".into(),
    }
}

/// Session web collée : fichier cookies.txt (Netscape) ou en-tête « Cookie: a=b; c=d ».
fn norm_cookies(s: &str) -> Option<String> {
    let mut kv: Vec<String> = Vec::new();
    if s.lines().any(|l| l.split('\t').count() >= 7) {
        for l in s.lines().map(|l| l.strip_prefix("#HttpOnly_").unwrap_or(l)) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 7 && f[0].ends_with("youtube.com") && !f[5].is_empty() {
                let k = format!("{}=", f[5].trim());
                kv.retain(|x| !x.starts_with(&k));
                kv.push(format!("{}={}", f[5].trim(), f[6].trim()));
            }
        }
    } else {
        let h = s.trim().trim_start_matches("Cookie:").trim_start_matches("cookie:").trim();
        kv = h.split(';').map(str::trim).filter(|x| x.contains('=')).map(str::to_owned).collect();
    }
    let h = kv.join("; ");
    (h.contains("SAPISID") && !h.contains(['\r', '\n'])).then_some(h)
}

fn form_dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => o.push(b' '),
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(v) => {
                    o.push(v);
                    i += 2;
                }
                Err(_) => o.push(b'%'),
            },
            c => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// Envoi de la page (formulaire code + cookies) : « ok », « n compte web », « t compte de la TV », ou Err.
pub fn post(body: &str) -> Result<String, String> {
    {
        let mut f = FAILS.lock().unwrap();
        if f.1.is_none_or(|t| t.elapsed() > TTL) {
            *f = (0, Some(Instant::now()));
        }
        if f.0 >= 30 {
            return Err("Trop d'essais : réessayez dans quelques minutes.".into());
        }
    }
    let field = |k: &str| body.split('&').find_map(|kv| kv.strip_prefix(k).and_then(|x| x.strip_prefix('='))).map(form_dec).unwrap_or_default();
    let code = norm_code(&field("code"));
    let acct = {
        let g = CODES.lock().unwrap();
        g.as_ref().and_then(|m| m.get(&code)).filter(|c| c.at.elapsed() < TTL && c.done.is_none()).map(|c| c.acct.clone())
    };
    let Some(acct) = acct else {
        FAILS.lock().unwrap().0 += 1;
        return Err("Code inconnu ou expiré : vérifiez le code affiché sur la TV (il change toutes les 10 minutes).".into());
    };
    let c = norm_cookies(&field("k")).ok_or("Cookies introuvables : il faut ceux de youtube.com, d'un compte connecté (avec SAPISID).")?;
    let name = crate::history::link(&acct, &c)?;
    crate::history::mark_ff(&acct, false);
    let tv = crate::acct::accounts().into_iter().find(|a| a.id == acct).map(|a| a.name).unwrap_or_default();
    if let Some(x) = CODES.lock().unwrap().get_or_insert_default().get_mut(&code) {
        x.done = Some(name.clone());
    }
    println!("liaison web : session de « {name} » liée au compte « {tv} » (code {code})");
    Ok(format!("ok\nn {name}\nt {tv}\n"))
}

pub const PAGE: &str = r###"<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Ultimate Smart Tube</title>
<style>
:root{--bg:#0f0f0f;--card:#1c1c1c;--line:#2e2e2e;--txt:#f1f1f1;--dim:#aaa;--red:#ff0033;--ok:#2ba640}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--txt);font:16px/1.55 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
main{max-width:720px;margin:0 auto;padding:40px 20px 60px}
header{display:flex;align-items:center;gap:14px;margin-bottom:28px}
.logo{width:48px;height:34px;background:var(--red);border-radius:10px;display:grid;place-items:center}
.logo:after{content:"";border-left:14px solid #fff;border-top:9px solid transparent;border-bottom:9px solid transparent;margin-left:3px}
h1{font-size:22px;margin:0}header p{margin:0;color:var(--dim);font-size:14px}
.card{background:var(--card);border:1px solid var(--line);border-radius:16px;padding:24px;margin-bottom:18px}
h2{font-size:17px;margin:0 0 6px}.dim{color:var(--dim);font-size:14px;margin:0}
.code{width:100%;margin-top:14px;background:#111;border:2px solid var(--line);border-radius:12px;color:var(--txt);
 font:700 34px/1 ui-monospace,Consolas,monospace;letter-spacing:.35em;text-align:center;padding:16px 8px;text-transform:uppercase}
.code:focus,textarea:focus{outline:none;border-color:#3ea6ff}
ol{list-style:none;padding:0;margin:14px 0 0;counter-reset:s}
ol li{counter-increment:s;position:relative;padding:0 0 14px 44px}
ol li:before{content:counter(s);position:absolute;left:0;top:0;width:28px;height:28px;border-radius:50%;background:#2a2a2a;
 display:grid;place-items:center;font-weight:700;font-size:14px}
b{font-weight:600}kbd,code{background:#2a2a2a;border-radius:6px;padding:1px 6px;font-size:14px}
.drop{margin-top:6px;border:2px dashed #444;border-radius:14px;padding:26px;text-align:center;cursor:pointer;transition:.15s}
.drop.on,.drop:hover{border-color:#3ea6ff;background:#162332}.drop.got{border-color:var(--ok);border-style:solid;background:#14261a}
details{margin-top:12px}summary{cursor:pointer;color:var(--dim);font-size:14px}
textarea{width:100%;height:110px;margin-top:10px;background:#111;color:var(--txt);border:1px solid var(--line);border-radius:10px;padding:10px;font:13px ui-monospace,Consolas,monospace}
button{width:100%;border:0;border-radius:24px;background:var(--txt);color:#0f0f0f;font-weight:700;font-size:16px;padding:14px;cursor:pointer}
button:disabled{opacity:.4;cursor:default}
button.sec{margin-top:14px;background:#3ea6ff;color:#0f0f0f}
.msg{display:none;border-radius:14px;padding:18px 20px;margin-top:18px}
.msg.ok{display:block;background:#14261a;border:1px solid var(--ok)}.msg.err{display:block;background:#2a1414;border:1px solid #c62828}
.note{color:var(--dim);font-size:13px;text-align:center;margin-top:22px}
</style></head><body><main>
<header><div class="logo"></div><div><h1>Ultimate Smart Tube</h1><p>Lier l'historique YouTube à la TV</p></div></header>

<div class="card"><h2>1. Code de la TV</h2>
<p class="dim">Sur la TV : Paramètres → Historique YouTube → <b>Lier la session web</b>.</p>
<input id="code" class="code" maxlength="7" autocomplete="off" spellcheck="false" placeholder="······"></div>

<div class="card" id="ff" hidden><h2>2. Se connecter à Google</h2>
<p class="dim">Le plus simple : une fenêtre Firefox privée du home lab s'ouvre dans un nouvel onglet. Connectez-vous à votre
compte Google dedans ; elle se ferme toute seule dès que c'est fait, et le serveur garde ensuite la session en vie.</p>
<button id="ffgo" class="sec" disabled>Ouvrir la connexion Google</button>
<p class="dim" id="ffst" style="margin-top:10px"></p>
</div>

<div class="card"><h2 id="mt">2. Session YouTube de ce compte</h2>
<ol>
<li>Ouvrez une <b>fenêtre de navigation privée</b> (Firefox de préférence : <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>P</kbd>) et connectez-vous à <b>youtube.com</b> avec le compte de la TV.</li>
<li>Exportez les cookies de youtube.com avec l'extension <b>« cookies.txt »</b> (autorisée en navigation privée), ou copiez l'en-tête <code>cookie</code> depuis <kbd>F12</kbd> → Réseau.</li>
<li>Déposez le fichier ci-dessous, puis <b>fermez la fenêtre privée sans vous déconnecter</b>.</li>
</ol>
<div id="drop" class="drop"><b>Déposez cookies.txt ici</b><br><span class="dim">ou cliquez pour le choisir</span></div>
<input id="file" type="file" accept=".txt,text/plain" hidden>
<details><summary>Ou collez l'en-tête Cookie</summary><textarea id="k" placeholder="VISITOR_INFO1_LIVE=…; SAPISID=…; …"></textarea></details>
</div>

<button id="go" disabled>Lier la session</button>
<div id="msg" class="msg"></div>
<p class="note">La session reste sur le serveur de votre home lab, qui la renouvelle tout seul.<br>Elle sert à toutes les TV connectées à ce compte.</p>
</main>
<script>
const $=id=>document.getElementById(id),code=$('code'),k=$('k'),go=$('go'),drop=$('drop'),msg=$('msg');
const fix=()=>{let v=code.value.toUpperCase().replace(/[^A-Z0-9]/g,'').slice(0,6);code.value=v.length>3?v.slice(0,3)+' '+v.slice(3):v;check()};
const check=()=>go.disabled=code.value.replace(/\s/g,'').length<6||!k.value.trim();
const ffgo=$('ffgo'),ffst=$('ffst');let view='',timer=0,ffw=null,fft='';
const check2=()=>{ffgo.disabled=code.value.replace(/\s/g,'').length<6};
code.oninput=()=>{fix();check2()};k.oninput=check;
fetch('/v1/web/ff').then(r=>r.text()).then(t=>{view=(t.match(/^v (.*)$/m)||[])[1]||'';if(view){$('ff').hidden=false;$('mt').textContent='Ou manuellement'}});
const done=n=>{clearInterval(timer);ffst.textContent='';try{if(ffw&&!ffw.closed)ffw.close()}catch(e){}window.focus();show(true,'<h2>✓ Session de « '+esc(n)+' » liée</h2><p class="dim">La TV l\'affiche dans quelques secondes. Le navigateur du home lab garde la session en vie : laissez-le connecté.</p>');ffgo.textContent='Session liée'};
ffgo.onclick=async()=>{ffgo.disabled=true;
 const w=window.open('about:blank','_blank');ffw=w;
 const r=await fetch('/lier/ff',{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded'},body:'code='+encodeURIComponent(code.value)});
 const t=await r.text();
 if(!r.ok){if(w)w.close();show(false,'<h2>Impossible de lier</h2><p class="dim">'+esc(t.replace(/^e /,''))+'</p>');check2();return}
 const u=(t.match(/^u (.*)$/m)||[])[1]||'';fft=(u.match(/token%3D([A-Z0-9]+)/)||[])[1]||'';
 const uu=u+'&srv='+encodeURIComponent(location.origin);
 if(w)w.location=uu;else ffw=window.open(uu,'_blank');
 ffst.innerHTML='Connectez-vous à Google dans l\'onglet qui vient de s\'ouvrir (Firefox met quelques secondes à apparaître). <b>En attente…</b>';
 const c=code.value.replace(/\s/g,'');
 timer=setInterval(async()=>{const s=await (await fetch('/v1/web/status?c='+c)).text();
  if(s.includes('s ok'))done((s.match(/^n (.*)$/m)||[])[1]||'');
  else if(s.includes('s cancel')||(ffw&&ffw.closed)){clearInterval(timer);ffst.textContent='';fetch('/v1/web/ff/cancel?t='+fft);
   show(false,'<h2>Connexion non aboutie</h2><p class="dim">La fenêtre Firefox a été fermée avant la fin de la connexion à Google : la session n\'a pas été liée. Cliquez de nouveau sur « Ouvrir la connexion Google » pour recommencer.</p>');check2()}
  else if(s.includes('s gone')){clearInterval(timer);ffst.textContent='Code expiré : affichez-en un nouveau sur la TV.';check2()}},1500)};
const load=f=>{if(!f)return;const r=new FileReader();r.onload=()=>{k.value=r.result;drop.classList.add('got');drop.innerHTML='<b>✓ '+f.name+'</b><br><span class="dim">fichier chargé</span>';check()};r.readAsText(f)};
drop.onclick=()=>$('file').click();$('file').onchange=e=>load(e.target.files[0]);
drop.ondragover=e=>{e.preventDefault();drop.classList.add('on')};drop.ondragleave=()=>drop.classList.remove('on');
drop.ondrop=e=>{e.preventDefault();drop.classList.remove('on');load(e.dataTransfer.files[0])};
const show=(ok,h)=>{msg.className='msg '+(ok?'ok':'err');msg.innerHTML=h};
const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
go.onclick=async()=>{go.disabled=true;go.textContent='Vérification auprès de YouTube…';
 try{const r=await fetch('/lier',{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded'},
  body:'code='+encodeURIComponent(code.value)+'&k='+encodeURIComponent(k.value)});const t=await r.text();
  if(r.ok){const n=(t.match(/^n (.*)$/m)||[])[1]||'',tv=(t.match(/^t (.*)$/m)||[])[1]||'';
   show(true,'<h2>✓ Session de « '+esc(n)+' » liée</h2><p class="dim">'+(tv&&tv!==n?'Compte de la TV : « '+esc(tv)+' ». ':'')+'La TV l\'affiche dans quelques secondes. Vous pouvez fermer la fenêtre privée <b>sans vous déconnecter</b>.</p>');
   go.textContent='Session liée'}
  else{show(false,'<h2>Impossible de lier</h2><p class="dim">'+esc(t.replace(/^e /,''))+'</p>');go.textContent='Lier la session';check()}}
 catch(e){show(false,'<h2>Serveur injoignable</h2><p class="dim">'+esc(String(e))+'</p>');go.textContent='Lier la session';check()}};
code.focus();
</script></body></html>"###;

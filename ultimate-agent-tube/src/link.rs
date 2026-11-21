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
    let url = std::env::var("UT_PUBLIC_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| format!("http://{host}"));
    println!("liaison web : code {code} pour « {} » ({dev})", a.name);
    Ok(format!("c {code}\nu {url}\n"))
}

/// État d'un code (la TV interroge pendant qu'elle l'affiche) : « s wait », « s ok » + « n nom », « s gone ».
pub fn status(code: &str) -> String {
    let g = CODES.lock().unwrap();
    match g.as_ref().and_then(|m| m.get(&norm_code(code))) {
        Some(c) if c.at.elapsed() < TTL => match &c.done {
            Some(n) => format!("s ok\nn {n}\n"),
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
.msg{display:none;border-radius:14px;padding:18px 20px;margin-top:18px}
.msg.ok{display:block;background:#14261a;border:1px solid var(--ok)}.msg.err{display:block;background:#2a1414;border:1px solid #c62828}
.note{color:var(--dim);font-size:13px;text-align:center;margin-top:22px}
</style></head><body><main>
<header><div class="logo"></div><div><h1>Ultimate Smart Tube</h1><p>Lier l'historique YouTube à la TV</p></div></header>

<div class="card"><h2>1. Code de la TV</h2>
<p class="dim">Sur la TV : Paramètres → Historique YouTube → <b>Lier la session web</b>.</p>
<input id="code" class="code" maxlength="7" autocomplete="off" spellcheck="false" placeholder="······"></div>

<div class="card"><h2>2. Session YouTube de ce compte</h2>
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
code.oninput=fix;k.oninput=check;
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

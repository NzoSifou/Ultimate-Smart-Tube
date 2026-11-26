//! Réglages des TV synchronisés par compte (Paramètres › Système › Synchroniser les réglages), et sauvegardes.
//!
//! data/prefs/<compte>.txt : « t=<unix> » puis les réglages (clé=valeur) ; le dernier envoyé l'emporte.
//! data/prefs/<compte>.bak.<unix> : sauvegardes (« Sauvegarder les réglages »), les 5 dernières.
use std::fs;

const DIR: &str = "data/prefs";

fn acc_file(acc: &str) -> String {
    format!("{DIR}/{}.txt", acc.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect::<String>())
}

/// Réglages envoyés par une TV : lignes « clé=valeur » vérifiées.
fn clean(body: &str) -> Result<String, String> {
    if body.len() > 32 << 10 {
        return Err("réglages trop longs".into());
    }
    let mut o = String::new();
    for l in body.lines() {
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() || k.len() > 40 || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || v.len() > 4000 || v.contains(['\r', '\t']) {
            continue;
        }
        o.push_str(&format!("{k}={v}\n"));
    }
    Ok(o)
}

fn read(path: &str) -> (u64, String) {
    let s = fs::read_to_string(path).unwrap_or_default();
    let t = s.lines().next().and_then(|l| l.strip_prefix("t=")).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    (t, s.lines().skip(1).map(|l| format!("{l}\n")).collect())
}

fn write(path: &str, t: u64, body: &str) -> Result<(), String> {
    let _ = fs::create_dir_all(DIR);
    fs::write(format!("{path}.tmp"), format!("t={t}\n{body}")).and_then(|_| fs::rename(format!("{path}.tmp"), path)).map_err(|e| e.to_string())
}

/// Réglages du compte : « t <horodatage> » (0 : aucun) puis les lignes.
pub fn get(acc: &str) -> String {
    let (t, b) = read(&acc_file(acc));
    format!("t {t}\n{b}")
}

/// Nouveaux réglages du compte (envoyés par une TV après un changement) : « t <horodatage> ».
pub fn put(acc: &str, body: &str) -> Result<String, String> {
    let b = clean(body)?;
    let t = crate::admin::unix().max(read(&acc_file(acc)).0 + 1);
    write(&acc_file(acc), t, &b)?;
    Ok(format!("t {t}\n"))
}

fn backups(acc: &str) -> Vec<(u64, String)> {
    let pre = format!("{}.bak.", acc_file(acc).trim_start_matches(&format!("{DIR}/")).trim_end_matches(".txt"));
    let mut v: Vec<(u64, String)> = fs::read_dir(DIR)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix(&pre).and_then(|t| t.parse().ok()).map(|t| (t, e.path().to_string_lossy().into_owned()))
        })
        .collect();
    v.sort();
    v
}

/// Sauvegarde des réglages envoyés (ceux de la TV qui la demande) ; les 5 dernières sont gardées.
pub fn backup(acc: &str, body: &str) -> Result<String, String> {
    let b = clean(body)?;
    let t = crate::admin::unix();
    let p = format!("{DIR}/{}.bak.{t}", acc_file(acc).trim_start_matches(&format!("{DIR}/")).trim_end_matches(".txt"));
    write(&p, t, &b)?;
    let v = backups(acc);
    for (_, f) in v.iter().take(v.len().saturating_sub(5)) {
        let _ = fs::remove_file(f);
    }
    Ok(format!("m Réglages sauvegardés sur le serveur ({} sauvegarde{})\n", v.len().min(5), if v.len() > 1 { "s" } else { "" }))
}

/// Dernière sauvegarde : « b <horodatage> », « t <nouvel horodatage> » puis les lignes ; elle devient aussi les
/// réglages synchronisés du compte.
pub fn restore(acc: &str) -> Result<String, String> {
    let (bt, f) = backups(acc).pop().ok_or("aucune sauvegarde sur le serveur")?;
    let (_, b) = read(&f);
    let t = crate::admin::unix().max(read(&acc_file(acc)).0 + 1);
    write(&acc_file(acc), t, &b)?;
    Ok(format!("b {bt}\nt {t}\n{b}"))
}

//! Appels Java minimalistes (AudioTrack HW_AV_SYNC) depuis les threads Rust.
use jni_sys::*;
use std::ffi::{CString, c_void};
use std::ptr::null_mut;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicPtr, AtomicUsize};

static VM: AtomicPtr<JavaVM> = AtomicPtr::new(null_mut());
static CLS: AtomicPtr<_jobject> = AtomicPtr::new(null_mut());
static M: [AtomicUsize; SIG.len()] = [const { AtomicUsize::new(0) }; SIG.len()];

const SIG: [(&str, &str); 21] = [("ao", "(III)I"), ("aw", "(Ljava/nio/ByteBuffer;IJI)I"), ("ap", "(I)V"), ("apos", "()J"), ("ar", "()V"), ("sid", "()I"), ("ko", "(I)V"), ("vr", "(IIIII)V"), ("vre", "()V"), ("rs", "()V"), ("ver", "()I"), ("inst", "(Ljava/lang/String;)V"), ("voice", "(I)V"), ("ime", "(ILjava/lang/String;)V"), ("vol", "(I)V"), ("front", "()V"), ("wn", "(Ljava/lang/String;)V"), ("notif", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"), ("ch", "(Ljava/lang/String;)V"), ("gv", "()I"), ("keep", "(I)V")];

pub unsafe fn init(env: *mut JNIEnv, cls: jclass) {
    unsafe {
        if !CLS.load(Relaxed).is_null() {
            return;
        }
        let mut vm = null_mut();
        ((**env).GetJavaVM.unwrap())(env, &mut vm);
        VM.store(vm, Relaxed);
        CLS.store(((**env).NewGlobalRef.unwrap())(env, cls), Relaxed);
        for (i, (n, s)) in SIG.iter().enumerate() {
            let (n, s) = (CString::new(*n).unwrap(), CString::new(*s).unwrap());
            M[i].store(((**env).GetStaticMethodID.unwrap())(env, cls, n.as_ptr(), s.as_ptr()) as usize, Relaxed);
        }
    }
}

fn env() -> *mut JNIEnv {
    unsafe {
        let vm = VM.load(Relaxed);
        let mut e: *mut c_void = null_mut();
        ((**vm).AttachCurrentThread.unwrap())(vm, &mut e, null_mut());
        e as *mut JNIEnv
    }
}

pub fn detach() {
    unsafe {
        let vm = VM.load(Relaxed);
        ((**vm).DetachCurrentThread.unwrap())(vm);
    }
}

unsafe fn exc(e: *mut JNIEnv) -> bool {
    unsafe {
        if ((**e).ExceptionCheck.unwrap())(e) != 0 {
            ((**e).ExceptionDescribe.unwrap())(e);
            ((**e).ExceptionClear.unwrap())(e);
            return true;
        }
        false
    }
}

#[inline]
fn mid(i: usize) -> jmethodID {
    M[i].load(Relaxed) as jmethodID
}

/// Réserve un audio session id (la vidéo tunneled s'y attache avant que l'audio soit prêt).
pub fn sid() -> i32 {
    unsafe {
        let e = env();
        let r = ((**e).CallStaticIntMethodA.unwrap())(e, CLS.load(Relaxed), mid(5), [].as_ptr());
        if exc(e) { -1 } else { r }
    }
}

/// Crée l'AudioTrack HW_AV_SYNC sur la session `sid`.
pub fn ao(rate: i32, ch: i32, sid: i32) -> i32 {
    unsafe {
        let e = env();
        let a = [jvalue { i: rate }, jvalue { i: ch }, jvalue { i: sid }];
        let r = ((**e).CallStaticIntMethodA.unwrap())(e, CLS.load(Relaxed), mid(0), a.as_ptr());
        if exc(e) { -1 } else { r }
    }
}

/// Écrit n octets PCM (zéro copie via DirectByteBuffer) avec horodatage ns.
pub fn aw(p: *mut u8, n: i32, ts_ns: i64, blocking: bool) -> i32 {
    unsafe {
        let e = env();
        let bb = ((**e).NewDirectByteBuffer.unwrap())(e, p as *mut c_void, n as jlong);
        let a = [jvalue { l: bb }, jvalue { i: n }, jvalue { j: ts_ns }, jvalue { i: blocking as i32 }];
        let r = ((**e).CallStaticIntMethodA.unwrap())(e, CLS.load(Relaxed), mid(1), a.as_ptr());
        ((**e).DeleteLocalRef.unwrap())(e, bb);
        if exc(e) { -1 } else { r }
    }
}

pub fn ap(play: bool) {
    unsafe {
        let e = env();
        let a = [jvalue { i: play as i32 }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(2), a.as_ptr());
        exc(e);
    }
}

pub fn apos() -> i64 {
    unsafe {
        let e = env();
        let r = ((**e).CallStaticLongMethodA.unwrap())(e, CLS.load(Relaxed), mid(3), [].as_ptr());
        if exc(e) { -1 } else { r }
    }
}

pub fn ar() {
    unsafe {
        let e = env();
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(4), [].as_ptr());
        exc(e);
    }
}

/// Garder l'écran allumé (lecture) ou laisser la veille de la TV se déclencher.
/// Volume de la TV (son Android, 0 à 100 %), réglé depuis le téléphone (cast).
pub fn volume(pct: i32) {
    unsafe {
        let e = env();
        let a = [jvalue { i: pct.clamp(0, 100) }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(14), a.as_ptr());
        exc(e);
    }
}

/// Appli ramenée au premier plan (vidéo reçue d'un téléphone alors qu'elle était fermée ou en arrière-plan).
pub fn front() {
    unsafe {
        let e = env();
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(15), [].as_ptr());
        exc(e);
    }
}

pub fn keep_on(on: bool) {
    unsafe {
        let e = env();
        let a = [jvalue { i: on as i32 }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(6), a.as_ptr());
        exc(e);
    }
}

/// Place la vidéo dans le rectangle (x, y, w, h) en `ms` millisecondes (plein écran : 0, 0, largeur, hauteur).
pub fn vr(x: i32, y: i32, w: i32, h: i32, ms: i32) {
    unsafe {
        let e = env();
        let a = [jvalue { i: x }, jvalue { i: y }, jvalue { i: w }, jvalue { i: h }, jvalue { i: ms }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(7), a.as_ptr());
        exc(e);
    }
}

/// Recrée la surface vidéo (libère les tampons gardés par sa file).
pub fn vre() {
    unsafe {
        let e = env();
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(8), [].as_ptr());
        exc(e);
    }
}

/// Redémarre l'appli (gardé pour usage futur).
#[allow(dead_code)]
pub fn rs() {
    unsafe {
        let e = env();
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(9), [].as_ptr());
        exc(e);
    }
}

/// Version installée de l'appli (versionCode).
pub fn ver() -> i64 {
    unsafe {
        let e = env();
        let r = ((**e).CallStaticIntMethodA.unwrap())(e, CLS.load(Relaxed), mid(10), [].as_ptr());
        if exc(e) { 0 } else { r as i64 }
    }
}

/// Installe l'APK téléchargé (Android demande confirmation).
/// Rangée « Continuer à regarder » de l'accueil d'Android TV (lignes « id TAB titre TAB position TAB durée TAB
/// date », en ms). À appeler depuis le fil de l'interface (attaché à Java pour toute sa vie).
pub fn watch_next(data: &str) {
    unsafe {
        let e = env();
        let c = CString::new(data.replace('\0', "")).unwrap();
        let js = ((**e).NewStringUTF.unwrap())(e, c.as_ptr());
        let a = [jvalue { l: js }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(16), a.as_ptr());
        ((**e).DeleteLocalRef.unwrap())(e, js);
        exc(e);
    }
}

/// Volume multimédia de la TV en % (-1 : inconnu).
pub fn volume_get() -> i32 {
    unsafe {
        let e = env();
        let r = ((**e).CallStaticIntMethodA.unwrap())(e, CLS.load(Relaxed), mid(19), [].as_ptr());
        if exc(e) { -1 } else { r }
    }
}

/// Chaînes de l'écran d'accueil d'Android TV (lanceur) : blocs « #clé TAB nom » suivis des vidéos
/// « id TAB titre TAB durée_ms TAB position_ms ». Fil de l'interface seulement.
pub fn channels(data: &str) {
    unsafe {
        let e = env();
        let c = CString::new(data.replace('\0', "")).unwrap();
        let js = ((**e).NewStringUTF.unwrap())(e, c.as_ptr());
        let a = [jvalue { l: js }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(18), a.as_ptr());
        ((**e).DeleteLocalRef.unwrap())(e, js);
        exc(e);
    }
}

/// Notification Android d'une nouvelle vidéo (ouvre la vidéo). Fil de l'interface seulement.
pub fn notif(id: &str, title: &str, text: &str) {
    unsafe {
        let e = env();
        let s: Vec<_> = [id, title, text].iter().map(|t| CString::new(t.replace('\0', "")).unwrap()).collect();
        let js: Vec<_> = s.iter().map(|c| ((**e).NewStringUTF.unwrap())(e, c.as_ptr())).collect();
        let a = [jvalue { l: js[0] }, jvalue { l: js[1] }, jvalue { l: js[2] }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(17), a.as_ptr());
        for j in js {
            ((**e).DeleteLocalRef.unwrap())(e, j);
        }
        exc(e);
    }
}

pub fn inst(path: &str) {
    unsafe {
        let e = env();
        let c = CString::new(path).unwrap();
        let js = ((**e).NewStringUTF.unwrap())(e, c.as_ptr());
        let a = [jvalue { l: js }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(11), a.as_ptr());
        ((**e).DeleteLocalRef.unwrap())(e, js);
        exc(e);
    }
}

/// Recherche vocale : démarre (true) ou arrête l'écoute.
pub fn voice(on: bool) {
    unsafe {
        let e = env();
        let a = [jvalue { i: on as i32 }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(12), a.as_ptr());
        exc(e);
    }
}

/// Clavier TV (clavier du système) : ouvert avec le texte `t`, ou fermé.
pub fn ime(on: bool, t: &str) {
    ime_mode(on as i32, t);
}

/// Clavier TV : 0 fermé, 1 recherche, 2 saisie d'une adresse (clavier d'adresse, touche OK).
pub fn ime_mode(mode: i32, t: &str) {
    unsafe {
        let e = env();
        let c = CString::new(t.replace('\0', "")).unwrap();
        let js = ((**e).NewStringUTF.unwrap())(e, c.as_ptr());
        let a = [jvalue { i: mode }, jvalue { l: js }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(13), a.as_ptr());
        ((**e).DeleteLocalRef.unwrap())(e, js);
        exc(e);
    }
}

/// Écran gardé allumé (lecture en cours) ou rendu à la mise en veille d'Android.
pub fn keep(on: bool) {
    unsafe {
        let e = env();
        let a = [jvalue { i: on as i32 }];
        ((**e).CallStaticVoidMethodA.unwrap())(e, CLS.load(Relaxed), mid(20), a.as_ptr());
        exc(e);
    }
}

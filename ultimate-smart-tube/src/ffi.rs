#![allow(non_snake_case, dead_code)]
use core::ffi::{c_char, c_int, c_long, c_void};

pub enum AMediaCodec {}
pub enum AMediaFormat {}
pub enum ANativeWindow {}
pub enum AAudioStream {}
pub enum AImageReader {}
pub enum AAudioStreamBuilder {}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct BufInfo {
    pub offset: i32,
    pub size: i32,
    pub pts: i64,
    pub flags: u32,
}

/// Fonctions apparues avec Android 9 (API 28) : cherchées une fois à l'exécution. Android 9 et plus : les mêmes
/// fonctions qu'un lien direct (un appel indirect de plus, une fois par décodeur / flux audio). Android 8 :
/// absentes, l'appel est sauté (nom du décodeur pas journalisé ; usage et type du son par défaut : média). Un lien
/// direct empêcherait la bibliothèque de se charger sur Android 8.
pub struct Api28 {
    pub codec_get_name: Option<unsafe extern "C" fn(*mut AMediaCodec, *mut *mut c_char) -> c_int>,
    pub codec_release_name: Option<unsafe extern "C" fn(*mut AMediaCodec, *mut c_char)>,
    pub audio_set_usage: Option<unsafe extern "C" fn(*mut AAudioStreamBuilder, c_int)>,
    pub audio_set_content_type: Option<unsafe extern "C" fn(*mut AAudioStreamBuilder, c_int)>,
}

pub fn api28() -> &'static Api28 {
    static A: std::sync::OnceLock<Api28> = std::sync::OnceLock::new();
    A.get_or_init(|| unsafe {
        let sym = |lib: &core::ffi::CStr, name: &core::ffi::CStr| -> *mut c_void {
            let h = libc::dlopen(lib.as_ptr(), libc::RTLD_NOW);
            if h.is_null() { core::ptr::null_mut() } else { libc::dlsym(h, name.as_ptr()) }
        };
        let (m, a) = (c"libmediandk.so", c"libaaudio.so");
        let gn = sym(m, c"AMediaCodec_getName");
        let rn = sym(m, c"AMediaCodec_releaseName");
        let su = sym(a, c"AAudioStreamBuilder_setUsage");
        let sc = sym(a, c"AAudioStreamBuilder_setContentType");
        Api28 {
            codec_get_name: (!gn.is_null()).then(|| core::mem::transmute(gn)),
            codec_release_name: (!rn.is_null()).then(|| core::mem::transmute(rn)),
            audio_set_usage: (!su.is_null()).then(|| core::mem::transmute(su)),
            audio_set_content_type: (!sc.is_null()).then(|| core::mem::transmute(sc)),
        }
    })
}

#[link(name = "mediandk")]
unsafe extern "C" {
    pub fn AMediaCodec_createDecoderByType(mime: *const c_char) -> *mut AMediaCodec;
    pub fn AMediaCodec_configure(c: *mut AMediaCodec, f: *const AMediaFormat, w: *mut ANativeWindow, crypto: *mut c_void, flags: u32) -> c_int;
    pub fn AMediaCodec_start(c: *mut AMediaCodec) -> c_int;
    pub fn AMediaCodec_stop(c: *mut AMediaCodec) -> c_int;
    pub fn AMediaCodec_flush(c: *mut AMediaCodec) -> c_int;
    pub fn AMediaCodec_delete(c: *mut AMediaCodec) -> c_int;
    pub fn AMediaCodec_dequeueInputBuffer(c: *mut AMediaCodec, timeout_us: i64) -> isize;
    pub fn AMediaCodec_getInputBuffer(c: *mut AMediaCodec, i: usize, sz: *mut usize) -> *mut u8;
    pub fn AMediaCodec_queueInputBuffer(c: *mut AMediaCodec, i: usize, off: c_long, sz: usize, t: u64, flags: u32) -> c_int;
    pub fn AMediaCodec_dequeueOutputBuffer(c: *mut AMediaCodec, info: *mut BufInfo, timeout_us: i64) -> isize;
    pub fn AMediaCodec_getOutputBuffer(c: *mut AMediaCodec, i: usize, sz: *mut usize) -> *mut u8;
    pub fn AMediaCodec_getOutputFormat(c: *mut AMediaCodec) -> *mut AMediaFormat;
    pub fn AMediaCodec_releaseOutputBuffer(c: *mut AMediaCodec, i: usize, render: bool) -> c_int;
    pub fn AMediaCodec_releaseOutputBufferAtTime(c: *mut AMediaCodec, i: usize, ns: i64) -> c_int;
    pub fn AMediaCodec_setOutputSurface(c: *mut AMediaCodec, w: *mut ANativeWindow) -> c_int;
    pub fn AImageReader_newWithUsage(w: i32, h: i32, fmt: i32, usage: u64, max: i32, r: *mut *mut AImageReader) -> c_int;
    pub fn AImageReader_delete(r: *mut AImageReader);
    pub fn AImageReader_getWindow(r: *mut AImageReader, w: *mut *mut ANativeWindow) -> c_int;
    pub fn AMediaFormat_new() -> *mut AMediaFormat;
    pub fn AMediaFormat_delete(f: *mut AMediaFormat) -> c_int;
    pub fn AMediaFormat_toString(f: *mut AMediaFormat) -> *const c_char;
    pub fn AMediaFormat_setString(f: *mut AMediaFormat, k: *const c_char, v: *const c_char);
    pub fn AMediaFormat_setInt32(f: *mut AMediaFormat, k: *const c_char, v: i32);
    pub fn AMediaFormat_setInt64(f: *mut AMediaFormat, k: *const c_char, v: i64);
    pub fn AMediaFormat_setBuffer(f: *mut AMediaFormat, k: *const c_char, d: *const c_void, n: usize);
}

#[link(name = "android")]
unsafe extern "C" {
    pub fn ANativeWindow_fromSurface(env: *mut c_void, s: *mut c_void) -> *mut ANativeWindow;
    pub fn ANativeWindow_acquire(w: *mut ANativeWindow);
    pub fn ANativeWindow_release(w: *mut ANativeWindow);
}

#[link(name = "aaudio")]
unsafe extern "C" {
    pub fn AAudio_createStreamBuilder(b: *mut *mut AAudioStreamBuilder) -> c_int;
    pub fn AAudioStreamBuilder_setFormat(b: *mut AAudioStreamBuilder, f: c_int);
    pub fn AAudioStreamBuilder_setChannelCount(b: *mut AAudioStreamBuilder, n: c_int);
    pub fn AAudioStreamBuilder_setSampleRate(b: *mut AAudioStreamBuilder, r: c_int);
    pub fn AAudioStreamBuilder_setPerformanceMode(b: *mut AAudioStreamBuilder, m: c_int);
    pub fn AAudioStreamBuilder_openStream(b: *mut AAudioStreamBuilder, s: *mut *mut AAudioStream) -> c_int;
    pub fn AAudioStreamBuilder_delete(b: *mut AAudioStreamBuilder) -> c_int;
    pub fn AAudioStream_requestStart(s: *mut AAudioStream) -> c_int;
    pub fn AAudioStream_requestPause(s: *mut AAudioStream) -> c_int;
    pub fn AAudioStream_requestFlush(s: *mut AAudioStream) -> c_int;
    pub fn AAudioStream_waitForStateChange(s: *mut AAudioStream, input: c_int, next: *mut c_int, timeout_ns: i64) -> c_int;
    pub fn AAudioStream_getFramesRead(s: *mut AAudioStream) -> i64;
    pub fn AAudioStream_getFramesWritten(s: *mut AAudioStream) -> i64;
    pub fn AAudioStream_requestStop(s: *mut AAudioStream) -> c_int;
    pub fn AAudioStream_close(s: *mut AAudioStream) -> c_int;
    pub fn AAudioStream_write(s: *mut AAudioStream, d: *const c_void, frames: i32, timeout_ns: i64) -> i32;
    pub fn AAudioStream_getTimestamp(s: *mut AAudioStream, clk: c_int, pos: *mut i64, ns: *mut i64) -> c_int;
    pub fn AAudioStream_getXRunCount(s: *mut AAudioStream) -> i32;
    pub fn AAudioStream_getBufferCapacityInFrames(s: *mut AAudioStream) -> i32;
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(p: c_int, tag: *const c_char, msg: *const c_char) -> c_int;
}

pub fn log(s: &str) {
    let c = std::ffi::CString::new(s).unwrap_or_default();
    unsafe { __android_log_write(4, c"ut".as_ptr(), c.as_ptr()) };
    disk_log(s);
}

/// Journal gardé sur disque (survit à un redémarrage forcé de la TV, qui efface logcat) :
/// /sdcard/Android/data/fr.nzosifou.ultimatesmarttube/files/ut.log (puis ut.1.log), lisible par adb.
/// Lignes mises en mémoire, écrites et synchronisées toutes les 2 s par un fil à part (rien de lent pour l'appelant),
/// avec un relevé de santé toutes les 30 s (mémoire libre de la TV, swap, mémoire de l'appli, charge).
const LOG_DIR: &str = "/sdcard/Android/data/fr.nzosifou.ultimatesmarttube/files";
static PENDING: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());

fn disk_log(s: &str) {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        let _ = std::thread::Builder::new().name("journal".into()).spawn(flusher);
    });
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // heure de Paris approximative (UTC+1) : les TV et le serveur sont lus à la main, pas de fuseau à gérer ici
    let (secs, ms) = (t.as_secs() + 3600, t.subsec_millis());
    let mut g = PENDING.lock().unwrap();
    if g.len() < 4 << 20 {
        use std::io::Write;
        let _ = writeln!(g, "{:02}:{:02}:{:02}.{ms:03} {s}", secs / 3600 % 24, secs / 60 % 60, secs % 60);
    }
}

fn health() -> String {
    let rd = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let mi = rd("/proc/meminfo");
    let kb = |k: &str| mi.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) >> 10;
    let rss = rd("/proc/self/statm").split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 4 >> 10;
    // threads de l'appli (une fuite de fils se verrait ici) ; /proc/loadavg est fermé aux applis sur cette TV
    let thr = rd("/proc/self/status").lines().find(|l| l.starts_with("Threads:")).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("?").to_owned();
    format!("santé : TV libre {} Mo, swap libre {}/{} Mo, appli {rss} Mo, {thr} fils", kb("MemAvailable:"), kb("SwapFree:"), kb("SwapTotal:"))
}

fn flusher() {
    use std::io::Write;
    let path = format!("{LOG_DIR}/ut.log");
    let mut n = 0u32;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if n % 15 == 0 {
            log(&health());
        }
        n += 1;
        let buf = std::mem::take(&mut *PENDING.lock().unwrap());
        if buf.is_empty() {
            continue;
        }
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 3 << 20) {
            let _ = std::fs::rename(&path, format!("{LOG_DIR}/ut.1.log"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(&buf);
            let _ = f.sync_data();
        }
    }
}

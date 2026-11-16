#[macro_export]
macro_rules! l { ($($t:tt)*) => { $crate::ffi::log(&format!($($t)*)) } }

mod buf;
mod ffi;
mod jv;
mod mp4;
mod net;
mod play;
mod webm;

use jni_sys::{JNIEnv, jboolean, jclass, jobject, jstring};
use std::ffi::CStr;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::thread::JoinHandle;

pub static STOP: AtomicBool = AtomicBool::new(false);
static T0: AtomicI64 = AtomicI64::new(0);
static TH: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

#[inline]
pub fn now_ns() -> i64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as i64 * 1_000_000_000 + t.tv_nsec as i64
}
pub fn ms() -> i64 {
    (now_ns() - T0.load(Relaxed)) / 1_000_000
}

unsafe fn jstr(env: *mut JNIEnv, s: jstring) -> Option<String> {
    unsafe {
        if s.is_null() {
            return None;
        }
        let p = ((**env).GetStringUTFChars.unwrap())(env, s, null_mut());
        let r = CStr::from_ptr(p).to_string_lossy().into_owned();
        ((**env).ReleaseStringUTFChars.unwrap())(env, s, p);
        if r.is_empty() { None } else { Some(r) }
    }
}

fn stop() {
    STOP.store(true, Relaxed);
    for h in TH.lock().unwrap().drain(..) {
        let _ = h.join();
    }
}

/// u.t.A.s(Surface, String urlVideo, String urlAudio)
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_u_t_A_s(env: *mut JNIEnv, c: jclass, surf: jobject, v: jstring, a: jstring, tun: jboolean) {
    T0.store(now_ns(), Relaxed);
    unsafe { jv::init(env, c) };
    stop();
    STOP.store(false, Relaxed);
    let (v, a) = unsafe { (jstr(env, v), jstr(env, a)) };
    let Some(v) = v else {
        l!("pas d'URL vidéo");
        return;
    };
    let win = unsafe { ffi::ANativeWindow_fromSurface(env as _, surf as _) } as usize;
    l!("démarrage, surface {:#x}, tunneled demandé {}", win, tun != 0);
    *TH.lock().unwrap() = play::start(win, v, a, tun != 0);
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_u_t_A_x(_env: *mut JNIEnv, _c: jclass) {
    stop();
    l!("arrêt");
}

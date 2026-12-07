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

#[link(name = "mediandk")]
unsafe extern "C" {
    pub fn AMediaCodec_createDecoderByType(mime: *const c_char) -> *mut AMediaCodec;
    pub fn AMediaCodec_getName(c: *mut AMediaCodec, out: *mut *mut c_char) -> c_int;
    pub fn AMediaCodec_releaseName(c: *mut AMediaCodec, n: *mut c_char);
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
    pub fn AAudioStreamBuilder_setUsage(b: *mut AAudioStreamBuilder, u: c_int);
    pub fn AAudioStreamBuilder_setContentType(b: *mut AAudioStreamBuilder, t: c_int);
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
}

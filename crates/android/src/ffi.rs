//! Kullanılan NDK ve EGL işlevleri.
#![allow(non_camel_case_types, non_snake_case)]
use std::ffi::{c_char, c_int, c_void, CString};

pub type P = *mut c_void;

#[repr(C)]
pub struct Callbacks {
    pub onStart: Option<unsafe extern "C" fn(*mut Activity)>,
    pub onResume: Option<unsafe extern "C" fn(*mut Activity)>,
    pub onSaveInstanceState: Option<unsafe extern "C" fn(*mut Activity, *mut usize) -> P>,
    pub onPause: Option<unsafe extern "C" fn(*mut Activity)>,
    pub onStop: Option<unsafe extern "C" fn(*mut Activity)>,
    pub onDestroy: Option<unsafe extern "C" fn(*mut Activity)>,
    pub onWindowFocusChanged: Option<unsafe extern "C" fn(*mut Activity, c_int)>,
    pub onNativeWindowCreated: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onNativeWindowResized: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onNativeWindowRedrawNeeded: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onNativeWindowDestroyed: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onInputQueueCreated: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onInputQueueDestroyed: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onContentRectChanged: Option<unsafe extern "C" fn(*mut Activity, P)>,
    pub onConfigurationChanged: Option<unsafe extern "C" fn(*mut Activity)>,
    pub onLowMemory: Option<unsafe extern "C" fn(*mut Activity)>,
}

#[repr(C)]
pub struct Activity {
    pub callbacks: *mut Callbacks,
    pub vm: *mut jni_sys::JavaVM,
    pub env: *mut jni_sys::JNIEnv,
    pub clazz: jni_sys::jobject,
    pub internalDataPath: *const c_char,
    pub externalDataPath: *const c_char,
    pub sdkVersion: i32,
    pub instance: P,
    pub assetManager: P,
    pub obbPath: *const c_char,
}

#[repr(C)]
#[derive(Default)]
pub struct BitmapInfo {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: i32,
    pub flags: u32,
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}
#[link(name = "jnigraphics")]
extern "C" {
    pub fn AndroidBitmap_getInfo(env: *mut jni_sys::JNIEnv, b: jni_sys::jobject, i: *mut BitmapInfo) -> c_int;
    pub fn AndroidBitmap_lockPixels(env: *mut jni_sys::JNIEnv, b: jni_sys::jobject, p: *mut P) -> c_int;
    pub fn AndroidBitmap_unlockPixels(env: *mut jni_sys::JNIEnv, b: jni_sys::jobject) -> c_int;
}
#[link(name = "android")]
extern "C" {
    pub fn ANativeActivity_setWindowFormat(a: *mut Activity, format: i32);
    pub fn ALooper_forThread() -> P;
    pub fn ALooper_acquire(l: P);
    pub fn ALooper_addFd(
        l: P, fd: c_int, ident: c_int, events: c_int, cb: Option<unsafe extern "C" fn(c_int, c_int, P) -> c_int>, data: P,
    ) -> c_int;
    pub fn AInputQueue_attachLooper(
        q: P, l: P, ident: c_int, cb: Option<unsafe extern "C" fn(c_int, c_int, P) -> c_int>, data: P,
    );
    pub fn AInputQueue_detachLooper(q: P);
    pub fn AInputQueue_getEvent(q: P, e: *mut P) -> i32;
    pub fn AInputQueue_preDispatchEvent(q: P, e: P) -> i32;
    pub fn AInputQueue_finishEvent(q: P, e: P, handled: c_int);
    pub fn AInputEvent_getType(e: P) -> i32;
    pub fn AKeyEvent_getAction(e: P) -> i32;
    pub fn AKeyEvent_getFlags(e: P) -> i32;
    pub fn AKeyEvent_getKeyCode(e: P) -> i32;
    pub fn AMotionEvent_getAction(e: P) -> i32;
    pub fn AMotionEvent_getEventTime(e: P) -> i64;
    pub fn AMotionEvent_getPointerCount(e: P) -> usize;
    pub fn AMotionEvent_getPointerId(e: P, i: usize) -> i32;
    pub fn AMotionEvent_getX(e: P, i: usize) -> f32;
    pub fn AMotionEvent_getY(e: P, i: usize) -> f32;
    pub fn ANativeWindow_acquire(w: P);
    pub fn ANativeWindow_release(w: P);
    pub fn ANativeWindow_setBuffersGeometry(w: P, width: i32, height: i32, format: i32) -> i32;
    pub fn AConfiguration_new() -> P;
    pub fn AConfiguration_delete(c: P);
    pub fn AConfiguration_fromAssetManager(c: P, am: P);
    pub fn AConfiguration_getDensity(c: P) -> i32;
}
#[link(name = "EGL")]
extern "C" {
    pub fn eglGetDisplay(d: P) -> P;
    pub fn eglInitialize(d: P, major: *mut i32, minor: *mut i32) -> u32;
    pub fn eglChooseConfig(d: P, attr: *const i32, out: *mut P, n: i32, got: *mut i32) -> u32;
    pub fn eglGetConfigAttrib(d: P, c: P, attr: i32, v: *mut i32) -> u32;
    pub fn eglCreateContext(d: P, c: P, share: P, attr: *const i32) -> P;
    pub fn eglCreateWindowSurface(d: P, c: P, w: P, attr: *const i32) -> P;
    pub fn eglCreatePbufferSurface(d: P, c: P, attr: *const i32) -> P;
    pub fn eglDestroySurface(d: P, s: P) -> u32;
    pub fn eglMakeCurrent(d: P, draw: P, read: P, c: P) -> u32;
    pub fn eglQuerySurface(d: P, s: P, attr: i32, v: *mut i32) -> u32;
    pub fn eglSwapBuffers(d: P, s: P) -> u32;
    pub fn eglGetProcAddress(n: *const c_char) -> P;
    pub fn eglGetError() -> i32;
}

pub fn log(s: &str) {
    if let Ok(c) = CString::new(s.replace('\0', " ")) {
        unsafe { __android_log_write(4, c"WinKaroid".as_ptr(), c.as_ptr()) };
    }
}

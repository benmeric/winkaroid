//! WinKaroid'in Android katmanı. Etkinlik, dokunma, çizim ve sistem servisleri Rust'tan sürülür;
//! Java tarafında yalnızca Android'in zorunlu kıldığı, gövdesi boş sınıflar vardır (bkz. `pack`).
#![cfg(target_os = "android")]
#![allow(clippy::missing_safety_doc)]

mod activity;
mod alarm;
mod ffi;
mod guard;
mod host;
mod jni;
mod media;
mod over;
mod perm;
mod radio;
mod render;
mod store;
mod sys;
mod web;

macro_rules! log {
    ($($a:tt)*) => { $crate::ffi::log(&format!($($a)*)) };
}
pub(crate) use log;

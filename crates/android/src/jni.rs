//! İnce JNI sarmalayıcısı. Her çağrı Java istisnasını temizler ve `None` döndürür;
//! bir servis çalışmazsa launcher çökmez, yalnızca o özellik boş kalır.
use crate::log;
use jni_sys::*;
use std::ffi::CString;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};

pub type Obj = jobject;

static VM: AtomicPtr<JavaVM> = AtomicPtr::new(null_mut());

pub fn set_vm(vm: *mut JavaVM) {
    VM.store(vm, Ordering::SeqCst);
}

thread_local! {
    /// Bu iş parçacığındaki son Java istisnası
    static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}
/// Son istisnanın metnini alır ve siler.
pub fn last_error() -> String {
    LAST.with(|l| l.take())
}

#[derive(Clone, Copy)]
pub struct Env(pub *mut JNIEnv);

macro_rules! raw {
    ($e:expr, $f:ident $(, $a:expr)*) => { ((**$e.0).$f.unwrap())($e.0 $(, $a)*) };
}

pub fn i(v: i32) -> jvalue {
    jvalue { i: v }
}
pub fn j(v: i64) -> jvalue {
    jvalue { j: v }
}
pub fn l(v: Obj) -> jvalue {
    jvalue { l: v }
}

pub fn f(v: f32) -> jvalue {
    jvalue { f: v }
}
pub fn d(v: f64) -> jvalue {
    jvalue { d: v }
}
pub fn z(v: bool) -> jvalue {
    jvalue { z: v as u8 }
}

/// Biten iş parçacığı Android'den ayrılmalıdır, yoksa sistem uygulamayı kapatır.
pub fn detach() {
    let vm = VM.load(Ordering::SeqCst);
    if !vm.is_null() {
        unsafe { ((**vm).DetachCurrentThread.unwrap())(vm) };
    }
}
/// Bu iş parçacığını JVM'e bağlar (iş parçacıkları süreç boyunca yaşar).
pub fn attach() -> Option<Env> {
    let vm = VM.load(Ordering::SeqCst);
    if vm.is_null() {
        return None;
    }
    let mut env = null_mut();
    let r = unsafe { ((**vm).AttachCurrentThreadAsDaemon.unwrap())(vm, &mut env, null_mut()) };
    (r == JNI_OK).then_some(Env(env as *mut JNIEnv))
}

impl Env {
    fn failed(&self, what: &str) -> bool {
        unsafe {
            if raw!(self, ExceptionCheck) == 0 {
                return false;
            }
            let ex = raw!(self, ExceptionOccurred);
            raw!(self, ExceptionClear);
            // Hata metnini alırken de istisna oluşabilir; ikinci kez denenmez.
            let mut msg = String::new();
            let c = raw!(self, FindClass, c"java/lang/Object".as_ptr());
            if !c.is_null() && !ex.is_null() {
                let m = raw!(self, GetMethodID, c, c"toString".as_ptr(), c"()Ljava/lang/String;".as_ptr());
                if !m.is_null() {
                    let s = raw!(self, CallObjectMethodA, ex, m, [].as_ptr());
                    if raw!(self, ExceptionCheck) == 0 {
                        msg = self.string(s).unwrap_or_default();
                    }
                }
            }
            raw!(self, ExceptionClear);
            log!("JNI {what}: {msg}");
            LAST.with(|l| l.replace(msg));
            true
        }
    }

    pub fn class(&self, name: &str) -> Option<jclass> {
        let n = CString::new(name).ok()?;
        let c = unsafe { raw!(self, FindClass, n.as_ptr()) };
        (!self.failed(name) && !c.is_null()).then_some(c)
    }

    /// Yerel başvuruları kapsam sonunda bırakır; döngülerde şarttır.
    pub fn scope<T>(&self, f: impl FnOnce() -> T) -> T {
        unsafe {
            let ok = raw!(self, PushLocalFrame, 48) == 0;
            let r = f();
            if ok {
                raw!(self, PopLocalFrame, null_mut());
            }
            r
        }
    }

    pub fn call(&self, class: &str, obj: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<jvalue> {
        if obj.is_null() {
            return None;
        }
        let c = self.class(class)?;
        let (n, s) = (CString::new(name).ok()?, CString::new(sig).ok()?);
        unsafe {
            let m = raw!(self, GetMethodID, c, n.as_ptr(), s.as_ptr());
            if self.failed(name) || m.is_null() {
                return None;
            }
            let a = args.as_ptr();
            let r = match sig.as_bytes()[sig.find(')')? + 1] {
                b'V' => {
                    raw!(self, CallVoidMethodA, obj, m, a);
                    i(0)
                }
                b'Z' => jvalue { z: raw!(self, CallBooleanMethodA, obj, m, a) },
                b'I' => i(raw!(self, CallIntMethodA, obj, m, a)),
                b'J' => j(raw!(self, CallLongMethodA, obj, m, a)),
                b'D' => jvalue { d: raw!(self, CallDoubleMethodA, obj, m, a) },
                b'L' | b'[' => l(raw!(self, CallObjectMethodA, obj, m, a)),
                _ => return None,
            };
            (!self.failed(name)).then_some(r)
        }
    }

    pub fn call_static(&self, class: &str, name: &str, sig: &str, args: &[jvalue]) -> Option<Obj> {
        let c = self.class(class)?;
        let (n, s) = (CString::new(name).ok()?, CString::new(sig).ok()?);
        unsafe {
            let m = raw!(self, GetStaticMethodID, c, n.as_ptr(), s.as_ptr());
            if self.failed(name) || m.is_null() {
                return None;
            }
            let r = raw!(self, CallStaticObjectMethodA, c, m, args.as_ptr());
            (!self.failed(name) && !r.is_null()).then_some(r)
        }
    }

    pub fn static_bool(&self, class: &str, name: &str, sig: &str, args: &[jvalue]) -> bool {
        let (Some(c), Ok(n), Ok(s)) = (self.class(class), CString::new(name), CString::new(sig)) else { return false };
        unsafe {
            let m = raw!(self, GetStaticMethodID, c, n.as_ptr(), s.as_ptr());
            if self.failed(name) || m.is_null() {
                return false;
            }
            let r = raw!(self, CallStaticBooleanMethodA, c, m, args.as_ptr());
            !self.failed(name) && r != 0
        }
    }
    /// int döndüren durağan yöntem
    pub fn static_num(&self, class: &str, name: &str, sig: &str, args: &[jvalue]) -> Option<i32> {
        let (c, n, s) = (self.class(class)?, CString::new(name).ok()?, CString::new(sig).ok()?);
        unsafe {
            let m = raw!(self, GetStaticMethodID, c, n.as_ptr(), s.as_ptr());
            if self.failed(name) || m.is_null() {
                return None;
            }
            let r = raw!(self, CallStaticIntMethodA, c, m, args.as_ptr());
            (!self.failed(name)).then_some(r)
        }
    }
    pub fn static_int(&self, class: &str, name: &str) -> Option<i32> {
        let c = self.class(class)?;
        let n = CString::new(name).ok()?;
        unsafe {
            let f = raw!(self, GetStaticFieldID, c, n.as_ptr(), c"I".as_ptr());
            if self.failed(name) || f.is_null() {
                return None;
            }
            Some(raw!(self, GetStaticIntField, c, f))
        }
    }

    pub fn new(&self, class: &str, sig: &str, args: &[jvalue]) -> Option<Obj> {
        let c = self.class(class)?;
        let s = CString::new(sig).ok()?;
        unsafe {
            let m = raw!(self, GetMethodID, c, c"<init>".as_ptr(), s.as_ptr());
            if self.failed(class) || m.is_null() {
                return None;
            }
            let r = raw!(self, NewObjectA, c, m, args.as_ptr());
            (!self.failed(class) && !r.is_null()).then_some(r)
        }
    }

    /// WinKaroid'in kendi Java sınıfından nesne. Ana döngüden çağrılınca `FindClass` yalnız sistem
    /// sınıflarını gördüğünden sınıf, bağlamın kendi yükleyicisinden alınır.
    pub fn own(&self, ctx: Obj, class: &str, sig: &str, args: &[jvalue]) -> Option<Obj> {
        let cl = self.obj("android/content/Context", ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?;
        let c = self.obj("java/lang/ClassLoader", cl, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[l(self.str(class))])?;
        let s = CString::new(sig).ok()?;
        unsafe {
            let m = raw!(self, GetMethodID, c, c"<init>".as_ptr(), s.as_ptr());
            if self.failed(class) || m.is_null() {
                return None;
            }
            let r = raw!(self, NewObjectA, c, m, args.as_ptr());
            (!self.failed(class) && !r.is_null()).then_some(r)
        }
    }
    /// Üst sınıfın boolean döndüren yöntemi (`super.ad(...)`)
    pub fn above(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> bool {
        let (Some(c), Ok(n), Ok(s)) = (self.class(class), CString::new(name), CString::new(sig)) else { return false };
        unsafe {
            let m = raw!(self, GetMethodID, c, n.as_ptr(), s.as_ptr());
            if self.failed(name) || m.is_null() {
                return false;
            }
            let r = raw!(self, CallNonvirtualBooleanMethodA, o, c, m, args.as_ptr());
            !self.failed(name) && r != 0
        }
    }
    /// Görünümün ekrandaki sol üst köşesi
    pub fn on_screen(&self, v: Obj) -> Option<[i32; 2]> {
        unsafe {
            let a = raw!(self, NewIntArray, 2);
            if self.failed("NewIntArray") || a.is_null() {
                return None;
            }
            self.call("android/view/View", v, "getLocationOnScreen", "([I)V", &[l(a)])?;
            let mut r = [0; 2];
            raw!(self, GetIntArrayRegion, a, 0, 2, r.as_mut_ptr());
            (!self.failed("GetIntArrayRegion")).then_some(r)
        }
    }

    pub fn obj(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<Obj> {
        let r = unsafe { self.call(class, o, name, sig, args)?.l };
        (!r.is_null()).then_some(r)
    }
    pub fn int(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<i32> {
        self.call(class, o, name, sig, args).map(|v| unsafe { v.i })
    }
    pub fn long(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<i64> {
        self.call(class, o, name, sig, args).map(|v| unsafe { v.j })
    }
    pub fn bool(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> bool {
        self.call(class, o, name, sig, args).is_some_and(|v| unsafe { v.z != 0 })
    }
    pub fn double(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<f64> {
        self.call(class, o, name, sig, args).map(|v| unsafe { v.d })
    }
    pub fn float(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<f32> {
        self.call(class, o, name, sig, args).map(|v| unsafe { v.f })
    }
    /// CharSequence ya da String döndüren yöntemler için.
    pub fn text(&self, class: &str, o: Obj, name: &str, sig: &str, args: &[jvalue]) -> Option<String> {
        let r = self.obj(class, o, name, sig, args)?;
        self.string(self.obj("java/lang/Object", r, "toString", "()Ljava/lang/String;", &[])?)
    }

    pub fn field_int(&self, class: &str, o: Obj, name: &str) -> Option<i32> {
        let f = self.field(class, o, name, "I")?;
        Some(unsafe { raw!(self, GetIntField, o, f) })
    }
    pub fn field_obj(&self, class: &str, o: Obj, name: &str, sig: &str) -> Option<Obj> {
        let f = self.field(class, o, name, sig)?;
        let r = unsafe { raw!(self, GetObjectField, o, f) };
        (!r.is_null()).then_some(r)
    }
    pub fn set_int(&self, class: &str, o: Obj, name: &str, v: i32) {
        if let Some(f) = self.field(class, o, name, "I") {
            unsafe { raw!(self, SetIntField, o, f, v) }
        }
    }
    pub fn set_float(&self, class: &str, o: Obj, name: &str, v: f32) {
        if let Some(f) = self.field(class, o, name, "F") {
            unsafe { raw!(self, SetFloatField, o, f, v) }
        }
    }
    pub fn set_bool(&self, class: &str, o: Obj, name: &str, v: bool) {
        if let Some(f) = self.field(class, o, name, "Z") {
            unsafe { raw!(self, SetBooleanField, o, f, v as u8) }
        }
    }
    fn field(&self, class: &str, o: Obj, name: &str, sig: &str) -> Option<jfieldID> {
        if o.is_null() {
            return None;
        }
        let c = self.class(class)?;
        let (n, s) = (CString::new(name).ok()?, CString::new(sig).ok()?);
        let f = unsafe { raw!(self, GetFieldID, c, n.as_ptr(), s.as_ptr()) };
        (!self.failed(name) && !f.is_null()).then_some(f)
    }
    pub fn static_obj(&self, class: &str, name: &str, sig: &str) -> Option<Obj> {
        let c = self.class(class)?;
        let (n, s) = (CString::new(name).ok()?, CString::new(sig).ok()?);
        unsafe {
            let f = raw!(self, GetStaticFieldID, c, n.as_ptr(), s.as_ptr());
            if self.failed(name) || f.is_null() {
                return None;
            }
            let r = raw!(self, GetStaticObjectField, c, f);
            (!r.is_null()).then_some(r)
        }
    }

    pub fn is(&self, o: Obj, class: &str) -> bool {
        !o.is_null() && self.class(class).is_some_and(|c| unsafe { raw!(self, IsInstanceOf, o, c) != 0 })
    }

    pub fn str(&self, s: &str) -> Obj {
        let u: Vec<u16> = s.encode_utf16().collect();
        let r = unsafe { raw!(self, NewString, u.as_ptr(), u.len() as i32) };
        self.failed("NewString");
        r
    }
    pub fn string(&self, s: Obj) -> Option<String> {
        self.string_max(s, 4000)
    }
    pub fn string_max(&self, s: Obj, max: i32) -> Option<String> {
        if s.is_null() {
            return None;
        }
        unsafe {
            let n = raw!(self, GetStringLength, s);
            let n = n.clamp(0, max);
            let mut b = vec![0u16; n as usize];
            raw!(self, GetStringRegion, s, 0, n, b.as_mut_ptr());
            (!self.failed("GetStringRegion")).then(|| String::from_utf16_lossy(&b))
        }
    }

    pub fn bytes(&self, v: &[u8]) -> Option<Obj> {
        unsafe {
            let a = raw!(self, NewByteArray, v.len() as i32);
            if self.failed("NewByteArray") || a.is_null() {
                return None;
            }
            raw!(self, SetByteArrayRegion, a, 0, v.len() as i32, v.as_ptr() as *const i8);
            (!self.failed("SetByteArrayRegion")).then_some(a)
        }
    }
    /// Dizinin ilk `n` baytını `out` sonuna ekler.
    pub fn read_bytes(&self, a: Obj, n: usize, out: &mut Vec<u8>) {
        let at = out.len();
        out.resize(at + n, 0);
        unsafe { raw!(self, GetByteArrayRegion, a, 0, n as i32, out[at..].as_mut_ptr() as *mut i8) }
        self.failed("GetByteArrayRegion");
    }
    pub fn strings(&self, v: &[&str]) -> Option<Obj> {
        let c = self.class("java/lang/String")?;
        unsafe {
            let a = raw!(self, NewObjectArray, v.len() as i32, c, null_mut());
            if self.failed("NewObjectArray") || a.is_null() {
                return None;
            }
            for (k, s) in v.iter().enumerate() {
                raw!(self, SetObjectArrayElement, a, k as i32, self.str(s));
            }
            (!self.failed("SetObjectArrayElement")).then_some(a)
        }
    }
    pub fn array_len(&self, a: Obj) -> i32 {
        unsafe { raw!(self, GetArrayLength, a) }
    }
    pub fn array_get(&self, a: Obj, k: i32) -> Option<Obj> {
        let r = unsafe { raw!(self, GetObjectArrayElement, a, k) };
        (!self.failed("GetObjectArrayElement") && !r.is_null()).then_some(r)
    }

    pub fn same(&self, a: Obj, b: Obj) -> bool {
        unsafe { raw!(self, IsSameObject, a, b) != 0 }
    }
    pub fn local(&self, o: Obj) -> Obj {
        unsafe { raw!(self, NewLocalRef, o) }
    }
    pub fn global(&self, o: Obj) -> Obj {
        unsafe { raw!(self, NewGlobalRef, o) }
    }
    pub fn drop_global(&self, o: Obj) {
        if !o.is_null() {
            unsafe { raw!(self, DeleteGlobalRef, o) }
        }
    }
}

//! # NativeUI — passage à Java et Kotlin
//!
//! Une fonction JNI par fonction de l'interface C, écrite par
//! `tools/liaisons.py` : elle convertit les arguments et appelle `nativeui-ffi`,
//! dont les règles s'appliquent telles quelles (`docs/ffi/contrat.md`). Un échec
//! lève l'exception Java qui correspond.

#![warn(missing_docs)]
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

use std::ffi::{c_char, c_void, CStr, CString};

use jni::objects::{GlobalRef, JByteArray, JClass, JIntArray, JLongArray, JObject, JObjectArray, JValue};
use jni::sys::{jboolean, jdouble, jdoubleArray, jint, jintArray, jlong, jstring};
use jni::{JNIEnv, JavaVM};
use nativeui_c::{NuiColor, NuiEvent, NuiFileFilter, NuiRect, NuiStatus, NUI_OK};

// Toutes les fonctions ont la même forme, même celles qui n'en ont pas besoin.
#[allow(missing_docs, unused_unsafe, unused_variables, clippy::unnecessary_cast)]
mod generated;

/// Une exception Java attend, ou une fonction JNI a échoué.
type Res<T> = Result<T, jni::errors::Error>;

const THROWN: jni::errors::Error = jni::errors::Error::JavaException;

/// Rend la main à Java, avec une exception si `f` échoue.
fn guard<'l, T>(env: &mut JNIEnv<'l>, f: impl FnOnce(&mut JNIEnv<'l>) -> Res<T>) -> T
where
    T: Zero,
{
    f(env).unwrap_or_else(|e| {
        if !env.exception_check().unwrap_or(true) {
            let _ = env.throw_new("java/lang/IllegalStateException", format!("NativeUI, JNI : {e}"));
        }
        T::zero()
    })
}

/// Ce que reçoit Java, qui ne le lira pas, quand une exception part.
trait Zero {
    fn zero() -> Self;
}
macro_rules! zero {
    ($($t:ty => $v:expr),* $(,)?) => { $(impl Zero for $t { fn zero() -> Self { $v } })* };
}
zero!(() => (), jboolean => 0, jint => 0, jlong => 0, jdouble => 0.0, *mut jni::sys::_jobject => std::ptr::null_mut());

/// Lève l'exception de la dernière erreur, si `status` en est une.
fn status(env: &mut JNIEnv, class: &JClass, status: NuiStatus) -> Res<()> {
    if status == NUI_OK {
        return Ok(());
    }
    // SAFETY: le message appartient à la bibliothèque jusqu'au prochain appel de ce thread.
    let message = unsafe { CStr::from_ptr(nativeui_c::nui_last_error_message()) }.to_string_lossy().into_owned();
    let message = env.new_string(message)?;
    env.call_static_method(class, "fail", "(ILjava/lang/String;)V", &[JValue::Int(status), JValue::Object(&message)])?;
    Err(THROWN)
}

fn handle(env: &mut JNIEnv, class: &JClass, handle: usize) -> Res<jlong> {
    if handle == 0 {
        status(env, class, nativeui_c::nui_last_error())?;
    }
    Ok(handle as jlong)
}

/// Rend une chaîne reçue de la bibliothèque, puis la libère.
unsafe fn owned(env: &mut JNIEnv, class: &JClass, s: *mut c_char) -> Res<jstring> {
    handle(env, class, s as usize)?;
    // SAFETY: `s` vient d'une fonction qui rend une chaîne à libérer.
    unsafe {
        let r = borrowed(env, s);
        nativeui_c::nui_string_free(s);
        r
    }
}

unsafe fn borrowed(env: &mut JNIEnv, s: *const c_char) -> Res<jstring> {
    // SAFETY: une chaîne C de la bibliothèque, lisible jusqu'à la fin de l'appel.
    Ok(env.new_string(unsafe { CStr::from_ptr(s) }.to_string_lossy())?.into_raw())
}

/// UTF-8 écrit par Java, qui refuse déjà les caractères nuls.
fn to_text(env: &mut JNIEnv, s: &JByteArray) -> Res<Option<CString>> {
    if s.is_null() {
        return Ok(None);
    }
    CString::new(env.convert_byte_array(s)?).map(Some).map_err(|_| jni::errors::Error::NullPtr("texte avec un caractère nul"))
}

fn pointer(s: &Option<CString>) -> *const c_char {
    s.as_ref().map_or(std::ptr::null(), |s| s.as_ptr())
}

/// Tableau de textes, et les pointeurs qui les désignent.
struct Texts {
    pointers: Vec<*const c_char>,
    _texts: Vec<Option<CString>>,
}

impl Texts {
    fn pointer(&self) -> *const *const c_char {
        self.pointers.as_ptr()
    }
    fn len(&self) -> usize {
        self.pointers.len()
    }
}

fn to_texts(env: &mut JNIEnv, array: &JObjectArray) -> Res<Texts> {
    let mut texts = Vec::new();
    for i in 0..env.get_array_length(array)? {
        let s = env.get_object_array_element(array, i)?;
        let s = env.auto_local(JByteArray::from(s));
        texts.push(to_text(env, &s)?);
    }
    Ok(Texts { pointers: texts.iter().map(pointer).collect(), _texts: texts })
}

/// Nom et extensions, à tour de rôle.
struct Filters {
    filters: Vec<NuiFileFilter>,
    _texts: Texts,
}

impl Filters {
    fn pointer(&self) -> *const NuiFileFilter {
        self.filters.as_ptr()
    }
    fn len(&self) -> usize {
        self.filters.len()
    }
}

fn to_filters(env: &mut JNIEnv, array: &JObjectArray) -> Res<Filters> {
    let texts = to_texts(env, array)?;
    let filters = texts.pointers.chunks_exact(2).map(|p| NuiFileFilter { name: p[0], extensions: p[1] }).collect();
    Ok(Filters { filters, _texts: texts })
}

fn to_bytes(env: &mut JNIEnv, array: &JByteArray) -> Res<Vec<u8>> {
    env.convert_byte_array(array)
}

fn to_integers(env: &mut JNIEnv, array: &JIntArray) -> Res<Vec<jint>> {
    let mut r = vec![0; env.get_array_length(array)? as usize];
    env.get_int_array_region(array, 0, &mut r)?;
    Ok(r)
}

fn to_handles(env: &mut JNIEnv, array: &JLongArray) -> Res<Vec<usize>> {
    let mut r = vec![0; env.get_array_length(array)? as usize];
    env.get_long_array_region(array, 0, &mut r)?;
    Ok(r.into_iter().map(|h| h as usize).collect())
}

/// Rouge, vert, bleu, alpha dans les 32 bits bas ; négatif : aucune.
fn to_color(c: jlong) -> Option<NuiColor> {
    let [red, green, blue, alpha] = u32::try_from(c).ok()?.to_be_bytes();
    Some(NuiColor { red, green, blue, alpha })
}

fn ints(env: &mut JNIEnv, values: &[jint]) -> Res<jintArray> {
    let r = env.new_int_array(values.len() as i32)?;
    env.set_int_array_region(&r, 0, values)?;
    Ok(r.into_raw())
}

fn doubles(env: &mut JNIEnv, values: &[jdouble]) -> Res<jdoubleArray> {
    let r = env.new_double_array(values.len() as i32)?;
    env.set_double_array_region(&r, 0, values)?;
    Ok(r.into_raw())
}

// ── Android ─────────────────────────────────────────────────────────────

/// Appelée par `NativeUiActivity`, qui l'est à son tour : l'application s'écrit
/// dans `main()`, en Java ou en Kotlin.
#[cfg(any(target_os = "android", feature = "android-hote"))]
#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Native_start<'l>(mut env: JNIEnv<'l>, _class: JClass<'l>, host: JObject<'l>) {
    unsafe extern "C" fn main(data: *mut c_void) {
        // SAFETY: l'appel ci-dessous dure plus longtemps que celui-ci.
        let (vm, host) = unsafe { &*data.cast::<(JavaVM, GlobalRef)>() };
        // Une exception reste en attente : Java la lève au retour, avec sa pile.
        let _ = vm.get_env().and_then(|mut env| env.call_method(host, "main", "()V", &[]).map(|_| ()));
    }
    guard(&mut env, |env| {
        let mut data = (env.get_java_vm()?, env.new_global_ref(&host)?);
        // SAFETY: `env` et `host` sont ceux de cet appel ; `data` vit jusqu'à la fin.
        unsafe { nativeui_c::nui_android_start(env.get_raw().cast(), host.as_raw().cast(), Some(main), (&raw mut data).cast()) };
        Ok(())
    })
}

// ── Rappels ─────────────────────────────────────────────────────────────

struct Callback {
    vm: JavaVM,
    /// Un `ax.ibr.nativeui.Callback`, tenu jusqu'à `drop_data`.
    target: GlobalRef,
}

fn callback_data(env: &mut JNIEnv, callback: &JObject) -> Res<*mut c_void> {
    Ok(Box::into_raw(Box::new(Callback { vm: env.get_java_vm()?, target: env.new_global_ref(callback)? })).cast())
}

/// De n'importe quel thread : la référence globale se rend elle-même.
unsafe extern "C" fn drop_data(data: *mut c_void) {
    // SAFETY: `data` vient de `callback_data`, et la bibliothèque ne le rend qu'une fois.
    drop(unsafe { Box::from_raw(data.cast::<Callback>()) });
}

unsafe extern "C" fn run(event: *const NuiEvent, data: *mut c_void) {
    // SAFETY: les deux sont valables pendant le rappel. Celui-ci peut détruire ce qui le tient : on garde sa cible.
    let (event, vm, target) = unsafe {
        let c = &*data.cast::<Callback>();
        (&*event, JavaVM::from_raw(c.vm.get_java_vm_pointer()), c.target.clone())
    };
    let Ok(vm) = vm else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    // La boucle est un seul long appel natif : sans cadre, chaque événement y laisserait ses références.
    let r = env.with_local_frame(16, |env| {
        let text = if event.text.is_null() {
            JObject::null()
        } else {
            // SAFETY: les textes de l'événement vivent jusqu'à la fin du rappel.
            let text = unsafe { CStr::from_ptr(event.text) };
            env.new_string(text.to_string_lossy())?.into()
        };
        let paths = env.new_object_array(event.path_count as i32, "java/lang/String", JObject::null())?;
        for i in 0..event.path_count {
            // SAFETY: `paths` a `path_count` éléments.
            let path = env.new_string(unsafe { CStr::from_ptr(*event.paths.add(i)) }.to_string_lossy())?;
            let path = env.auto_local(path);
            env.set_object_array_element(&paths, i as i32, &path)?;
        }
        let date = if event.year == 0 { 0 } else { event.year * 10_000 + event.month * 100 + event.day };
        let arguments = [
            JValue::Object(&text),
            JValue::Long(event.index),
            JValue::Double(event.value),
            JValue::Bool(jboolean::from(event.checked != 0)),
            JValue::Int(event.width),
            JValue::Int(event.height),
            JValue::Int(date),
            JValue::Object(&paths),
            JValue::Double(event.x),
            JValue::Double(event.y),
            JValue::Int(event.button),
            JValue::Int(event.clicks),
        ];
        env.call_method(&target, "call", "(Ljava/lang/String;JDZIII[Ljava/lang/String;DDII)V", &arguments)?;
        Ok::<_, jni::errors::Error>(())
    });
    // `Callback.call` arrête les exceptions des programmes : il ne reste qu'un défaut.
    if r.is_err() && env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

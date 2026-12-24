//! Suite de conformité, lancée par `ConformiteTest.java`.

use std::sync::Mutex;

use nativeui_backend_android::jni::objects::{JClass, JObject};
use nativeui_backend_android::jni::sys::jstring;
use nativeui_backend_android::jni::JNIEnv;
use nativeui_backend_android::AndroidBackend;

/// Rapport en Markdown, précédé de « ÉCHEC » si un cas a échoué.
static REPORT: Mutex<Option<String>> = Mutex::new(None);

fn conformance() {
    let backend = match AndroidBackend::new() {
        Ok(b) => b,
        Err(e) => panic!("{e}"),
    };
    nativeui_conformance::start(backend, |report| {
        report.write_if_requested();
        let status = if report.failures().is_empty() { "" } else { "ÉCHEC\n" };
        *REPORT.lock().unwrap() = Some(format!("{status}{}", report.to_markdown()));
    });
}

#[no_mangle]
pub extern "system" fn Java_org_nativeui_Native_start<'a>(env: JNIEnv<'a>, _class: JClass<'a>, host: JObject<'a>) {
    nativeui_backend_android::start(env, host, conformance)
}

/// `null` tant que la suite n'est pas finie.
#[no_mangle]
pub extern "system" fn Java_org_nativeui_ConformiteTest_rapport<'a>(env: JNIEnv<'a>, _class: JClass<'a>) -> jstring {
    match REPORT.lock().unwrap().as_ref() {
        Some(r) => env.new_string(r).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

//! Pont JNI : une instance `org.nativeui.Host` par activité, des méthodes
//! natives enregistrées sur `org.nativeui.Native`.

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jbyteArray, jlong};
use jni::{JNIEnv, JavaVM, NativeMethod};
use serde_json::Value;

use crate::{protocol, AndroidBackend};

/// Accès à la bibliothèque Java, depuis le thread UI.
pub(crate) struct Bridge {
    pub vm: JavaVM,
    pub host: GlobalRef,
}

/// Une exception Java pendant une mutation est un bogue de NativeUI : la
/// décrire dans le journal et s'arrêter, comme Android le ferait.
fn check<T>(env: &mut JNIEnv, what: &str, r: jni::errors::Result<T>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            panic!("NativeUI (Android) : {what} : {e}")
        }
    }
}

impl Bridge {
    pub fn with<R>(
        &self,
        what: &str,
        f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>,
    ) -> R {
        // Le thread UI d'Android est toujours attaché à la JVM.
        let mut env = self
            .vm
            .get_env()
            .unwrap_or_else(|e| panic!("NativeUI (Android) : {what} hors du thread UI : {e}"));
        let mut out = None;
        // Les références locales (chaînes, tableaux) sont libérées tout de
        // suite : un seul rappel Java peut entraîner des milliers de mutations.
        let r = env.with_local_frame(8, |env| {
            out = Some(f(env, self.host.as_obj())?);
            Ok::<_, jni::errors::Error>(())
        });
        check(&mut env, what, r);
        out.expect("résultat posé par `f`")
    }

    /// `Host.apply` : faux si la propriété n'existe pas pour ce widget.
    pub fn apply(&self, m: &protocol::Encoded) -> bool {
        self.with("mutation", |env, host| {
            let json = env.new_string(&m.json)?;
            let blob = match &m.blob {
                Some(b) => JObject::from(env.byte_array_from_slice(b)?),
                None => JObject::null(),
            };
            env.call_method(
                host,
                "apply",
                "(Ljava/lang/String;[B)Z",
                &[JValue::Object(&json), JValue::Object(&blob)],
            )?
            .z()
        })
    }

    /// `Host.call` : services synchrones. La réponse est `[valeur]`, ou
    /// `{"error": "…"}` quand le système refuse.
    pub fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        let request = serde_json::json!([name, args]).to_string();
        let answer: String = self.with(name, |env, host| {
            let json = env.new_string(&request)?;
            let r = env
                .call_method(
                    host,
                    "call",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&json)],
                )?
                .l()?;
            let r = JString::from(r);
            let s = env.get_string(&r)?.into();
            Ok(s)
        });
        let mut v: Value = serde_json::from_str(&answer)
            .map_err(|e| format!("réponse illisible de {name} : {e}"))?;
        match v.get("error").and_then(Value::as_str) {
            Some(e) => Err(e.into()),
            None => Ok(v.get_mut(0).map(Value::take).unwrap_or(Value::Null)),
        }
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<AndroidBackend>>> = const { RefCell::new(None) };
}

pub(crate) fn current() -> Option<Rc<AndroidBackend>> {
    CURRENT.with(|c| c.borrow().clone())
}

/// Une panique ne doit pas traverser la JVM : elle devient une exception
/// Java, qui arrête l'application avec les deux piles dans le journal.
fn guard<R: Default>(env: &mut JNIEnv, f: impl FnOnce(&mut JNIEnv) -> R) -> R {
    match catch_unwind(AssertUnwindSafe(|| f(env))) {
        Ok(r) => r,
        Err(p) => {
            let msg = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
            let _ = env.throw_new(
                "java/lang/RuntimeException",
                msg.unwrap_or_else(|| "panique Rust".into()),
            );
            R::default()
        }
    }
}

fn string(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

extern "system" fn native_event(mut env: JNIEnv, _: JClass, json: JString) {
    guard(&mut env, |env| {
        let json = string(env, &json);
        let Some(b) = current() else { return };
        match protocol::decode_event(&json) {
            Some(e) => b.emit(e),
            None => eprintln!("NativeUI (Android) : événement inconnu, bibliothèque Java d'une autre version ? {json}"),
        }
    })
}

extern "system" fn native_timer(mut env: JNIEnv, _: JClass, token: jlong) -> jboolean {
    guard(&mut env, |_| {
        current().is_some_and(|b| b.fire_timer(token as u64))
    }) as jboolean
}

extern "system" fn native_drain(mut env: JNIEnv, _: JClass) {
    guard(&mut env, |_| {
        if let Some(b) = current() {
            b.drain()
        }
    })
}

extern "system" fn native_reply(mut env: JNIEnv, _: JClass, token: jlong, json: JString) {
    guard(&mut env, |env| {
        let json = string(env, &json);
        if let Some(b) = current() {
            b.reply(
                token as u64,
                serde_json::from_str(&json).unwrap_or(Value::Null),
            );
        }
    })
}

extern "system" fn native_stop(mut env: JNIEnv, _: JClass) {
    guard(&mut env, |_| {
        if let Some(b) = current() {
            b.emit(nativeui_platform::UiEvent::Lifecycle(
                nativeui_platform::LifecycleEvent::ApplicationClosing,
            ));
            b.stop();
        }
        CURRENT.with(|c| c.borrow_mut().take());
    })
}

extern "system" fn native_icon(mut env: JNIEnv, _: JClass, name: JString) -> jbyteArray {
    let bytes = guard(&mut env, |env| {
        let name = string(env, &name);
        protocol::icon_shape(&name)
    });
    match bytes.and_then(|b| env.byte_array_from_slice(&b).ok()) {
        Some(a) => JByteArray::into_raw(a),
        None => std::ptr::null_mut(),
    }
}

fn register(env: &mut JNIEnv) -> jni::errors::Result<()> {
    let m = |name: &str, sig: &str, f: *mut c_void| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr: f,
    };
    env.register_native_methods(
        "org/nativeui/Native",
        &[
            m(
                "event",
                "(Ljava/lang/String;)V",
                native_event as *mut c_void,
            ),
            m("timer", "(J)Z", native_timer as *mut c_void),
            m("drain", "()V", native_drain as *mut c_void),
            m(
                "reply",
                "(JLjava/lang/String;)V",
                native_reply as *mut c_void,
            ),
            m("stop", "()V", native_stop as *mut c_void),
            m("icon", "(Ljava/lang/String;)[B", native_icon as *mut c_void),
        ],
    )
}

/// Corps de `org.nativeui.Native.start`, écrit par
/// `nativeui_mobile::entry_point!`. Installe le backend de l'activité puis
/// appelle `app`, qui construit son interface et rend la main.
pub fn start(mut env: JNIEnv, host: JObject, app: fn()) {
    #[cfg(target_os = "android")]
    crate::logcat::redirect();
    guard(&mut env, |env| {
        let r = register(env).and_then(|()| {
            Ok(Bridge {
                vm: env.get_java_vm()?,
                host: env.new_global_ref(&host)?,
            })
        });
        let bridge = check(env, "démarrage", r);
        let backend = AndroidBackend::with_bridge(bridge);
        CURRENT.with(|c| *c.borrow_mut() = Some(backend));
        app();
    })
}

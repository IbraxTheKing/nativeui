//! Suite de conformité, lancée par `ConformiteTest.java`.

use std::sync::Mutex;

use nativeui_backend_android::jni::objects::{JClass, JObject};
use nativeui_backend_android::jni::sys::jstring;
use nativeui_backend_android::jni::JNIEnv;
use nativeui_backend_android::AndroidBackend;

/// Rapport en Markdown, précédé de « ÉCHEC » si un cas a échoué.
static REPORT: Mutex<Option<String>> = Mutex::new(None);

/// Événements de fichiers reçus par Rust, pour `FichiersTest`.
static DROPPED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Un `Canvas` (2) et une liste (3) dans une fenêtre (1), qui acceptent des
/// fichiers et en donnent un.
fn files() {
    use nativeui_platform::*;
    let backend = AndroidBackend::new().unwrap_or_else(|e| panic!("{e}"));
    backend.set_event_sink(std::rc::Rc::new(|e| match e {
        UiEvent::FilesDropped { id, row, paths } => {
            let read = paths.iter().map(|p| format!("{}={}", p.file_name().unwrap().to_string_lossy(), std::fs::read_to_string(p).unwrap()));
            DROPPED.lock().unwrap().push(format!("{} {row:?} {}", id.0, read.collect::<Vec<_>>().join(",")));
        }
        UiEvent::ContextMenuRequested { id, .. } => DROPPED.lock().unwrap().push(format!("menu {}", id.0)),
        _ => {}
    }));
    let (window, canvas, list) = (WidgetId(1), WidgetId(2), WidgetId(3));
    let set = |id, prop| backend.apply(Mutation::Set { id, prop });
    backend.apply(Mutation::Create { id: window, kind: WidgetKind::Window });
    backend.apply(Mutation::Create { id: WidgetId(4), kind: WidgetKind::Box(Orientation::Vertical) });
    backend.apply(Mutation::Insert { parent: window, child: WidgetId(4), index: 0 });
    for (i, (id, kind)) in [(canvas, WidgetKind::Canvas), (list, WidgetKind::ItemList)].into_iter().enumerate() {
        backend.apply(Mutation::Create { id, kind });
        set(id, Prop::MinSize { width: 200, height: 200 });
        set(id, Prop::AcceptDrops(true));
        backend.apply(Mutation::Insert { parent: WidgetId(4), child: id, index: i });
    }
    set(list, Prop::ListItems(["un", "deux"].map(|t| ListItem { title: t.into(), ..Default::default() }).to_vec()));
    let note = std::env::temp_dir().join("note à lire.txt");
    std::fs::write(&note, "bonjour").unwrap();
    set(canvas, Prop::DragFiles(vec![note]));
    backend.apply(Mutation::Present { window });
}

#[no_mangle]
pub extern "system" fn Java_ax_ibr_nativeui_FichiersTest_recus<'a>(env: JNIEnv<'a>, _class: JClass<'a>) -> jstring {
    env.new_string(std::mem::take(&mut *DROPPED.lock().unwrap()).join("\n")).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn conformance() {
    if std::env::var_os("NATIVEUI_ESSAI_FICHIERS").is_some() {
        return files();
    }
    let backend = match AndroidBackend::new() {
        Ok(b) => b,
        Err(e) => panic!("{e}"),
    };
    nativeui_conformance::start(backend, |report| {
        let status = if nativeui_conformance::conclude(&report) { "" } else { "ÉCHEC\n" };
        *REPORT.lock().unwrap() = Some(format!("{status}{}", report.to_markdown()));
    });
}

#[no_mangle]
pub extern "system" fn Java_ax_ibr_nativeui_Native_start<'a>(env: JNIEnv<'a>, _class: JClass<'a>, host: JObject<'a>) {
    nativeui_backend_android::start(env, host, conformance)
}

/// `null` tant que la suite n'est pas finie.
#[no_mangle]
pub extern "system" fn Java_ax_ibr_nativeui_ConformiteTest_rapport<'a>(env: JNIEnv<'a>, _class: JClass<'a>) -> jstring {
    match REPORT.lock().unwrap().as_ref() {
        Some(r) => env.new_string(r).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

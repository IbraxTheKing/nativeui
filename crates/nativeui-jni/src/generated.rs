// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
use super::*;

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_abiVersion<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jint {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(nativeui_c::nui_abi_version() as jint)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_version<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(borrowed(env, nativeui_c::nui_version())?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app_id: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let app_id = to_text(env, &app_id)?;
        Ok(handle(env, &class, nativeui_c::nui_application_create(pointer(&app_id)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationRun<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_application_run(app as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationIsRunning<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_application_is_running(app as usize as *mut _, &mut result))?;
        Ok(jboolean::from(result != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationQuit<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_application_quit(app as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationSetQuitOnLastWindow<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, quit: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_application_set_quit_on_last_window(app as usize as *mut _, i32::from(quit != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationSetColorScheme<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, scheme: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_application_set_color_scheme(app as usize as *mut _, scheme))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationSetAccentColor<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, accent: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let accent = to_color(accent);
        status(env, &class, nativeui_c::nui_application_set_accent_color(app as usize as *mut _, accent.as_ref().map_or(std::ptr::null(), |c| c)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationIsDark<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_application_is_dark(app as usize as *mut _, &mut result))?;
        Ok(jboolean::from(result != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationLocale<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_application_locale(app as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationSetStyleSheet<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, name: JByteArray<'l>, source: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let name = to_text(env, &name)?;
        let source = to_text(env, &source)?;
        status(env, &class, nativeui_c::nui_application_set_style_sheet(app as usize as *mut _, pointer(&name), pointer(&source)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationRemoveStyleSheet<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, name: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let name = to_text(env, &name)?;
        status(env, &class, nativeui_c::nui_application_remove_style_sheet(app as usize as *mut _, pointer(&name)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationAnnounce<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, message: JByteArray<'l>, when: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let message = to_text(env, &message)?;
        status(env, &class, nativeui_c::nui_application_announce(app as usize as *mut _, pointer(&message), when))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_isUiThread<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(jboolean::from(nativeui_c::nui_is_ui_thread() != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationPlatform<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) -> jint {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_application_platform(app as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationToolkit<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_application_toolkit(app as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationSupport<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, feature: jint) -> jint {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_application_support(app as usize as *mut _, feature, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_timerCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, interval_ms: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_timer_create(interval_ms as u32) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_timerStart<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, timer: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_timer_start(timer as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_timerStop<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, timer: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_timer_stop(timer as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_timerSetInterval<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, timer: jlong, interval_ms: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_timer_set_interval(timer as usize as *mut _, interval_ms as u32))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_canvasCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_canvas_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_canvasSetDrawing<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, canvas: jlong, drawing: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_canvas_set_drawing(canvas as usize as *mut _, drawing as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_canvasSize<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, canvas: jlong) -> jintArray {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut width = 0i32;
        let mut height = 0i32;
        status(env, &class, nativeui_c::nui_canvas_size(canvas as usize as *mut _, &mut width, &mut height))?;
        Ok(ints(env, &[width, height])?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_drawing_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingClear<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_clear(drawing as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingMoveTo<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, x: jdouble, y: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_move_to(drawing as usize as *mut _, x, y))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingLineTo<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, x: jdouble, y: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_line_to(drawing as usize as *mut _, x, y))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingCubicTo<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, x1: jdouble, y1: jdouble, x2: jdouble, y2: jdouble, x: jdouble, y: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_cubic_to(drawing as usize as *mut _, x1, y1, x2, y2, x, y))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingArc<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, center_x: jdouble, center_y: jdouble, radius: jdouble, start: jdouble, sweep: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_arc(drawing as usize as *mut _, center_x, center_y, radius, start, sweep))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingClosePath<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_close_path(drawing as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingRect<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, x: jdouble, y: jdouble, width: jdouble, height: jdouble, radius: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_rect(drawing as usize as *mut _, x, y, width, height, radius))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingCircle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, center_x: jdouble, center_y: jdouble, radius: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_circle(drawing as usize as *mut _, center_x, center_y, radius))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingPaint<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, fill: jlong, stroke: jlong, stroke_width: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let fill = to_color(fill);
        let stroke = to_color(stroke);
        status(env, &class, nativeui_c::nui_drawing_paint(drawing as usize as *mut _, fill.as_ref().map_or(std::ptr::null(), |c| c), stroke.as_ref().map_or(std::ptr::null(), |c| c), stroke_width))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, x: jdouble, y: jdouble, content: JByteArray<'l>, size: jdouble, bold: jboolean, foreground: jlong, horizontal: jint, vertical: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        let foreground = to_color(foreground);
        status(env, &class, nativeui_c::nui_drawing_text(drawing as usize as *mut _, x, y, pointer(&content), size, i32::from(bold != 0), foreground.as_ref().map_or(std::ptr::null(), |c| c), horizontal, vertical))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingPushClip<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong, x: jdouble, y: jdouble, width: jdouble, height: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_push_clip(drawing as usize as *mut _, x, y, width, height))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_drawingPopClip<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, drawing: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_drawing_pop_clip(drawing as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testCanvasResize<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, canvas: jlong, width: jint, height: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_canvas_resize(canvas as usize as *mut _, width, height))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testCanvasPointer<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, canvas: jlong, kind: jint, x: jdouble, y: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_canvas_pointer(canvas as usize as *mut _, kind, x, y))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testCanvasKey<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, canvas: jlong, key: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let key = to_text(env, &key)?;
        status(env, &class, nativeui_c::nui_test_canvas_key(canvas as usize as *mut _, pointer(&key)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testCanvasDrawing<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, canvas: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_test_canvas_drawing(canvas as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_objectConnect<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, object: jlong, kind: jint, callback: JObject<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let data = callback_data(env, &callback)?;
        Ok(handle(env, &class, nativeui_c::nui_object_connect(object as usize as *mut _, kind, Some(run), data, Some(drop_data)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_connectionDisconnect<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, connection: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_connection_disconnect(connection as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationPost<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, callback: JObject<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let data = callback_data(env, &callback)?;
        status(env, &class, nativeui_c::nui_application_post(Some(run), data, Some(drop_data)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetRemoveFromParent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_remove_from_parent(widget as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, direction: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_layout_create(direction) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutCreateFlow<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, item_width: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_layout_create_flow(item_width) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutCreateOverlay<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_layout_create_overlay() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutAdd<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_add(layout as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutInsert<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong, index: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_insert(layout as usize as *mut _, index as usize, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutAddStretch<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_add_stretch(layout as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutAddSpacing<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong, pixels: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_add_spacing(layout as usize as *mut _, pixels))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutSetSpacing<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong, pixels: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_set_spacing(layout as usize as *mut _, pixels))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutSetHomogeneous<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong, homogeneous: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_set_homogeneous(layout as usize as *mut _, i32::from(homogeneous != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutCount<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0usize;
        status(env, &class, nativeui_c::nui_layout_count(layout as usize as *mut _, &mut result))?;
        Ok(result as jlong)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_layoutClear<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, layout: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_layout_clear(layout as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_gridCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_grid_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_gridSet<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, grid: jlong, child: jlong, row: jint, column: jint, row_span: jint, column_span: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_grid_set(grid as usize as *mut _, child as usize as *mut _, row, column, row_span, column_span))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_gridSetSpacing<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, grid: jlong, rows: jint, columns: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_grid_set_spacing(grid as usize as *mut _, rows, columns))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_gridClear<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, grid: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_grid_clear(grid as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_cardCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_card_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_cardSetChild<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, card: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_card_set_child(card as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_cardSetPadding<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, card: jlong, pixels: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_card_set_padding(card as usize as *mut _, pixels))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_scrollAreaCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_scroll_area_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_scrollAreaSetChild<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, area: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_scroll_area_set_child(area as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_scrollAreaScrollTo<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, area: jlong, offset: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_scroll_area_scroll_to(area as usize as *mut _, offset))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_scrollAreaSetFollowEnd<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, area: jlong, follow: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_scroll_area_set_follow_end(area as usize as *mut _, i32::from(follow != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_expanderCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, title: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        Ok(handle(env, &class, nativeui_c::nui_expander_create(pointer(&title)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_expanderSetChild<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, expander: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_expander_set_child(expander as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_expanderSetExpanded<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, expander: jlong, expanded: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_expander_set_expanded(expander as usize as *mut _, i32::from(expanded != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_expanderIsExpanded<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, expander: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_expander_is_expanded(expander as usize as *mut _, &mut result))?;
        Ok(jboolean::from(result != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_stackCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_stack_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_stackAdd<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, stack: jlong, page: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_stack_add(stack as usize as *mut _, page as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_stackSetCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, stack: jlong, index: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_stack_set_current(stack as usize as *mut _, index as usize))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_stackCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, stack: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i64;
        status(env, &class, nativeui_c::nui_stack_current(stack as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_tabs_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsAdd<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong, page: jlong, title: JByteArray<'l>, icon_name: JByteArray<'l>, closable: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let icon_name = to_text(env, &icon_name)?;
        status(env, &class, nativeui_c::nui_tabs_add(tabs as usize as *mut _, page as usize as *mut _, pointer(&title), pointer(&icon_name), i32::from(closable != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsRemove<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong, index: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_tabs_remove(tabs as usize as *mut _, index as usize))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsSetTitle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong, index: jlong, title: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        status(env, &class, nativeui_c::nui_tabs_set_title(tabs as usize as *mut _, index as usize, pointer(&title)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsSetModified<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong, index: jlong, modified: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_tabs_set_modified(tabs as usize as *mut _, index as usize, i32::from(modified != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsSetCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong, index: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_tabs_set_current(tabs as usize as *mut _, index as usize))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i64;
        status(env, &class, nativeui_c::nui_tabs_current(tabs as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_tabsCount<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, tabs: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0usize;
        status(env, &class, nativeui_c::nui_tabs_count(tabs as usize as *mut _, &mut result))?;
        Ok(result as jlong)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_splitterCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, direction: jint, start: jlong, end: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_splitter_create(direction, start as usize as *mut _, end as usize as *mut _) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_splitterSetPosition<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, splitter: jlong, pixels: jint, keep_end: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_splitter_set_position(splitter as usize as *mut _, pixels, i32::from(keep_end != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_splitterPosition<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, splitter: jlong) -> jint {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_splitter_position(splitter as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, title: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        Ok(handle(env, &class, nativeui_c::nui_menu_create(pointer(&title)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuAddItem<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, menu: jlong, id: JByteArray<'l>, title: JByteArray<'l>, icon_name: JByteArray<'l>, shortcut: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        let title = to_text(env, &title)?;
        let icon_name = to_text(env, &icon_name)?;
        let shortcut = to_text(env, &shortcut)?;
        status(env, &class, nativeui_c::nui_menu_add_item(menu as usize as *mut _, pointer(&id), pointer(&title), pointer(&icon_name), pointer(&shortcut)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuAddSeparator<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, menu: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_menu_add_separator(menu as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuAddSubmenu<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, menu: jlong, submenu: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_menu_add_submenu(menu as usize as *mut _, submenu as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuSetEnabled<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, menu: jlong, id: JByteArray<'l>, enabled: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_menu_set_enabled(menu as usize as *mut _, pointer(&id), i32::from(enabled != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuSetChecked<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, menu: jlong, id: JByteArray<'l>, checked: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_menu_set_checked(menu as usize as *mut _, pointer(&id), i32::from(checked != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_menuSetDestructive<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, menu: jlong, id: JByteArray<'l>, destructive: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_menu_set_destructive(menu as usize as *mut _, pointer(&id), i32::from(destructive != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_objectDestroy<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, object: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_object_destroy(object as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_objectRelease<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, object: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_object_release(object as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_objectIsAlive<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, object: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(jboolean::from(nativeui_c::nui_object_is_alive(object as usize as *mut _) != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_showMessage<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, owner: jlong, kind: jint, title: JByteArray<'l>, message: JByteArray<'l>, labels: JObjectArray<'l>, roles: JIntArray<'l>, callback: JObject<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let message = to_text(env, &message)?;
        let labels = to_texts(env, &labels)?;
        let roles = to_integers(env, &roles)?;
        let data = callback_data(env, &callback)?;
        status(env, &class, nativeui_c::nui_show_message(owner as usize as *mut _, kind, pointer(&title), pointer(&message), labels.pointer(), roles.as_ptr(), labels.len(), Some(run), data, Some(drop_data)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_showTextPrompt<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, owner: jlong, title: JByteArray<'l>, message: JByteArray<'l>, initial_text: JByteArray<'l>, accept_label: JByteArray<'l>, cancel_label: JByteArray<'l>, callback: JObject<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let message = to_text(env, &message)?;
        let initial_text = to_text(env, &initial_text)?;
        let accept_label = to_text(env, &accept_label)?;
        let cancel_label = to_text(env, &cancel_label)?;
        let data = callback_data(env, &callback)?;
        status(env, &class, nativeui_c::nui_show_text_prompt(owner as usize as *mut _, pointer(&title), pointer(&message), pointer(&initial_text), pointer(&accept_label), pointer(&cancel_label), Some(run), data, Some(drop_data)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_showFileDialog<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, owner: jlong, mode: jint, title: JByteArray<'l>, directory: JByteArray<'l>, file_name: JByteArray<'l>, filters: JObjectArray<'l>, callback: JObject<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let directory = to_text(env, &directory)?;
        let file_name = to_text(env, &file_name)?;
        let filters = to_filters(env, &filters)?;
        let data = callback_data(env, &callback)?;
        status(env, &class, nativeui_c::nui_show_file_dialog(owner as usize as *mut _, mode, pointer(&title), pointer(&directory), pointer(&file_name), filters.pointer(), filters.len(), Some(run), data, Some(drop_data)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationSetClipboardText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_application_set_clipboard_text(app as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationRequestClipboardText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, callback: JObject<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let data = callback_data(env, &callback)?;
        status(env, &class, nativeui_c::nui_application_request_clipboard_text(app as usize as *mut _, Some(run), data, Some(drop_data)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationOpenUri<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, uri: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let uri = to_text(env, &uri)?;
        status(env, &class, nativeui_c::nui_application_open_uri(app as usize as *mut _, pointer(&uri)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationNotify<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, title: JByteArray<'l>, body: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let body = to_text(env, &body)?;
        status(env, &class, nativeui_c::nui_application_notify(app as usize as *mut _, pointer(&title), pointer(&body)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationMoveToTrash<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, file: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let file = to_text(env, &file)?;
        status(env, &class, nativeui_c::nui_application_move_to_trash(app as usize as *mut _, pointer(&file)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_applicationRevealFile<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app: jlong, file: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let file = to_text(env, &file)?;
        status(env, &class, nativeui_c::nui_application_reveal_file(app as usize as *mut _, pointer(&file)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_lastError<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jint {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let code = nativeui_c::nui_last_error();
        Ok(code)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_lastErrorMessage<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(borrowed(env, nativeui_c::nui_last_error_message())?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testApplicationCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, app_id: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let app_id = to_text(env, &app_id)?;
        Ok(handle(env, &class, nativeui_c::nui_test_application_create(pointer(&app_id)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testClick<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_click(widget as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testType<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_test_type(widget as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testActivate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_activate(widget as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testToggle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, checked: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_toggle(widget as usize as *mut _, i32::from(checked != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testSetValue<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, value: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_set_value(widget as usize as *mut _, value))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testSelect<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, position: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_select(widget as usize as *mut _, position))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testAction<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, id: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_test_action(widget as usize as *mut _, pointer(&id)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testClose<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_close(widget as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testAnswerDialog<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, button: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_test_answer_dialog(button, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testAnswerFiles<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, paths: JObjectArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let paths = to_texts(env, &paths)?;
        status(env, &class, nativeui_c::nui_test_answer_files(paths.pointer(), paths.len()))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_testPanic<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_test_panic())?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_stringFree<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, string: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        nativeui_c::nui_string_free(string as usize as *mut _);
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetVisible<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, visible: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_visible(widget as usize as *mut _, i32::from(visible != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetEnabled<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, enabled: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_enabled(widget as usize as *mut _, i32::from(enabled != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetTooltip<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, tooltip: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let tooltip = to_text(env, &tooltip)?;
        status(env, &class, nativeui_c::nui_widget_set_tooltip(widget as usize as *mut _, pointer(&tooltip)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetMargins<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, top: jint, right: jint, bottom: jint, left: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_margins(widget as usize as *mut _, top, right, bottom, left))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetExpand<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, horizontal: jboolean, vertical: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_expand(widget as usize as *mut _, i32::from(horizontal != 0), i32::from(vertical != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetAlign<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, horizontal: jint, vertical: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_align(widget as usize as *mut _, horizontal, vertical))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetMinimumSize<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, width: jint, height: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_minimum_size(widget as usize as *mut _, width, height))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetMaximumWidth<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, width: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_maximum_width(widget as usize as *mut _, width))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetOpacity<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, opacity: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_opacity(widget as usize as *mut _, opacity))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetForeground<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, foreground: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let foreground = to_color(foreground);
        status(env, &class, nativeui_c::nui_widget_set_foreground(widget as usize as *mut _, foreground.as_ref().map_or(std::ptr::null(), |c| c)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetBackground<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, background: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let background = to_color(background);
        status(env, &class, nativeui_c::nui_widget_set_background(widget as usize as *mut _, background.as_ref().map_or(std::ptr::null(), |c| c)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetCornerRadius<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, pixels: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_corner_radius(widget as usize as *mut _, pixels))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetMaterial<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, wanted: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_material(widget as usize as *mut _, wanted))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetName<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, name: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let name = to_text(env, &name)?;
        status(env, &class, nativeui_c::nui_widget_set_name(widget as usize as *mut _, pointer(&name)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetClass<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, class_name: JByteArray<'l>, on: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let class_name = to_text(env, &class_name)?;
        status(env, &class, nativeui_c::nui_widget_set_class(widget as usize as *mut _, pointer(&class_name), i32::from(on != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetStyle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, style: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let style = to_text(env, &style)?;
        status(env, &class, nativeui_c::nui_widget_set_style(widget as usize as *mut _, pointer(&style)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetFocus<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_focus(widget as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetHasFocus<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_widget_has_focus(widget as usize as *mut _, &mut result))?;
        Ok(jboolean::from(result != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetBounds<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong) -> jdoubleArray {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = NuiRect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
        status(env, &class, nativeui_c::nui_widget_bounds(widget as usize as *mut _, &mut result))?;
        Ok(doubles(env, &[result.x, result.y, result.width, result.height])?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetAccessibleName<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, name: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let name = to_text(env, &name)?;
        status(env, &class, nativeui_c::nui_widget_set_accessible_name(widget as usize as *mut _, pointer(&name)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetAccessibleDescription<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, description: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let description = to_text(env, &description)?;
        status(env, &class, nativeui_c::nui_widget_set_accessible_description(widget as usize as *mut _, pointer(&description)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetAccessibleRole<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, role: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_accessible_role(widget as usize as *mut _, role))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetAccessibleLabel<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, label: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_accessible_label(widget as usize as *mut _, label as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_widgetSetContextMenu<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, widget: jlong, menu: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_widget_set_context_menu(widget as usize as *mut _, menu as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, content: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        Ok(handle(env, &class, nativeui_c::nui_label_create(pointer(&content)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelSetText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, label: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_label_set_text(label as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, label: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_label_text(label as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelSetStyle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, label: jlong, style: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_label_set_style(label as usize as *mut _, style))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelSetTone<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, label: jlong, label_tone: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_label_set_tone(label as usize as *mut _, label_tone))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelSetWrap<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, label: jlong, wrap: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_label_set_wrap(label as usize as *mut _, i32::from(wrap != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_labelSetElided<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, label: jlong, elided: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_label_set_elided(label as usize as *mut _, i32::from(elided != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_buttonCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, content: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        Ok(handle(env, &class, nativeui_c::nui_button_create(pointer(&content)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_buttonSetText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, button: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_button_set_text(button as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_buttonSetIcon<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, button: jlong, icon_name: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let icon_name = to_text(env, &icon_name)?;
        status(env, &class, nativeui_c::nui_button_set_icon(button as usize as *mut _, pointer(&icon_name)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_buttonSetStyle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, button: jlong, style: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_button_set_style(button as usize as *mut _, style))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_buttonSetChecked<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, button: jlong, checked: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_button_set_checked(button as usize as *mut _, i32::from(checked != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_buttonSetMenu<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, button: jlong, menu: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_button_set_menu(button as usize as *mut _, menu as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_lineEditCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, kind: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_line_edit_create(kind) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_lineEditSetText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, edit: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_line_edit_set_text(edit as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_lineEditText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, edit: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_line_edit_text(edit as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_lineEditSetPlaceholder<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, edit: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_line_edit_set_placeholder(edit as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_textEditCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, code: jboolean) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_text_edit_create(i32::from(code != 0)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_textEditSetText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, edit: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_text_edit_set_text(edit as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_textEditText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, edit: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_text_edit_text(edit as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_textEditSetWrap<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, edit: jlong, wrap: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_text_edit_set_wrap(edit as usize as *mut _, i32::from(wrap != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_checkBoxCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, content: JByteArray<'l>, checked: jboolean) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        Ok(handle(env, &class, nativeui_c::nui_check_box_create(pointer(&content), i32::from(checked != 0)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_checkBoxSetText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, check_box: jlong, content: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_check_box_set_text(check_box as usize as *mut _, pointer(&content)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_checkBoxSetChecked<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, check_box: jlong, checked: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_check_box_set_checked(check_box as usize as *mut _, i32::from(checked != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_checkBoxIsChecked<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, check_box: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_check_box_is_checked(check_box as usize as *mut _, &mut result))?;
        Ok(jboolean::from(result != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_switchCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, checked: jboolean) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_switch_create(i32::from(checked != 0)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_switchSetChecked<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, switch_: jlong, checked: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_switch_set_checked(switch_ as usize as *mut _, i32::from(checked != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_switchIsChecked<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, switch_: jlong) -> jboolean {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i32;
        status(env, &class, nativeui_c::nui_switch_is_checked(switch_ as usize as *mut _, &mut result))?;
        Ok(jboolean::from(result != 0))
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_sliderCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, min: jdouble, max: jdouble, step: jdouble) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_slider_create(min, max, step) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_sliderSetRange<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, slider: jlong, min: jdouble, max: jdouble, step: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_slider_set_range(slider as usize as *mut _, min, max, step))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_sliderSetValue<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, slider: jlong, value: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_slider_set_value(slider as usize as *mut _, value))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_sliderValue<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, slider: jlong) -> jdouble {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0f64;
        status(env, &class, nativeui_c::nui_slider_value(slider as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_numberFieldCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, min: jdouble, max: jdouble, step: jdouble) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_number_field_create(min, max, step) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_numberFieldSetRange<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, field: jlong, min: jdouble, max: jdouble, step: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_number_field_set_range(field as usize as *mut _, min, max, step))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_numberFieldSetValue<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, field: jlong, value: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_number_field_set_value(field as usize as *mut _, value))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_numberFieldValue<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, field: jlong) -> jdouble {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0f64;
        status(env, &class, nativeui_c::nui_number_field_value(field as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_numberFieldSetDigits<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, field: jlong, digits: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_number_field_set_digits(field as usize as *mut _, digits as u32))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_choiceCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, kind: jint, items: JObjectArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let items = to_texts(env, &items)?;
        Ok(handle(env, &class, nativeui_c::nui_choice_create(kind, items.pointer(), items.len()) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_choiceSetItems<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, choice: jlong, items: JObjectArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let items = to_texts(env, &items)?;
        status(env, &class, nativeui_c::nui_choice_set_items(choice as usize as *mut _, items.pointer(), items.len()))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_choiceSetCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, choice: jlong, position: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_choice_set_current(choice as usize as *mut _, position))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_choiceCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, choice: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i64;
        status(env, &class, nativeui_c::nui_choice_current(choice as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_list_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listInsert<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong, position: jlong, title: JByteArray<'l>, subtitle: JByteArray<'l>, icon_name: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let subtitle = to_text(env, &subtitle)?;
        let icon_name = to_text(env, &icon_name)?;
        status(env, &class, nativeui_c::nui_list_insert(list as usize as *mut _, position as usize, pointer(&title), pointer(&subtitle), pointer(&icon_name)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listSet<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong, position: jlong, title: JByteArray<'l>, subtitle: JByteArray<'l>, icon_name: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let subtitle = to_text(env, &subtitle)?;
        let icon_name = to_text(env, &icon_name)?;
        status(env, &class, nativeui_c::nui_list_set(list as usize as *mut _, position as usize, pointer(&title), pointer(&subtitle), pointer(&icon_name)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listSetTitles<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong, titles: JObjectArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let titles = to_texts(env, &titles)?;
        status(env, &class, nativeui_c::nui_list_set_titles(list as usize as *mut _, titles.pointer(), titles.len()))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listRemove<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong, position: jlong, count: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_list_remove(list as usize as *mut _, position as usize, count as usize))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listCount<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0usize;
        status(env, &class, nativeui_c::nui_list_count(list as usize as *mut _, &mut result))?;
        Ok(result as jlong)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listSetCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong, position: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_list_set_current(list as usize as *mut _, position))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_listCurrent<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, list: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut result = 0i64;
        status(env, &class, nativeui_c::nui_list_current(list as usize as *mut _, &mut result))?;
        Ok(result)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_datePickerCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_date_picker_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_datePickerSetDate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, picker: jlong, year: jint, month: jint, day: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_date_picker_set_date(picker as usize as *mut _, year, month, day))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_datePickerDate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, picker: jlong) -> jintArray {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let mut year = 0i32;
        let mut month = 0i32;
        let mut day = 0i32;
        status(env, &class, nativeui_c::nui_date_picker_date(picker as usize as *mut _, &mut year, &mut month, &mut day))?;
        Ok(ints(env, &[year, month, day])?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_progressBarCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_progress_bar_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_progressBarSetValue<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, bar: jlong, value: jdouble) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_progress_bar_set_value(bar as usize as *mut _, value))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_spinnerCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_spinner_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_spinnerSetActive<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, spinner: jlong, active: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_spinner_set_active(spinner as usize as *mut _, i32::from(active != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_iconCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, icon_name: JByteArray<'l>, size: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let icon_name = to_text(env, &icon_name)?;
        Ok(handle(env, &class, nativeui_c::nui_icon_create(pointer(&icon_name), size) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_iconSetTone<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, icon_widget: jlong, icon_tone: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_icon_set_tone(icon_widget as usize as *mut _, icon_tone))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_badgeCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, content: JByteArray<'l>, badge_tone: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        Ok(handle(env, &class, nativeui_c::nui_badge_create(pointer(&content), badge_tone) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_badgeSet<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, badge: jlong, content: JByteArray<'l>, badge_tone: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let content = to_text(env, &content)?;
        status(env, &class, nativeui_c::nui_badge_set(badge as usize as *mut _, pointer(&content), badge_tone))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_imageCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_image_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_imageSetRgba<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, image: jlong, width: jint, height: jint, pixels: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let pixels = to_bytes(env, &pixels)?;
        status(env, &class, nativeui_c::nui_image_set_rgba(image as usize as *mut _, width as u32, height as u32, pixels.as_ptr(), pixels.len()))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_infoBarCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, title: JByteArray<'l>, message: JByteArray<'l>, bar_tone: jint) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        let message = to_text(env, &message)?;
        Ok(handle(env, &class, nativeui_c::nui_info_bar_create(pointer(&title), pointer(&message), bar_tone) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_infoBarSetText<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, bar: jlong, message: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let message = to_text(env, &message)?;
        status(env, &class, nativeui_c::nui_info_bar_set_text(bar as usize as *mut _, pointer(&message)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_infoBarSetAction<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, bar: jlong, id: JByteArray<'l>, title: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        let title = to_text(env, &title)?;
        status(env, &class, nativeui_c::nui_info_bar_set_action(bar as usize as *mut _, pointer(&id), pointer(&title)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_infoBarSetClosable<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, bar: jlong, closable: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_info_bar_set_closable(bar as usize as *mut _, i32::from(closable != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_separatorCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_separator_create() as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, title: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        Ok(handle(env, &class, nativeui_c::nui_window_create(pointer(&title)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetTitle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, title: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        status(env, &class, nativeui_c::nui_window_set_title(window as usize as *mut _, pointer(&title)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetSubtitle<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, subtitle: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let subtitle = to_text(env, &subtitle)?;
        status(env, &class, nativeui_c::nui_window_set_subtitle(window as usize as *mut _, pointer(&subtitle)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowResize<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, width: jint, height: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_resize(window as usize as *mut _, width, height))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetMinimumSize<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, width: jint, height: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_set_minimum_size(window as usize as *mut _, width, height))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetChild<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_set_child(window as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowAddPage<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, id: JByteArray<'l>, title: JByteArray<'l>, icon_name: JByteArray<'l>, page: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        let title = to_text(env, &title)?;
        let icon_name = to_text(env, &icon_name)?;
        status(env, &class, nativeui_c::nui_window_add_page(window as usize as *mut _, pointer(&id), pointer(&title), pointer(&icon_name), page as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetCurrentPage<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, id: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_window_set_current_page(window as usize as *mut _, pointer(&id)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowCurrentPage<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong) -> jstring {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(owned(env, &class, nativeui_c::nui_window_current_page(window as usize as *mut _))?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetPageBadge<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, id: JByteArray<'l>, badge: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        let badge = to_text(env, &badge)?;
        status(env, &class, nativeui_c::nui_window_set_page_badge(window as usize as *mut _, pointer(&id), pointer(&badge)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetSidebarVisible<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, visible: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_set_sidebar_visible(window as usize as *mut _, i32::from(visible != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowAddAction<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, id: JByteArray<'l>, title: JByteArray<'l>, icon_name: JByteArray<'l>, secondary: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        let title = to_text(env, &title)?;
        let icon_name = to_text(env, &icon_name)?;
        status(env, &class, nativeui_c::nui_window_add_action(window as usize as *mut _, pointer(&id), pointer(&title), pointer(&icon_name), i32::from(secondary != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetActionEnabled<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, id: JByteArray<'l>, enabled: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_window_set_action_enabled(window as usize as *mut _, pointer(&id), i32::from(enabled != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetMenuBar<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, menus: JLongArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let menus = to_handles(env, &menus)?;
        status(env, &class, nativeui_c::nui_window_set_menu_bar(window as usize as *mut _, menus.as_ptr().cast(), menus.len()))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetSearch<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, placeholder: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let placeholder = to_text(env, &placeholder)?;
        status(env, &class, nativeui_c::nui_window_set_search(window as usize as *mut _, pointer(&placeholder)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetAcceptFiles<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, accept: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_set_accept_files(window as usize as *mut _, i32::from(accept != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowToast<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, message: JByteArray<'l>, message_tone: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let message = to_text(env, &message)?;
        status(env, &class, nativeui_c::nui_window_toast(window as usize as *mut _, pointer(&message), message_tone))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSetConfirmClose<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, confirm: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_set_confirm_close(window as usize as *mut _, i32::from(confirm != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowShow<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_show(window as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowClose<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_window_close(window as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_windowSavePng<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, window: jlong, file: JByteArray<'l>) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let file = to_text(env, &file)?;
        status(env, &class, nativeui_c::nui_window_save_png(window as usize as *mut _, pointer(&file)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_dialogCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, owner: jlong, title: JByteArray<'l>) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let title = to_text(env, &title)?;
        Ok(handle(env, &class, nativeui_c::nui_dialog_create(owner as usize as *mut _, pointer(&title)) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_dialogSetChild<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, dialog: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_dialog_set_child(dialog as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_dialogAddButton<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, dialog: jlong, id: JByteArray<'l>, title: JByteArray<'l>, role: jint) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        let title = to_text(env, &title)?;
        status(env, &class, nativeui_c::nui_dialog_add_button(dialog as usize as *mut _, pointer(&id), pointer(&title), role))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_dialogSetButtonEnabled<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, dialog: jlong, id: JByteArray<'l>, enabled: jboolean) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        let id = to_text(env, &id)?;
        status(env, &class, nativeui_c::nui_dialog_set_button_enabled(dialog as usize as *mut _, pointer(&id), i32::from(enabled != 0)))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_dialogShow<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, dialog: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_dialog_show(dialog as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_dialogClose<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, dialog: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_dialog_close(dialog as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_popoverCreate<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, anchor: jlong) -> jlong {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        Ok(handle(env, &class, nativeui_c::nui_popover_create(anchor as usize as *mut _) as usize)?)
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_popoverSetChild<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, popover: jlong, child: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_popover_set_child(popover as usize as *mut _, child as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_popoverShow<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, popover: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_popover_show(popover as usize as *mut _))?;
        Ok(())
    })
}

#[no_mangle]
pub unsafe extern "system" fn Java_ax_ibr_nativeui_Abi_popoverHide<'l>(mut env: JNIEnv<'l>, class: JClass<'l>, popover: jlong) {
    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.
    guard(&mut env, |env| unsafe {
        status(env, &class, nativeui_c::nui_popover_hide(popover as usize as *mut _))?;
        Ok(())
    })
}

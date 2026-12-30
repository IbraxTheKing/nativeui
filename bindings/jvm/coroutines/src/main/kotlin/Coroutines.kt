/** NativeUI avec les coroutines : le thread de l'interface, et les dialogues qu'on attend. */
package ax.ibr.nativeui.kotlin.coroutines

import java.nio.file.Path
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.resume
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainCoroutineDispatcher
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import ax.ibr.nativeui.Application
import ax.ibr.nativeui.DialogKind
import ax.ibr.nativeui.Dialogs
import ax.ibr.nativeui.FileDialogMode
import ax.ibr.nativeui.Widget

/** Le thread de l'interface. `immediate` n'attend pas le tour suivant quand on y est déjà. */
public val Dispatchers.NativeUI: MainCoroutineDispatcher get() = Posted

private object Posted : UiDispatcher() {
    override val immediate: MainCoroutineDispatcher get() = Immediate
}

private object Immediate : UiDispatcher() {
    override val immediate: MainCoroutineDispatcher get() = this
    override fun isDispatchNeeded(context: CoroutineContext): Boolean = !Application.isUiThread()
}

private sealed class UiDispatcher : MainCoroutineDispatcher() {
    override fun dispatch(context: CoroutineContext, block: Runnable) {
        if (Application.post(block)) return
        // Plus d'application : la coroutine s'annule, et finit ailleurs.
        context.cancel(CancellationException("L'application NativeUI est fermée"))
        Dispatchers.IO.dispatch(context, block)
    }

    override fun toString(): String = "Dispatchers.NativeUI" + if (this === Immediate) ".immediate" else ""
}

/**
 * Une portée sur le thread de l'interface, annulée quand la boucle s'arrête : les blocs
 * `finally` y voient encore les widgets. L'erreur d'une coroutine suit le chemin de celles
 * des rappels : `setOnError`, sinon `run()`.
 */
public fun Application.uiScope(): CoroutineScope {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.NativeUI.immediate + CoroutineExceptionHandler { _, e -> Application.post { throw e } })
    onClosing { scope.cancel() }
    return scope
}

/** La position de la réponse choisie. */
public suspend fun showMessage(owner: Widget?, kind: DialogKind, title: String, message: String?, answers: List<Dialogs.Answer>): Int =
    answer { c -> Dialogs.showMessage(owner, kind, title, message, answers) { c.answer(it) } }

/** Le texte saisi, ou `null` si l'utilisateur renonce. */
public suspend fun promptText(owner: Widget?, title: String, accept: String, cancel: String, message: String? = null, initialText: String = ""): String? =
    answer { c -> Dialogs.showTextPrompt(owner, title, message, initialText, accept, cancel) { c.answer(it) } }

/** Les fichiers choisis, vide si l'utilisateur renonce. [filters] : `"Images" to "png;jpg"`. */
public suspend fun chooseFiles(
    owner: Widget?,
    mode: FileDialogMode,
    title: String,
    directory: Path? = null,
    fileName: String? = null,
    filters: Map<String, String> = emptyMap(),
): List<Path> = answer { c -> Dialogs.showFileDialog(owner, mode, title, directory, fileName, filters) { c.answer(it) } }

/** Le texte du presse-papiers, ou `null`. */
public suspend fun Application.readClipboardText(): String? = answer { c -> requestClipboardText { c.answer(it) } }

private suspend fun <T> answer(ask: (CancellableContinuation<T>) -> Unit): T =
    withContext(Dispatchers.NativeUI.immediate) { suspendCancellableCoroutine(ask) }

/** Une réponse à une coroutine annulée entre-temps ne sert plus. */
private fun <T> CancellableContinuation<T>.answer(value: T) {
    if (isActive) resume(value)
}

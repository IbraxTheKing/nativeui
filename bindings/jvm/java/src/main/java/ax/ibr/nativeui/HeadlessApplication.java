package ax.ibr.nativeui;

import java.nio.file.Path;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Pour les tests : application sans affichage, avec une vraie boucle, et gestes simulés. Se relance,
 * et se recrée après {@link #close}. Les gestes lèvent l'exception sortie d'un rappel. Sans garantie
 * de version.
 */
public final class HeadlessApplication extends Application {
    public HeadlessApplication() {
        super(Abi.testApplicationCreate(Convert.text("ax.ibr.nativeui.essais")));
    }

    private static void perform(Runnable gesture) {
        try {
            gesture.run();
        } finally {
            rethrow();
        }
    }

    public static void click(Widget widget) {
        perform(() -> Abi.testClick(widget.handle));
    }

    public static void type(Widget widget, String text) {
        perform(() -> Abi.testType(widget.handle, Convert.text(text)));
    }

    /** Touche Entrée. */
    public static void activate(Widget widget) {
        perform(() -> Abi.testActivate(widget.handle));
    }

    public static void toggle(Widget widget, boolean checked) {
        perform(() -> Abi.testToggle(widget.handle, checked));
    }

    public static void setValue(Widget widget, double value) {
        perform(() -> Abi.testSetValue(widget.handle, value));
    }

    public static void select(Widget widget, int position) {
        perform(() -> Abi.testSelect(widget.handle, position));
    }

    public static void action(Widget widget, String id) {
        perform(() -> Abi.testAction(widget.handle, Convert.text(id)));
    }

    /** Ferme une fenêtre ou un dialogue, comme l'utilisateur. */
    public static void closeByUser(Widget widget) {
        perform(() -> Abi.testClose(widget.handle));
    }

    /** Répond au plus ancien message ; `text` pour une demande de texte. */
    public static void answerDialog(int button, @Nullable String text) {
        perform(() -> Abi.testAnswerDialog(button, Convert.optional(text)));
    }

    public static void answerFiles(List<Path> files) {
        perform(() -> Abi.testAnswerFiles(Convert.texts(files.stream().map(Path::toString).toArray(String[]::new))));
    }

    /** Donne cette taille à une surface. */
    public static void resize(Canvas canvas, int width, int height) {
        perform(() -> Abi.testCanvasResize(canvas.handle, width, height));
    }

    public static void pointerDown(Canvas canvas, double x, double y) {
        perform(() -> Abi.testCanvasPointer(canvas.handle, Abi.EVENT_POINTER_DOWN, x, y));
    }

    public static void pointerMove(Canvas canvas, double x, double y) {
        perform(() -> Abi.testCanvasPointer(canvas.handle, Abi.EVENT_POINTER_MOVED, x, y));
    }

    public static void pointerUp(Canvas canvas, double x, double y) {
        perform(() -> Abi.testCanvasPointer(canvas.handle, Abi.EVENT_POINTER_UP, x, y));
    }

    /** Touche, écrite comme un raccourci : « Left », « Primary+S ». */
    public static void key(Canvas canvas, String key) {
        perform(() -> Abi.testCanvasKey(canvas.handle, Convert.text(key)));
    }

    /** Ce que montre une surface, une opération par ligne. */
    public static String drawing(Canvas canvas) {
        return Abi.testCanvasDrawing(canvas.handle);
    }

    /** Provoque un défaut interne. */
    public static void panic() {
        perform(Abi::testPanic);
    }
}

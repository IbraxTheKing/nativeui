package ax.ibr.nativeui;

import java.util.function.BiConsumer;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/**
 * Surface dessinée par le programme : la classe à étendre pour écrire son propre widget.
 *
 * <pre>{@code
 * final class Gauge extends Canvas {
 *     private double value;
 *
 *     Gauge() {
 *         setAccessibleRole(AccessibleRole.IMAGE);
 *         update();
 *     }
 *
 *     void setValue(double value) {
 *         this.value = value;
 *         update();
 *     }
 *
 *     protected Size measure(int width) {
 *         return new Size(120, 24);
 *     }
 *
 *     protected void paint(Drawing d, int width, int height) {
 *         d.rect(0, 0, width * value, height, 4).paint(new Color(53, 132, 228));
 *     }
 * }
 * }</pre>
 *
 * <p>Un constructeur finit par {@link #update}, qui donne la première taille. La surface se tient en
 * vie elle-même jusqu'à sa destruction : une qui n'est jamais placée se détruit par {@link #destroy}.
 *
 * <p>Provisoire, comme toute l'interface 0.x.
 */
public class Canvas extends Widget {
    private @Nullable Drawing drawing;
    private @Nullable Size measured;

    // La taille n'arrive que d'un tour de boucle : l'objet est alors construit.
    @SuppressWarnings("this-escape")
    public Canvas() {
        super(Abi.canvasCreate());
        connect(Abi.EVENT_RESIZED, e -> update());
    }

    /** Dessine le contenu. Appelée quand la taille change et par {@link #update}. */
    protected void paint(Drawing drawing, int width, int height) {}

    /**
     * Taille dont le contenu a besoin, pour la largeur actuelle (0 au départ) ; null : celle de
     * {@link #setMinimumSize}. La largeur rendue ne doit pas dépendre de celle reçue.
     */
    protected @Nullable Size measure(int width) {
        return null;
    }

    /** Mesure et dessine à nouveau : à appeler quand le contenu change. */
    public final void update() {
        Size size = getSize();
        Size need = measure(size.width);
        if (need != null && (measured == null || need.width != measured.width || need.height != measured.height)) {
            measured = need;
            setMinimumSize(need.width, need.height);
        }
        if (size.width == 0 || size.height == 0) return;
        if (drawing == null) drawing = new Drawing();
        drawing.clear();
        paint(drawing, size.width, size.height);
        Abi.canvasSetDrawing(handle, drawing.handle);
    }

    /** Taille actuelle ; 0 tant que la surface n'est pas à l'écran. */
    public final Size getSize() {
        int[] s = Abi.canvasSize(handle);
        return new Size(s[0], s[1]);
    }

    private Connection onPointer(int kind, Consumer<PointerEvent> function) {
        return connect(kind, e -> function.accept(e.pointer()));
    }

    /** Bouton enfoncé, ou doigt posé. */
    public final Connection onPointerDown(Consumer<PointerEvent> function) {
        return onPointer(Abi.EVENT_POINTER_DOWN, function);
    }

    /** Déplacement, bouton enfoncé ou non. */
    public final Connection onPointerMoved(Consumer<PointerEvent> function) {
        return onPointer(Abi.EVENT_POINTER_MOVED, function);
    }

    public final Connection onPointerUp(Consumer<PointerEvent> function) {
        return onPointer(Abi.EVENT_POINTER_UP, function);
    }

    /** Le pointeur entre dans la surface. */
    public final Connection onPointerEntered(Consumer<PointerEvent> function) {
        return onPointer(Abi.EVENT_POINTER_ENTERED, function);
    }

    /** Le pointeur sort de la surface. */
    public final Connection onPointerLeft(Runnable function) {
        return connect(Abi.EVENT_POINTER_LEFT, e -> function.run());
    }

    /** Geste interrompu : `onPointerUp` ne viendra pas. */
    public final Connection onPointerCancelled(Runnable function) {
        return connect(Abi.EVENT_POINTER_CANCELLED, e -> function.run());
    }

    /** Molette ou défilement, en pixels. */
    public final Connection onScrolled(BiConsumer<Double, Double> function) {
        return connect(Abi.EVENT_SCROLLED, e -> function.accept(e.x, e.y));
    }

    /** Touche qui n'écrit rien, ou raccourci : « Left », « Primary+C ». */
    public final Connection onKeyPressed(Consumer<String> function) {
        return connect(Abi.EVENT_KEY_PRESSED, e -> function.accept(e.text()));
    }

    /** Texte tapé, déjà composé. */
    public final Connection onTextInput(Consumer<String> function) {
        return connect(Abi.EVENT_TEXT_INPUT, e -> function.accept(e.text()));
    }

    /** Autre thème du système ; vrai s'il est sombre. */
    public final Connection onAppearanceChanged(Consumer<Boolean> function) {
        return connect(Abi.EVENT_APPEARANCE_CHANGED, e -> function.accept(e.checked()));
    }
}

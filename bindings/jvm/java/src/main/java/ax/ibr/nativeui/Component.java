package ax.ibr.nativeui;

import java.util.Objects;

/**
 * Pour écrire un composant fait d'autres widgets. Il se place et se règle comme tout widget.
 *
 * <pre>{@code
 * final class Setting extends Component {
 *     private final Switch toggle;
 *
 *     Setting(String title) {
 *         this(new Label(title), new Switch());
 *     }
 *
 *     private Setting(Label label, Switch toggle) {
 *         super(new Row(label, toggle));
 *         this.toggle = toggle;
 *     }
 * }
 * }</pre>
 */
public abstract class Component extends Widget {
    /** Rendu au ramasse-miettes avec le composant, pas avant. */
    private final Widget root;

    /** `root` : le widget extérieur, qui contient les autres. */
    protected Component(Widget root) {
        super(Objects.requireNonNull(root).handle);
        this.root = root;
    }
}

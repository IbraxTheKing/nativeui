package ax.ibr.nativeui;

import java.util.function.IntConsumer;

/** Liste déroulante, ou segments. */
public final class Choice extends Widget {
    public Choice(String... items) {
        this(ChoiceKind.COMBO, items);
    }

    public Choice(ChoiceKind kind, String... items) {
        super(Abi.choiceCreate(kind.value, Convert.texts(items)));
    }

    /** Remplace les textes. Annule le choix. */
    public void setItems(String... items) {
        Abi.choiceSetItems(handle, Convert.texts(items));
    }

    /** -1 : aucun. */
    public void setCurrent(int position) {
        Abi.choiceSetCurrent(handle, position);
    }

    /** Position choisie, -1 s'il n'y en a pas. */
    public int getCurrent() {
        return (int) Abi.choiceCurrent(handle);
    }

    /** Reçoit la position choisie, -1 s'il n'y en a pas. */
    public Connection onSelectionChanged(IntConsumer function) {
        return connect(Abi.EVENT_SELECTION_CHANGED, e -> function.accept(e.index()));
    }
}

package ax.ibr.nativeui;

import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.function.Consumer;
import java.util.function.IntConsumer;
import org.jspecify.annotations.Nullable;

/** Questions posées par le système. Tout rend la main tout de suite ; la réponse arrive ensuite. */
public final class Dialogs {
    private Dialogs() {}

    /** Réponse proposée par un message : un bouton. */
    public static final class Answer {
        final String title;
        final ButtonRole role;

        public Answer(String title, ButtonRole role) {
            this.title = title;
            this.role = role;
        }
    }

    /** Message avec un seul bouton, « OK ». */
    public static void showMessage(@Nullable Widget owner, DialogKind kind, String title, @Nullable String message) {
        showMessage(owner, kind, title, message, List.of(new Answer("OK", ButtonRole.DEFAULT)), i -> {});
    }

    /** `onResponse` reçoit la position du bouton choisi, ou -1 si le message est refermé. */
    public static void showMessage(
        @Nullable Widget owner, DialogKind kind, String title, @Nullable String message, List<Answer> buttons, IntConsumer onResponse) {
        Objects.requireNonNull(onResponse);
        int[] roles = buttons.stream().mapToInt(b -> b.role.value).toArray();
        String[] labels = buttons.stream().map(b -> b.title).toArray(String[]::new);
        Abi.showMessage(
            handle(owner), kind.value, Convert.text(title), Convert.optional(message), Convert.texts(labels), roles,
            new Callback(e -> onResponse.accept(e.index())));
    }

    /** Demande un texte. `onAnswer` reçoit la réponse, ou null. */
    public static void showTextPrompt(
        @Nullable Widget owner, String title, @Nullable String message, String initialText, String accept, String cancel,
        Consumer<@Nullable String> onAnswer) {
        Objects.requireNonNull(onAnswer);
        Abi.showTextPrompt(
            handle(owner), Convert.text(title), Convert.optional(message), Convert.optional(initialText), Convert.text(accept), Convert.text(cancel),
            new Callback(e -> onAnswer.accept(e.index == 0 ? e.text() : null)));
    }

    /** Sélecteur de fichiers. `onChosen` reçoit les chemins, aucun si l'utilisateur renonce. */
    public static void showFileDialog(@Nullable Widget owner, FileDialogMode mode, String title, Consumer<List<Path>> onChosen) {
        showFileDialog(owner, mode, title, null, null, Map.of(), onChosen);
    }

    /** `filters` : nom et extensions, « Images » et « png;jpg ». */
    public static void showFileDialog(
        @Nullable Widget owner, FileDialogMode mode, String title, @Nullable Path directory, @Nullable String fileName, Map<String, String> filters,
        Consumer<List<Path>> onChosen) {
        Objects.requireNonNull(onChosen);
        String[] pairs = filters.entrySet().stream().flatMap(f -> java.util.stream.Stream.of(f.getKey(), f.getValue())).toArray(String[]::new);
        Abi.showFileDialog(
            handle(owner), mode.value, Convert.text(title), directory == null ? null : Convert.path(directory), Convert.optional(fileName),
            Convert.texts(pairs), new Callback(e -> onChosen.accept(e.paths())));
    }

    private static long handle(@Nullable Widget owner) {
        return owner == null ? 0 : owner.handle;
    }
}

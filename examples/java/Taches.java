import java.util.List;
import java.util.concurrent.CompletableFuture;
import ax.ibr.nativeui.*;

/** Une application complète : des pages, une liste, un dialogue, une commande, et un calcul dans un autre thread. */
public final class Taches {
    private final Window window = new Window("Tâches");
    private final LineEdit entry = new LineEdit();
    private final ListView list = new ListView("Lire la documentation", "Écrire une application");
    private final ProgressBar progress = new ProgressBar();
    private final Button start = new Button("Lancer le calcul");

    private Taches() {
        window.resize(760, 480);
        window.addPage("tasks", "Tâches", tasksPage(), "check");
        window.addPage("work", "Calcul", workPage(), "clock");
        window.addAction("clear", "Vider", "delete");
        window.onAction(id -> {
            if (id.equals("clear")) askToClear();
        });
        window.show();
    }

    private Widget tasksPage() {
        entry.setPlaceholder("Nouvelle tâche");
        entry.setExpand(true, false);
        entry.onActivated(this::addTask);
        Button add = new Button("Ajouter");
        add.onClicked(this::addTask);
        Row row = new Row(entry, add);
        row.setSpacing(8);
        list.setAccessibleName("Tâches");
        list.setExpand(true, true);
        return page(row, list);
    }

    private Widget workPage() {
        Label text = new Label("Le calcul tourne dans un autre thread : la fenêtre reste vive.");
        text.setWrap(true);
        start.setStyle(ButtonStyle.ACCENT);
        start.onClicked(this::compute);
        return page(text, progress, start);
    }

    private static Column page(Widget... children) {
        Column page = new Column(children);
        page.setSpacing(12);
        page.setMargins(18);
        return page;
    }

    private void addTask() {
        if (!entry.getText().isEmpty()) {
            list.add(new ListItem(entry.getText(), "Ajoutée à l'instant", "check"));
            entry.setText("");
        }
        entry.focus();
    }

    private void askToClear() {
        List<Dialogs.Answer> answers = List.of(new Dialogs.Answer("Vider", ButtonRole.DESTRUCTIVE), new Dialogs.Answer("Annuler", ButtonRole.CANCEL));
        Dialogs.showMessage(window, DialogKind.QUESTION, "Vider la liste ?", "Toutes les tâches seront retirées.", answers, answer -> {
            if (answer != 0) return;
            list.clear();
            window.toast("Liste vidée", Tone.SUCCESS);
        });
    }

    private void compute() {
        start.setEnabled(false);
        CompletableFuture.runAsync(this::work).thenRunAsync(this::finished, Application.executor());
    }

    private void work() {
        for (int i = 1; i <= 20; i++) {
            try {
                Thread.sleep(60);
            } catch (InterruptedException e) {
                return;
            }
            double value = i / 20.0;
            // Seul chemin vers l'interface.
            Application.post(() -> progress.setValue(value));
        }
    }

    private void finished() {
        if (!window.isAlive()) return;
        start.setEnabled(true);
        window.toast("Calcul terminé", Tone.SUCCESS);
    }

    public static void main(String[] args) {
        try (Application app = new Application("org.exemple.taches")) {
            new Taches();
            app.run();
        }
    }
}

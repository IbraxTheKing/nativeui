import static ax.ibr.nativeui.HeadlessApplication.*;

import java.lang.ref.WeakReference;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import ax.ibr.nativeui.*;

/**
 * Conformité de la liaison Java : les scénarios de docs/ffi/conformite.md.
 *
 * <p>Sans argument, sans affichage ; avec « natif », sur l'interface réelle du système.
 */
public final class Conformite {
    interface Action {
        void run() throws Exception;
    }

    static boolean nativeUi;
    static int failures;
    static String scenario = "";
    /** Ce que le ramasse-miettes ne doit pas prendre avant la fin. */
    static final Deque<Step> next = new ArrayDeque<>();

    /** Une suite, ce qu'elle attend, et jusqu'à quand. */
    static final class Step {
        final Action run;
        private final BooleanSupplier ready;
        private final long limit = System.nanoTime() + 10_000_000_000L;

        Step(Action run, BooleanSupplier ready) {
            this.run = run;
            this.ready = ready;
        }

        boolean ready() {
            return ready.getAsBoolean() || System.nanoTime() - limit > 0;
        }
    }

    static void check(boolean ok) {
        if (ok) return;
        failures++;
        StackTraceElement at = StackWalker.getInstance().walk(s -> s.skip(1).findFirst().get().toStackTraceElement());
        System.out.println("  ÉCHEC " + scenario + ":" + at.getLineNumber());
    }

    static void fails(Class<? extends Throwable> expected, Action action) {
        Throwable got = null;
        try {
            action.run();
        } catch (Throwable t) {
            if (expected.isInstance(t) && t.getMessage() != null && !t.getMessage().isEmpty()) return;
            got = t;
        }
        failures++;
        StackTraceElement at = StackWalker.getInstance().walk(s -> s.skip(1).findFirst().get().toStackTraceElement());
        System.out.println("  ÉCHEC " + scenario + ":" + at.getLineNumber() + " : " + expected.getSimpleName() + " attendue, reçu : " + got);
    }

    /** La suite d'un scénario, une fois que la boucle a tourné un instant. */
    static void then(Action f) {
        then(f, () -> true);
    }

    /** Attend aussi `ready`, dix secondes au plus : une machine chargée peut être lente. */
    static void then(Action f, BooleanSupplier ready) {
        next.add(new Step(f, ready));
    }

    /** Laisse tourner la boucle un instant. Sans affichage seulement : celle du système ne tourne qu'une fois. */
    static void settle(Application app) {
        try (ax.ibr.nativeui.Timer t = new ax.ibr.nativeui.Timer(50, app::quit)) {
            t.start();
            app.run();
        }
    }

    /** Vrai si l'objet part au ramasse-miettes. */
    static boolean collected(WeakReference<?> reference) throws InterruptedException {
        for (int i = 0; i < 50 && reference.get() != null; i++) {
            System.gc();
            Thread.sleep(10);
        }
        return reference.get() == null;
    }

    static void beforeApplication() {
        check(Application.version().length() >= 5);
        check(!Application.isUiThread());
        fails(InvalidStateException.class, () -> new Label("x"));
        check(!Application.post(() -> check(false)));
        fails(java.util.concurrent.RejectedExecutionException.class, () -> Application.executor().execute(() -> {}));
    }

    static void windows(Application app) {
        Window w = new Window("Fenêtre");
        Label label = new Label("contenu");
        AtomicInteger gone = new AtomicInteger(), childGone = new AtomicInteger();
        w.onDestroyed(gone::incrementAndGet);
        label.onDestroyed(childGone::incrementAndGet);
        w.resize(480, 320);
        fails(InvalidArgumentException.class, () -> w.resize(0, 320));
        w.setChild(label);
        w.show();
        then(() -> {
            check(w.isAlive());
            w.close();
            w.close();
            check(gone.get() == 1 && childGone.get() == 1);
            fails(DestroyedException.class, () -> w.setTitle("x"));
            fails(DestroyedException.class, () -> label.setText("x"));
            check(label.toString().contains("détruit"));
        });
    }

    static void closing(Application app) throws Exception {
        Window w = new Window("Fermeture");
        AtomicInteger asked = new AtomicInteger();
        w.onCloseRequested(asked::incrementAndGet);
        w.setConfirmClose(true);
        closeByUser(w);
        check(asked.get() == 1 && w.isAlive());
        w.setConfirmClose(false);
        closeByUser(w);
        check(asked.get() == 2 && !w.isAlive());
        // Avec le système, c'est ainsi que finit le programme : voir `main`.
        if (nativeUi) return;
        Action closed = lastWindow(app);
        app.run();
        closed.run();
    }

    /** La dernière fenêtre fermée arrête la boucle. Rend ce qui le vérifie ensuite. */
    static Action lastWindow(Application app) {
        app.setQuitOnLastWindow(true);
        Window last = new Window("Dernière");
        last.show();
        ax.ibr.nativeui.Timer t = new ax.ibr.nativeui.Timer(20, last::close);
        t.start();
        return () -> {
            check(!last.isAlive());
            t.stop();
            app.setQuitOnLastWindow(false);
        };
    }

    static void widgets(Application app) {
        String[] items = {"un", "deux", "trois"};
        Label label = new Label("a");
        label.setStyle(TextStyle.TITLE);
        label.setMargins(1, 2, 3, 4);
        label.setTooltip("aide");
        label.setText("héhé 🎉");
        check(label.getText().equals("héhé 🎉"));
        fails(InvalidArgumentException.class, () -> label.setText("a\0b"));
        fails(NullPointerException.class, () -> label.setText(null));
        check(label.getText().equals("héhé 🎉"));

        Button button = new Button("Enregistrer");
        button.setIcon("save");
        fails(InvalidArgumentException.class, () -> button.setIcon("icône-inconnue"));
        button.setStyle(ButtonStyle.ACCENT);

        LineEdit line = new LineEdit();
        line.setText("abc");
        TextEdit text = new TextEdit(true);
        text.setText("a\nb");
        check(line.getText().equals("abc") && text.getText().equals("a\nb"));
        CheckBox box = new CheckBox("Option", true);
        check(box.isChecked());
        box.setChecked(false);
        check(!box.isChecked());
        Slider slider = new Slider(0, 10, 1);
        slider.setValue(4);
        check(slider.getValue() == 4);
        fails(InvalidArgumentException.class, () -> new Slider(10, 0, 1));

        Choice choice = new Choice(items);
        check(choice.getCurrent() == -1);
        choice.setCurrent(2);
        check(choice.getCurrent() == 2);
        fails(InvalidArgumentException.class, () -> choice.setCurrent(3));

        ListView list = new ListView(items);
        list.insert(1, new ListItem("un et demi", "sous-titre", "folder"));
        list.add("quatre");
        list.remove(0);
        check(list.size() == 4);
        fails(InvalidArgumentException.class, () -> list.remove(2, 5));
        list.setCurrent(2);
        check(list.getCurrent() == 2);
        list.setCurrent(-1);
        check(list.getCurrent() == -1);
        list.clear();
        check(list.size() == 0);

        DatePicker date = new DatePicker();
        LocalDate leap = LocalDate.of(2028, 2, 29);
        date.setDate(leap);
        check(leap.equals(date.getDate()));
        date.setDate(null);
        check(date.getDate() == null);

        new Image().setRgba(2, 1, new byte[] {-1, 0, 0, -1, 0, -1, 0, -1});
        fails(InvalidArgumentException.class, () -> new Image().setRgba(2, 2, new byte[3]));
        label.setForeground(new Color(200, 0, 0));
        label.setForeground(null);
        fails(IllegalArgumentException.class, () -> new Color(300, 0, 0));
        label.setAlign(Align.CENTER, Align.START);
        label.setInlineStyle("margin: 4");
        fails(InvalidArgumentException.class, () -> label.setInlineStyle("margin 4 {"));
        label.setAccessibleName("Titre");
        app.setStyleSheet("essai", "label { margin: 2; }");
        app.removeStyleSheet("essai");
    }

    static void events(Application app) {
        Button button = new Button("Clic");
        AtomicInteger clicks = new AtomicInteger();
        button.onClicked(clicks::incrementAndGet);
        click(button);
        click(button);
        check(clicks.get() == 2);
        List<Object> seen = new ArrayList<>();
        LineEdit line = new LineEdit();
        line.onTextChanged(seen::add);
        line.onActivated(() -> seen.add("entrée"));
        line.setText("programme");
        check(seen.isEmpty());
        type(line, "été");
        activate(line);
        check(seen.equals(List.of("été", "entrée")) && line.getText().equals("été"));
        seen.clear();
        Switch toggle = new Switch();
        NumberField field = new NumberField(0, 5, 0.5);
        Choice choice = new Choice(ChoiceKind.SEGMENTED, "a", "b");
        toggle.onToggled(seen::add);
        field.onValueChanged(seen::add);
        choice.onSelectionChanged(seen::add);
        HeadlessApplication.toggle(toggle, true);
        setValue(field, 2.5);
        select(choice, 1);
        check(seen.equals(List.of(true, 2.5, 1)));
        Card card = new Card(new Label("carte"));
        card.onClicked(() -> seen.add("carte"));
        click(card);
        check(seen.get(3).equals("carte"));
    }

    static void actions(Application app) {
        Window w = new Window("Commandes");
        List<String> seen = new ArrayList<>(), pages = new ArrayList<>(), picked = new ArrayList<>();
        w.onAction(seen::add);
        w.onPageChanged(pages::add);
        w.addAction("add", "Ajouter", "add");
        action(w, "add");
        Menu recent = new Menu("Récents").addItem("recent.1", "notes.txt");
        Menu file = new Menu("Fichier").addItem("file.save", "Enregistrer", "save", "Primary+S").addSeparator().addSubmenu(recent);
        fails(InvalidArgumentException.class, () -> file.addItem("x", "X", null, "Primary+Rien"));
        file.setEnabled("recent.1", false);
        fails(InvalidArgumentException.class, () -> file.setEnabled("absent", false));
        w.setMenuBar(file);
        action(w, "file.save");
        check(seen.equals(List.of("add", "file.save")));
        Label one = new Label("1");
        w.addPage("one", "Première", one, "home");
        w.addPage("two", "Seconde", new Label("2"));
        check(w.getCurrentPage().equals("one"));
        w.setCurrentPage("two");
        check(pages.equals(List.of("one", "two")));
        fails(InvalidArgumentException.class, () -> w.setCurrentPage("trois"));
        fails(InvalidStateException.class, () -> w.setChild(one));
        fails(InvalidStateException.class, one::destroy);
        Label label = new Label("menu");
        label.setContextMenu(file);
        label.onAction(picked::add);
        action(label, "file.save");
        check(picked.equals(List.of("file.save")));
        w.close();
        check(!one.isAlive());
    }

    static void errors(Application app) {
        Label label = new Label("x");
        try {
            label.setInlineStyle("}");
            check(false);
        } catch (NativeUIException e) {
            check(e.getCode() == 2 && e.getMessage().length() > 5);
        }
        fails(InvalidStateException.class, HeadlessApplication::new);
        fails(NativeUIException.class, HeadlessApplication::panic);
        label.setText("encore là");
        check((app.getPlatform() == Platform.HEADLESS) != nativeUi);
        if (!nativeUi) {
            check(app.support(Capability.NOTIFICATIONS) == Support.UNSUPPORTED);
            fails(UnsupportedException.class, () -> app.notify("a", "b"));
        }
    }

    static void ownership(Application app) throws InterruptedException {
        Label b = new Label("b"), kept = new Label("gardé");
        Row row = new Row();
        Column column = new Column(new Label("a"), row);
        column.setSpacing(4);
        column.insert(0, b);
        check(column.size() == 3);
        fails(InvalidArgumentException.class, () -> row.add(column));
        // Oublié de Java mais placé, un widget reste ; retiré, il disparaît.
        AtomicBoolean placedGone = new AtomicBoolean(), lostGone = new AtomicBoolean();
        WeakReference<Label> placed = new WeakReference<>(forgotten(row, placedGone));
        WeakReference<Label> lost = new WeakReference<>(forgotten(null, lostGone));
        check(collected(placed) && collected(lost));
        Window w = new Window("Parent");
        w.setChild(kept);
        w.setChild(column);
        check(kept.isAlive());
        w.show();
        Tabs tabs = new Tabs();
        Label page = new Label("1");
        tabs.add(page, "Un");
        tabs.add(new Label("2"), "Deux", "document", true);
        Stack stack = new Stack(page);
        check(tabs.size() == 1 && stack.getCurrent() == 0);
        tabs.remove(0);
        check(tabs.size() == 0 && tabs.getCurrent() == -1);
        then(() -> {
            // Le ramasse-miettes a rendu les deux entre-temps.
            check(!placedGone.get() && lostGone.get());
            row.clear();
            check(placedGone.get());
            w.destroy();
            check(!column.isAlive() && !b.isAlive() && kept.isAlive());
        });
    }

    static Label forgotten(Row parent, AtomicBoolean gone) {
        Label label = new Label("oublié");
        label.onDestroyed(() -> gone.set(true));
        if (parent != null) parent.add(label);
        return label;
    }

    static void callbacks(Application app) {
        // Détruire l'objet, puis sa fenêtre, pendant le rappel.
        Button self = new Button("x");
        List<Object> seen = new ArrayList<>();
        self.onClicked(() -> {
            self.destroy();
            seen.add(self.isAlive());
        });
        self.onClicked(() -> seen.add("jamais"));
        click(self);
        check(seen.equals(List.of(false)));
        Window w = new Window("x");
        Button closer = new Button("Fermer");
        w.setChild(closer);
        closer.onClicked(w::close);
        click(closer);
        check(!w.isAlive() && !closer.isAlive());

        Button button = new Button("x");
        AtomicInteger once = new AtomicInteger();
        Connection[] c = new Connection[1];
        c[0] = button.onClicked(() -> {
            once.incrementAndGet();
            c[0].disconnect();
        });
        click(button);
        click(button);
        c[0].disconnect();
        check(once.get() == 1);
        try (Connection scoped = button.onClicked(once::incrementAndGet)) {
            click(button);
        }
        click(button);
        check(once.get() == 2);

        // Une exception ne traverse pas la bibliothèque.
        button.onClicked(() -> {
            throw new ArithmeticException("dans un rappel");
        });
        List<Throwable> errors = new ArrayList<>();
        app.setOnError(errors::add);
        click(button);
        check(errors.size() == 1 && errors.get(0) instanceof ArithmeticException);
        app.setOnError(null);
        // Elle arrêterait la boucle du système, qui tourne déjà.
        if (!nativeUi) {
            fails(ArithmeticException.class, () -> click(button));
            Application.post(() -> {
                throw new ArithmeticException("dans la boucle");
            });
            fails(ArithmeticException.class, app::run);
        }

        // Oublié, un minuteur en marche continue.
        AtomicInteger beats = new AtomicInteger();
        ax.ibr.nativeui.Timer[] t = {new ax.ibr.nativeui.Timer(1, beats::incrementAndGet)};
        t[0].start();
        then(() -> {
            check(beats.get() >= 2);
            t[0].stop();
        }, () -> beats.get() >= 2);
    }

    static void threads(Application app) throws InterruptedException {
        Label label = new Label("fil");
        List<Integer> order = new ArrayList<>(), expected = new ArrayList<>();
        List<Throwable> refused = Collections.synchronizedList(new ArrayList<>());
        for (int i = 0; i < 500; i++) expected.add(i);
        Thread t = new Thread(() -> {
            try {
                label.setText("x");
            } catch (UiThreadException e) {
                refused.add(e);
            }
            for (int i = 0; i < 500; i++) {
                int n = i;
                Application.post(() -> order.add(n));
            }
        });
        t.start();
        t.join();
        check(refused.size() == 1 && order.isEmpty());
        // Un calcul ailleurs, son résultat dans l'interface.
        CompletableFuture<Void> done = CompletableFuture.supplyAsync(() -> Application.isUiThread() ? "non" : "calculé")
            .thenAcceptAsync(label::setText, Application.executor());
        then(() -> {
            check(order.equals(expected));
            check(done.isDone() && label.getText().equals("calculé"));
            AtomicBoolean woken = new AtomicBoolean();
            // Un post réveille une boucle endormie.
            Thread waker = new Thread(() -> Application.post(() -> {
                woken.set(true);
                if (!nativeUi) app.quit();
            }));
            waker.start();
            if (!nativeUi) app.run();
            then(() -> check(woken.get()), woken::get);
        }, () -> order.size() >= 500 && done.isDone());
    }

    static void services(Application app) {
        // Personne ne répondrait à un vrai dialogue.
        if (nativeUi) return;
        List<Object> got = new ArrayList<>();
        Dialogs.showMessage(
            null, DialogKind.WARNING, "Supprimer ?", null,
            List.of(new Dialogs.Answer("Supprimer", ButtonRole.DESTRUCTIVE), new Dialogs.Answer("Annuler", ButtonRole.CANCEL)), got::add);
        check(got.isEmpty());
        answerDialog(0, null);
        Dialogs.showTextPrompt(null, "Nom", null, "a.txt", "Créer", "Annuler", got::add);
        answerDialog(0, "b.txt");
        Dialogs.showTextPrompt(null, "Nom", null, "", "Créer", "Annuler", s -> got.add(s == null ? "renoncé" : s));
        answerDialog(1, null);
        check(got.equals(List.of(0, "b.txt", "renoncé")));
        fails(InvalidArgumentException.class, () -> Dialogs.showMessage(null, DialogKind.INFO, "x", null, List.of(), i -> {}));
        List<Path> files = List.of(Path.of("/tmp/a.png"), Path.of("/tmp/é.jpg"));
        Dialogs.showFileDialog(null, FileDialogMode.OPEN_MANY, "Ouvrir", Path.of("/tmp"), null, Map.of("Images", "png;jpg"), got::add);
        answerFiles(files);
        check(got.get(3).equals(files));
        app.setClipboardText("copié");
        app.requestClipboardText(got::add);
        check(got.size() == 4);
        settle(app);
        check(got.get(4).equals("copié"));
        Connection c = app.onAppearanceChanged(got::add);
        app.setColorScheme(ColorScheme.DARK);
        settle(app);
        check(got.get(5).equals(true) && app.isDark());
        c.disconnect();
        app.setColorScheme(ColorScheme.SYSTEM);
    }

    static void dialogs(Application app) {
        Window w = new Window("Dialogues");
        w.show();
        Dialog d = new Dialog(w, "Réglages", new Label("contenu"));
        List<Object> seen = new ArrayList<>();
        d.onAction(seen::add);
        d.onClosed(() -> seen.add("fermé"));
        d.addButton("ok", "Valider", ButtonRole.DEFAULT);
        d.show();
        then(() -> {
            action(d, "ok");
            closeByUser(d);
            check(seen.equals(List.of("ok", "fermé")) && d.isAlive());
            d.show();
            closeByUser(d);
            then(() -> {
                check(seen.size() == 3);
                w.close();
            });
        });
    }

    interface Scenario {
        void run(Application app) throws Exception;
    }

    /** Un widget écrit par le programme, dessiné. */
    static final class Gauge extends Canvas {
        int value;

        Gauge(int value) {
            this.value = value;
            onKeyPressed(key -> set(this.value + (key.equals("Right") ? 1 : key.equals("Left") ? -1 : 0)));
            onPointerDown(e -> set((int) (e.x * 10 / getSize().width)));
            update();
        }

        void set(int value) {
            this.value = value;
            update();
        }

        @Override
        protected Size measure(int width) {
            return new Size(100, 20);
        }

        @Override
        protected void paint(Drawing d, int width, int height) {
            d.rect(0, 0, width, height, 0).paint(new Color(224, 224, 224));
            d.rect(0, 0, width * value / 10.0, height, 0).paint(new Color(53, 132, 228));
            d.text(width / 2.0, height / 2.0, value * 10 + " %", 12, true, new Color(0, 0, 0), Align.CENTER, Align.CENTER);
        }
    }

    /** Un composant fait d'autres widgets. */
    static final class Setting extends Component {
        final Switch toggle;

        Setting(String title) {
            this(new Label(title), new Switch());
        }

        private Setting(Label label, Switch toggle) {
            super(new Row(label, toggle));
            this.toggle = toggle;
        }
    }

    static void components(Application app) throws Exception {
        Gauge gauge = new Gauge(4);
        HeadlessApplication.resize(gauge, 100, 20);
        check(HeadlessApplication.drawing(gauge).equals(
                "path M 0 0 L 100 0 L 100 20 L 0 20 Z fill #e0e0e0ff\n"
                        + "path M 0 0 L 40 0 L 40 20 L 0 20 Z fill #3584e4ff\n"
                        + "text 50 10 \"40 %\" 12 Bold #000000ff Center Middle\n"));
        HeadlessApplication.key(gauge, "Right");
        check(gauge.value == 5);
        List<String> seen = new ArrayList<>();
        gauge.onPointerMoved(e -> seen.add(e.x + " " + e.y + " " + e.button + " " + e.clicks));
        gauge.onPointerUp(e -> seen.add(e.button + " " + e.clicks));
        HeadlessApplication.pointerDown(gauge, 75, 10);
        HeadlessApplication.pointerMove(gauge, 80, 11);
        HeadlessApplication.pointerUp(gauge, 80, 11);
        check(gauge.value == 7 && seen.equals(List.of("80.0 11.0 NONE 0", "PRIMARY 1")));

        Canvas refused = new Canvas() {
            @Override
            protected void paint(Drawing d, int width, int height) {
                fails(InvalidStateException.class, () -> d.lineTo(1, 1));
                fails(InvalidStateException.class, d::popClip);
                fails(InvalidArgumentException.class, () -> d.circle(0, 0, -1));
                fails(InvalidArgumentException.class, () -> d.moveTo(Double.NaN, 0));
                throw new ArithmeticException("dans paint");
            }
        };
        if (!nativeUi) fails(ArithmeticException.class, () -> HeadlessApplication.resize(refused, 10, 10));
        refused.destroy();

        Setting setting = new Setting("Son");
        List<Boolean> changes = new ArrayList<>();
        setting.toggle.onToggled(changes::add);
        HeadlessApplication.toggle(setting.toggle, true);
        check(changes.equals(List.of(true)));
        Window w = new Window("Jauge");
        w.setChild(new Column(gauge, setting));
        w.show();
        // Placée : Java peut l'oublier, elle continue.
        WeakReference<Gauge> kept = new WeakReference<>(gauge);
        then(() -> {
            System.gc();
            Gauge g = kept.get();
            check(g != null && HeadlessApplication.drawing(g).contains("\"70 %\"") && (!nativeUi || g.getSize().width >= 100));
            w.close();
            check(!g.isAlive());
        });
    }

    static final Map<String, Scenario> SCENARIOS = new java.util.LinkedHashMap<>();

    static {
        SCENARIOS.put("fenetres", Conformite::windows);
        SCENARIOS.put("fermeture", Conformite::closing);
        SCENARIOS.put("widgets", Conformite::widgets);
        SCENARIOS.put("evenements", Conformite::events);
        SCENARIOS.put("commandes", Conformite::actions);
        SCENARIOS.put("erreurs", Conformite::errors);
        SCENARIOS.put("propriete", Conformite::ownership);
        SCENARIOS.put("rappels", Conformite::callbacks);
        SCENARIOS.put("threads", Conformite::threads);
        SCENARIOS.put("services", Conformite::services);
        SCENARIOS.put("dialogues", Conformite::dialogs);
        SCENARIOS.put("composants", Conformite::components);
    }

    static int before;

    static void report() {
        System.out.println((failures == before ? "ok " : "ÉCHEC ") + scenario);
    }

    static void attempt(Action action) {
        try {
            action.run();
        } catch (Exception e) {
            failures++;
            e.printStackTrace(System.out);
        }
    }

    /** Une étape ; faux quand il n'y en a plus. */
    static boolean step(Application app, Deque<String> names) {
        if (!next.isEmpty()) {
            if (next.peek().ready()) attempt(next.poll().run);
            return true;
        }
        if (names.size() < SCENARIOS.size()) report();
        if (names.isEmpty()) return false;
        scenario = names.poll();
        before = failures;
        attempt(() -> SCENARIOS.get(scenario).run(app));
        return true;
    }

    public static void main(String[] args) throws Exception {
        nativeUi = args.length > 0 && args[0].equals("natif");
        System.setOut(new java.io.PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), true, "UTF-8"));
        // Bloqué : dire où, et finir.
        Thread watchdog = new Thread(() -> {
            try {
                Thread.sleep(90_000);
            } catch (InterruptedException e) {
                return;
            }
            Thread.getAllStackTraces().forEach((t, s) -> System.out.println(t + " " + java.util.Arrays.toString(s)));
            Runtime.getRuntime().halt(3);
        });
        watchdog.setDaemon(true);
        watchdog.start();

        scenario = "sans-application";
        beforeApplication();
        report();
        for (int round = 0; round < (nativeUi ? 1 : 2); round++) {
            Application app = nativeUi ? new Application("ax.ibr.nativeui.conformite") : new HeadlessApplication();
            app.setQuitOnLastWindow(false);
            Label survivor = new Label("survivant");
            Deque<String> names = new ArrayDeque<>(SCENARIOS.keySet());
            AtomicInteger late = new AtomicInteger();
            if (nativeUi) {
                Action[] closed = new Action[1];
                ax.ibr.nativeui.Timer t = new ax.ibr.nativeui.Timer(100);
                t.onTimeout(() -> {
                    if (step(app, names)) return;
                    t.stop();
                    closed[0] = lastWindow(app);
                });
                t.start();
                app.run();
                check(closed[0] != null);
                if (closed[0] != null) closed[0].run();
                fails(InvalidStateException.class, app::run);
            } else {
                while (step(app, names)) settle(app);
                Dialogs.showMessage(null, DialogKind.INFO, "x", null, List.of(new Dialogs.Answer("OK", ButtonRole.DEFAULT)), i -> late.incrementAndGet());
                new ax.ibr.nativeui.Timer(1, late::incrementAndGet).start();
            }
            scenario = "arret";
            before = failures;
            Application.post(late::incrementAndGet);
            app.close();
            app.close();
            check(late.get() == 0 && !survivor.isAlive() && !Application.isUiThread());
            fails(InvalidStateException.class, () -> survivor.setText("x"));
            report();
        }
        System.out.println(failures > 0 ? failures + " vérification(s) en échec" : "Conforme.");
        System.exit(failures > 0 ? 1 : 0);
    }
}

// Conformité de la liaison C# : les scénarios de docs/ffi/conformite.md. Sans argument,
// sans affichage ; avec « natif », sur l'interface réelle du système. `NATIVEUI_LIBRARY` :
// la bibliothèque à essayer.

using System.Runtime.CompilerServices;
using NativeUI;
using NativeUI.Testing;
using static NativeUI.Testing.HeadlessApplication;

internal static class Program
{
    private static bool s_native;
    private static int s_failures;
    private static int s_before;
    private static string s_scenario = "";

    private static readonly Queue<(Action Run, Func<bool> Ready)> s_next = new();

    /// <summary>
    /// La suite d'un scénario, une fois que la boucle a tourné un instant et que la condition est vraie.
    /// Une machine chargée peut être lente : après dix secondes, la suite a lieu quand même, et ses
    /// vérifications échouent.
    /// </summary>
    private static void Then(Action f, Func<bool>? ready = null) => s_next.Enqueue((f, Within(ready)));

    private static Func<bool> Within(Func<bool>? ready)
    {
        var elapsed = System.Diagnostics.Stopwatch.StartNew();
        return () => ready is null || ready() || elapsed.Elapsed.TotalSeconds > 10;
    }

    private static void Check(bool ok, [CallerLineNumber] int line = 0)
    {
        if (ok) return;
        s_failures++;
        Console.WriteLine($"  ÉCHEC {s_scenario}:{line}");
    }

    private static void Fails<T>(Action action, [CallerLineNumber] int line = 0) where T : Exception
    {
        Exception? got = null;
        try
        {
            action();
        }
        catch (T e) when (e.Message.Length > 0)
        {
            return;
        }
        catch (Exception e)
        {
            got = e;
        }
        s_failures++;
        Console.WriteLine($"  ÉCHEC {s_scenario}:{line} : {typeof(T).Name} attendue, reçu : {got}");
    }

    /// <summary>Laisse tourner la boucle un instant, et jusqu'à ce que la condition soit vraie. Sans affichage seulement : celle du système ne tourne qu'une fois.</summary>
    private static void Settle(Application app, Func<bool>? ready = null)
    {
        Func<bool> done = Within(ready);
        using var t = new UiTimer(TimeSpan.FromMilliseconds(50));
        t.Tick += () =>
        {
            if (done()) app.Quit();
        };
        t.Start();
        app.Run();
    }

    private static void Collect()
    {
        for (int i = 0; i < 3; i++)
        {
            GC.Collect();
            GC.WaitForPendingFinalizers();
        }
    }

    private static void BeforeApplication()
    {
        Check(Application.Version.Length >= 5);
        Check(!Application.IsUiThread && Application.Current is null);
        Fails<InvalidOperationException>(() => new Label("x"));
        Check(!Application.Post(() => Check(false)));
    }

    private static void Windows(Application app)
    {
        int gone = 0, childGone = 0;
        var label = new Label("contenu");
        var w = new Window("Fenêtre") { Size = (480, 320), Child = label };
        w.Destroyed += () => gone++;
        label.Destroyed += () => childGone++;
        Fails<ArgumentException>(() => w.Size = (0, 320));
        w.Show();
        Then(() =>
        {
            Check(w.IsAlive);
            w.Close();
            w.Close();
            w.Dispose();
            Check(gone == 1 && childGone == 1);
            Fails<ObjectDisposedException>(() => w.Title = "x");
            Fails<ObjectDisposedException>(() => label.Text = "x");
            Check(label.ToString().Contains("détruit"));
        });
    }

    private static void Closing(Application app)
    {
        int asked = 0;
        var w = new Window("Fermeture") { ConfirmClose = true };
        w.CloseRequested += () => asked++;
        CloseByUser(w);
        Check(asked == 1 && w.IsAlive);
        w.ConfirmClose = false;
        CloseByUser(w);
        Check(asked == 2 && !w.IsAlive);
        // Avec le système, c'est ainsi que finit le programme : voir `Main`.
        if (s_native) return;
        Action closed = LastWindow(app);
        app.Run();
        closed();
    }

    /// <summary>La dernière fenêtre fermée arrête la boucle. Rend ce qui le vérifie ensuite.</summary>
    private static Action LastWindow(Application app)
    {
        app.QuitOnLastWindow = true;
        var last = new Window("Dernière");
        last.Show();
        var t = new UiTimer(TimeSpan.FromMilliseconds(20));
        t.Tick += last.Close;
        t.Start();
        return () =>
        {
            Check(!last.IsAlive);
            t.Stop();
            app.QuitOnLastWindow = false;
        };
    }

    private static void Widgets(Application app)
    {
        var label = new Label("a") { Style = TextStyle.Title, Margins = 4, Tooltip = "aide", Text = "héhé 🎉" };
        label.Margins = new Margins(1, 2, 3, 4);
        Check(label.Text == "héhé 🎉");
        Fails<ArgumentException>(() => label.Text = "a\0b");
        Fails<ArgumentNullException>(() => label.Text = null!);
        Check(label.Text == "héhé 🎉");
        var button = new Button("Enregistrer") { Icon = "save", Style = ButtonStyle.Accent };
        Fails<ArgumentException>(() => button.Icon = "icône-inconnue");

        var line = new LineEdit { Text = "abc", Placeholder = "ici" };
        var text = new TextEdit(code: true) { Text = "a\nb" };
        Check(line.Text == "abc" && text.Text == "a\nb");
        var box = new CheckBox("Option", true);
        Check(box.Checked);
        box.Checked = false;
        Check(!box.Checked);
        var slider = new Slider(0, 10, 1) { Value = 4 };
        Check(slider.Value == 4);
        Fails<ArgumentException>(() => new Slider(10, 0, 1));

        var choice = new Choice("un", "deux", "trois");
        Check(choice.SelectedIndex == -1);
        choice.SelectedIndex = 2;
        Check(choice.SelectedIndex == 2);
        Fails<ArgumentException>(() => choice.SelectedIndex = 3);
        choice.Items = ["seul"];

        var list = new ListView("un", "deux", "trois");
        list.Insert(1, new ListItem("un et demi", "sous-titre", "folder"));
        list.Add("quatre", icon: "save");
        list.RemoveAt(0);
        Check(list.Count == 4);
        Fails<ArgumentException>(() => list.RemoveAt(2, 5));
        list.SelectedIndex = 2;
        Check(list.SelectedIndex == 2);
        list.SelectedIndex = -1;
        Check(list.SelectedIndex == -1);
        list.Clear();
        Check(list.Count == 0);

        var leap = new DateOnly(2028, 2, 29);
        var date = new DatePicker { Date = leap };
        Check(date.Date == leap);
        date.Date = null;
        Check(date.Date is null);

        new Image().SetRgba(2, 1, [255, 0, 0, 255, 0, 255, 0, 255]);
        Fails<ArgumentException>(() => new Image().SetRgba(2, 2, new byte[3]));
        label.Foreground = new Color(200, 0, 0);
        label.Foreground = null;
        label.Alignment = (Align.Center, Align.Start);
        label.InlineStyle = "margin: 4";
        Fails<ArgumentException>(() => label.InlineStyle = "margin 4 {");
        label.AccessibleName = "Titre";
        app.SetStyleSheet("essai", "label { margin: 2; }");
        app.RemoveStyleSheet("essai");
    }

    private static void Events(Application app)
    {
        int clicks = 0;
        var button = new Button("Clic");
        Action count = () => clicks++;
        button.Clicked += count;
        Click(button);
        Click(button);
        Check(clicks == 2);
        button.Clicked -= count;
        button.Clicked -= count;
        Click(button);
        Check(clicks == 2);

        var seen = new List<object>();
        var line = new LineEdit();
        line.TextChanged += seen.Add;
        line.Activated += () => seen.Add("entrée");
        line.Text = "programme";
        Check(seen.Count == 0);
        Type(line, "été");
        Activate(line);
        Check(seen.SequenceEqual(["été", "entrée"]) && line.Text == "été");
        seen.Clear();
        var toggle = new Switch();
        var field = new NumberField(0, 5, 0.5);
        var choice = new Choice(ChoiceKind.Segmented, "a", "b");
        var card = new Card(new Label("carte"));
        toggle.Toggled += v => seen.Add(v);
        field.ValueChanged += v => seen.Add(v);
        choice.SelectionChanged += v => seen.Add(v);
        card.Clicked += () => seen.Add("carte");
        Toggle(toggle, true);
        SetValue(field, 2.5);
        Select(choice, 1);
        Click(card);
        Check(seen.SequenceEqual([true, 2.5, 1, "carte"]));
    }

    private static void Actions(Application app)
    {
        List<string> seen = [], pages = [], picked = [];
        Menu file = new Menu("Fichier")
            .Add("file.save", "Enregistrer", "save", "Primary+S")
            .AddSeparator()
            .Add(new Menu("Récents").Add("recent.1", "notes.txt"));
        var w = new Window("Commandes");
        w.ActionInvoked += seen.Add;
        w.PageChanged += pages.Add;
        w.AddAction("add", "Ajouter", "add");
        InvokeAction(w, "add");
        Fails<ArgumentException>(() => file.Add("x", "X", shortcut: "Primary+Rien"));
        file.SetEnabled("recent.1", false);
        Fails<ArgumentException>(() => file.SetEnabled("absent", false));
        w.MenuBar = [file];
        InvokeAction(w, "file.save");
        Check(seen.SequenceEqual(["add", "file.save"]));
        var one = new Label("1");
        w.AddPage("one", "Première", one, "home");
        w.AddPage("two", "Seconde", new Label("2"));
        Check(w.CurrentPage == "one");
        w.CurrentPage = "two";
        Check(pages.SequenceEqual(["one", "two"]));
        Fails<ArgumentException>(() => w.CurrentPage = "trois");
        Fails<InvalidOperationException>(() => w.Child = one);
        Fails<InvalidOperationException>(one.Dispose);
        var label = new Label("menu") { ContextMenu = file };
        label.ActionInvoked += picked.Add;
        InvokeAction(label, "file.save");
        Check(picked.SequenceEqual(["file.save"]));
        w.Close();
        Check(!one.IsAlive);
    }

    private static void Errors(Application app)
    {
        var label = new Label("x");
        Fails<ArgumentException>(() => label.InlineStyle = "}");
        Fails<InvalidOperationException>(() => new HeadlessApplication());
        try
        {
            Panic();
            Check(false);
        }
        catch (NativeUIException e)
        {
            Check(e.Code == 12);
        }
        label.Text = "encore là";
        Check(app.Platform == Platform.Headless != s_native);
        if (s_native) return;
        Check(app.Supports(Capability.Notifications) == Support.Unsupported);
        Fails<PlatformNotSupportedException>(() => app.Notify("a", "b"));
    }

    private static void Ownership(Application app)
    {
        Label b = new("b"), kept = new("gardé");
        var row = new Row();
        var column = new Column(new Label("a"), row) { Spacing = 4 };
        column.Insert(0, b);
        Check(column.Count == 3);
        Fails<ArgumentException>(() => row.Add(column));
        // Oublié de .NET mais placé, un widget reste ; retiré, il disparaît.
        bool placedGone = false, lostGone = false;
        WeakReference placed = Forgotten(row, () => placedGone = true), lost = Forgotten(null, () => lostGone = true);
        Collect();
        Check(!placed.IsAlive && !lost.IsAlive);
        var w = new Window("Parent") { Child = kept };
        w.Child = column;
        Check(kept.IsAlive);
        w.Show();
        var page = new Label("1");
        var tabs = new Tabs();
        tabs.Add(page, "Un");
        tabs.Add(new Label("2"), "Deux", "document", closable: true);
        var stack = new Stack(page);
        Check(tabs.Count == 1 && stack.SelectedIndex == 0);
        tabs.RemoveAt(0);
        Check(tabs.Count == 0 && tabs.SelectedIndex == -1);
        Then(() =>
        {
            // Le ramasse-miettes a rendu les deux entre-temps.
            Check(!placedGone && lostGone);
            row.Clear();
            Check(placedGone);
            w.Dispose();
            Check(!column.IsAlive && !b.IsAlive && kept.IsAlive);
        });
    }

    // Hors de l'appelant, dont les variables tiendraient l'objet.
    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference Forgotten(Row? parent, Action gone)
    {
        var label = new Label("oublié");
        label.Destroyed += gone;
        parent?.Add(label);
        return new WeakReference(label);
    }

    private static async void Throws()
    {
        await Task.Yield();
        throw new ArithmeticException("dans une fonction async");
    }

    private static void Callbacks(Application app)
    {
        // Détruire l'objet, puis sa fenêtre, pendant le rappel.
        var seen = new List<bool>();
        var self = new Button("x");
        self.Clicked += () =>
        {
            self.Dispose();
            seen.Add(self.IsAlive);
        };
        self.Clicked += () => seen.Add(true);
        Click(self);
        Check(seen.SequenceEqual([false]));
        var w = new Window("x");
        var closer = new Button("Fermer");
        closer.Clicked += w.Close;
        w.Child = closer;
        Click(closer);
        Check(!w.IsAlive && !closer.IsAlive);

        var button = new Button("x");
        int once = 0;
        void Once()
        {
            once++;
            button.Clicked -= Once;
        }
        button.Clicked += Once;
        Click(button);
        Click(button);
        Check(once == 1);

        // Une exception ne traverse pas la bibliothèque.
        button.Clicked += () => throw new ArithmeticException("dans un rappel");
        var errors = new List<Exception>();
        app.UnhandledException += errors.Add;
        Click(button);
        Throws();
        Then(() =>
        {
            Check(errors.Count == 2 && errors.All(e => e is ArithmeticException));
            app.UnhandledException -= errors.Add;
            // Elle arrêterait la boucle du système, qui tourne déjà.
            if (s_native) return;
            Fails<ArithmeticException>(() => Click(button));
            Application.Post(() => throw new ArithmeticException("dans la boucle"));
            Fails<ArithmeticException>(app.Run);
        }, () => errors.Count >= 2);

        // Oublié, un minuteur en marche continue.
        int beats = 0;
        var t = new UiTimer(TimeSpan.FromMilliseconds(1));
        t.Tick += () => beats++;
        t.Start();
        Then(() =>
        {
            Check(beats >= 2);
            t.Stop();
        }, () => beats >= 2);
    }

    private static void Threads(Application app)
    {
        var label = new Label("fil");
        var order = new List<int>();
        bool refused = false;
        var other = new Thread(() =>
        {
            try
            {
                label.Text = "x";
            }
            catch (InvalidOperationException)
            {
                refused = true;
            }
            for (int i = 0; i < 500; i++)
            {
                int n = i;
                Application.Post(() => order.Add(n));
            }
        });
        other.Start();
        other.Join();
        Check(refused && order.Count == 0);
        // Un calcul ailleurs, son résultat dans l'interface.
        async Task Compute()
        {
            string result = await Task.Run(() => Application.IsUiThread ? "non" : "calculé");
            await Task.Delay(1);
            label.Text = result;
        }
        Task done = Compute();
        Then(() =>
        {
            Check(order.SequenceEqual(Enumerable.Range(0, 500)));
            Check(done.IsCompletedSuccessfully && label.Text == "calculé");
            // Un post réveille une boucle endormie.
            bool woken = false;
            new Thread(() => Application.Post(() =>
            {
                woken = true;
                if (!s_native) app.Quit();
            })).Start();
            if (!s_native) app.Run();
            Then(() => Check(woken), () => woken);
        }, () => done.IsCompleted && order.Count >= 500);
    }

    private static void Services(Application app)
    {
        // Personne ne répondrait à un vrai dialogue.
        if (s_native) return;
        var got = new List<object?>();
        string[] files = ["/tmp/a.png", "/tmp/é.jpg"];
        async Task Ask()
        {
            got.Add(await Dialogs.ShowMessageAsync(
                null, DialogKind.Warning, "Supprimer ?", null, new("Supprimer", ButtonRole.Destructive), new("Annuler", ButtonRole.Cancel)));
            got.Add(await Dialogs.PromptTextAsync(null, "Nom", "Créer", "Annuler", initialText: "a.txt"));
            got.Add(await Dialogs.PromptTextAsync(null, "Nom", "Créer", "Annuler"));
            got.Add(string.Join('|', await Dialogs.ChooseFilesAsync(null, FileDialogMode.OpenMany, "Ouvrir", "/tmp", null, ("Images", "png;jpg"))));
            app.SetClipboardText("copié");
            got.Add(await app.GetClipboardTextAsync());
        }
        Task asking = Ask();
        Check(got.Count == 0);
        AnswerDialog(0);
        Settle(app, () => got.Count == 1);
        AnswerDialog(0, "b.txt");
        Settle(app, () => got.Count == 2);
        AnswerDialog(1);
        Settle(app, () => got.Count == 3);
        AnswerFiles(files);
        Settle(app, () => asking.IsCompleted);
        Check(asking.IsCompletedSuccessfully && got.SequenceEqual([0, "b.txt", null, string.Join('|', files), "copié"]));
        Fails<ArgumentException>(() => Dialogs.ShowMessageAsync(null, DialogKind.Info, "a\0b"));
        bool dark = false;
        app.AppearanceChanged += v => dark = v;
        app.ColorScheme = ColorScheme.Dark;
        Settle(app, () => dark);
        Check(dark && app.IsDark);
        app.ColorScheme = ColorScheme.System;
    }

    private static void DialogWindows(Application app)
    {
        var seen = new List<string>();
        var w = new Window("Dialogues");
        w.Show();
        var d = new Dialog(w, "Réglages", new Label("contenu"));
        d.ActionInvoked += seen.Add;
        d.Closed += () => seen.Add("fermé");
        d.AddButton("ok", "Valider", ButtonRole.Default);
        d.Show();
        Then(() =>
        {
            InvokeAction(d, "ok");
            CloseByUser(d);
            Check(seen.SequenceEqual(["ok", "fermé"]) && d.IsAlive);
            d.Show();
            CloseByUser(d);
            Then(() =>
            {
                Check(seen.Count == 3);
                w.Close();
            });
        });
    }

    /// <summary>Un widget écrit par le programme, dessiné.</summary>
    private sealed class Gauge : Canvas
    {
        private int _value;

        internal Gauge(int value)
        {
            _value = value;
            KeyPressed += key => Value += key switch { "Right" => 1, "Left" => -1, _ => 0 };
            PointerDown += e => Value = (int)(e.X * 10 / Size.Width);
            Update();
        }

        internal int Value
        {
            get => _value;
            set
            {
                _value = value;
                Update();
            }
        }

        protected override (int Width, int Height)? Measure(int width) => (100, 20);

        protected override void Paint(Drawing drawing, int width, int height)
        {
            drawing.Rect(0, 0, width, height).Paint(new Color(224, 224, 224));
            drawing.Rect(0, 0, width * Value / 10.0, height).Paint(new Color(53, 132, 228));
            drawing.Text(width / 2.0, height / 2.0, $"{Value * 10} %", 12, new Color(0, 0, 0), true, Align.Center);
        }
    }

    private sealed class Refused : Canvas
    {
        protected override void Paint(Drawing drawing, int width, int height)
        {
            Fails<InvalidOperationException>(() => drawing.LineTo(1, 1));
            Fails<InvalidOperationException>(() => drawing.PopClip());
            Fails<ArgumentException>(() => drawing.Circle(0, 0, -1));
            Fails<ArgumentException>(() => drawing.MoveTo(double.NaN, 0));
            drawing.MoveTo(0, 0).LineTo(3, 4).Paint(new Color(1, 2, 3), new Color(4, 5, 6), 2);
            if (width == 11) throw new ArithmeticException("dans Paint");
        }
    }

    /// <summary>Un composant fait d'autres widgets.</summary>
    private sealed class Setting : Component
    {
        internal Setting(string title) : this(title, new Switch()) { }

        private Setting(string title, Switch toggle) : base(new Row(new Label(title), toggle)) => Toggle = toggle;

        internal Switch Toggle { get; }
    }

    private static void Components(Application app)
    {
        var w = new Window("Jauge");
        WeakReference kept = Place(w);
        Then(() =>
        {
            Collect();
            CheckPlaced(kept, w);
            Collect();
            Check(!kept.IsAlive);
        });
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference Place(Window w)
    {
        var gauge = new Gauge(4);
        Resize(gauge, 100, 20);
        Check(Drawing(gauge) == "path M 0 0 L 100 0 L 100 20 L 0 20 Z fill #e0e0e0ff\n"
            + "path M 0 0 L 40 0 L 40 20 L 0 20 Z fill #3584e4ff\n"
            + "text 50 10 \"40 %\" 12 Bold #000000ff Center Middle\n");
        Key(gauge, "Right");
        Check(gauge.Value == 5);
        var seen = new List<PointerEvent>();
        gauge.PointerMoved += seen.Add;
        gauge.PointerUp += seen.Add;
        PointerDown(gauge, 75, 10);
        PointerMove(gauge, 80, 11);
        PointerUp(gauge, 80, 11);
        Check(gauge.Value == 7 && seen.SequenceEqual([new(80, 11, PointerButton.None, 0), new(80, 11, PointerButton.Primary, 1)]));

        var refused = new Refused();
        Resize(refused, 10, 10);
        Check(Drawing(refused) == "path M 0 0 L 3 4 fill #010203ff stroke #040506ff 2\n");
        if (!s_native) Fails<ArithmeticException>(() => Resize(refused, 11, 10));
        refused.Dispose();

        var setting = new Setting("Son");
        var changes = new List<bool>();
        setting.Toggle.Toggled += changes.Add;
        Toggle(setting.Toggle, true);
        Check(changes.SequenceEqual([true]));
        w.Child = new Column(gauge, setting);
        w.Show();
        return new WeakReference(gauge);
    }

    /// <summary>Placée, le programme peut l'oublier : elle continue.</summary>
    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void CheckPlaced(WeakReference kept, Window w)
    {
        var gauge = kept.Target as Gauge;
        Check(gauge is not null && Drawing(gauge).Contains("\"70 %\"") && gauge.Size.Width >= 100);
        w.Close();
        Check(gauge?.IsAlive == false);
    }

    private static readonly (string Name, Action<Application> Run)[] s_scenarios =
    [
        ("fenetres", Windows),
        ("fermeture", Closing),
        ("widgets", Widgets),
        ("evenements", Events),
        ("commandes", Actions),
        ("erreurs", Errors),
        ("propriete", Ownership),
        ("rappels", Callbacks),
        ("threads", Threads),
        ("services", Services),
        ("dialogues", DialogWindows),
        ("composants", Components),
    ];

    private static void Report() => Console.WriteLine((s_failures == s_before ? "ok " : "ÉCHEC ") + s_scenario);

    private static void Attempt(Action action)
    {
        try
        {
            action();
        }
        catch (Exception e)
        {
            s_failures++;
            Console.WriteLine(e);
        }
    }

    /// <summary>Une étape ; faux quand il n'y en a plus.</summary>
    private static bool Step(Application app, ref int position)
    {
        if (s_next.TryPeek(out var next))
        {
            if (next.Ready()) Attempt(s_next.Dequeue().Run);
            return true;
        }
        if (position > 0) Report();
        if (position == s_scenarios.Length) return false;
        (s_scenario, Action<Application> run) = s_scenarios[position++];
        s_before = s_failures;
        Attempt(() => run(app));
        return true;
    }

    // Une réponse et un appel en attente à l'arrêt n'ont pas lieu.
    private static async Task Pending(Action late)
    {
        await Dialogs.ShowMessageAsync(null, DialogKind.Info, "x").ConfigureAwait(false);
        late();
    }

    [STAThread]
    private static int Main(string[] args)
    {
        s_native = args is ["natif"];
        Console.OutputEncoding = System.Text.Encoding.UTF8;
        if (Environment.GetEnvironmentVariable("NATIVEUI_LIBRARY") is { Length: > 0 } library) AppContext.SetData("NativeUI.Library", library);
        // Bloqué : dire où, et finir.
        new Thread(() =>
        {
            Thread.Sleep(90_000);
            Console.WriteLine($"  BLOQUÉ dans {s_scenario}");
            Environment.Exit(3);
        }) { IsBackground = true }.Start();

        s_scenario = "sans-application";
        BeforeApplication();
        Report();
        for (int round = 0; round < (s_native ? 1 : 2); round++)
        {
            Application app = s_native ? new Application("ax.ibr.nativeui.conformite") : new HeadlessApplication();
            app.QuitOnLastWindow = false;
            var survivor = new Label("survivant");
            int position = 0, late = 0;
            Task? pending = null;
            if (s_native)
            {
                Action? closed = null;
                var t = new UiTimer(TimeSpan.FromMilliseconds(100));
                t.Tick += () =>
                {
                    if (Step(app, ref position)) return;
                    t.Stop();
                    closed = LastWindow(app);
                };
                t.Start();
                app.Run();
                Check(closed is not null);
                closed?.Invoke();
                Fails<InvalidOperationException>(app.Run);
            }
            else
            {
                while (Step(app, ref position)) Settle(app);
                pending = Pending(() => late++);
                var t = new UiTimer(TimeSpan.FromMilliseconds(1));
                t.Tick += () => late++;
                t.Start();
            }
            s_scenario = "arret";
            s_before = s_failures;
            Application.Post(() => late++);
            app.Dispose();
            app.Dispose();
            Check(late == 0 && !survivor.IsAlive && !Application.IsUiThread && Application.Current is null);
            Check(pending is null || SpinWait.SpinUntil(() => pending.IsCanceled, 5000));
            Fails<InvalidOperationException>(() => survivor.Text = "x");
            survivor.Dispose();
            Report();
        }
        Console.WriteLine(s_failures > 0 ? $"{s_failures} vérification(s) en échec" : "Conforme.");
        return s_failures > 0 ? 1 : 0;
    }
}

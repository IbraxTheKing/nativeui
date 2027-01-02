using NativeUI;
using NativeUI.Testing;

/// <summary>
/// Une application lancée par le système : ce qui change par rapport à un ordinateur, vérifié par
/// elle-même. Prend la place de ShoppingList.cs dans examples/mobile/csharp (tools/empaqueter_csharp_mobile.py).
/// « NATIVEUI_SORTIE=0 » dit que tout va bien.
/// </summary>
internal static class ShoppingList
{
    private static int s_launches;
    private static int s_failures;

    private static void Verify(bool ok, string what)
    {
        if (ok) return;
        s_failures++;
        Console.WriteLine($"ÉCHEC : {what}");
    }

    internal static void Start()
    {
        s_launches++;
        // Android rappelle cette fonction dans le même processus : rien ne reste de la fois d'avant.
        Verify(Application.Current is null, "l'application d'avant est finie");
        SynchronizationContext? before = SynchronizationContext.Current;
        using var app = new Application("ax.ibr.nativeui.essai");
        Verify(!app.IsRunning, "pas encore lancée");
        var label = new Label("…");
        var button = new Button("Appuyer");
        int clicks = 0, errors = 0;
        bool started = false, posted = false;
        button.Clicked += () =>
        {
            clicks++;
            throw new InvalidOperationException("dans un rappel");
        };
        app.UnhandledException += _ => errors++;
        app.Started += () => started = app.IsRunning;
        app.Closing += () => Console.WriteLine(label.IsAlive && SynchronizationContext.Current != before ? "fermeture" : "ÉCHEC : fermeture");
        new Window("C#") { Child = new Column(label, button) }.Show();
        Check();
        app.Run();
        Verify(app.IsRunning, "la boucle est au système");

        async void Check()
        {
            await Task.Delay(300);
            Verify(Application.IsUiThread, "await revient dans l'interface");
            Verify(started, "lancée");
            app.Dispose();
            Verify(Application.Current == app && label.IsAlive, "fermer est sans effet");
            HeadlessApplication.Click(button);
            Verify(clicks == 1 && errors == 1, "un clic, dont l'erreur va à UnhandledException");
            await Task.Run(() => Application.Post(() => posted = true));
            await Task.Delay(300);
            Verify(posted, "une fonction venue d'un autre thread");
            for (int i = 0; i < 3; i++) GC.Collect();
            label.Text = s_failures == 0 ? $"Conforme, lancement {s_launches}" : $"{s_failures} défauts";
            Console.WriteLine(label.Text);
            Console.WriteLine($"NATIVEUI_SORTIE={(s_failures == 0 ? 0 : 1)}");
            // Le simulateur attend la fin du programme.
            if (OperatingSystem.IsIOS()) Environment.Exit(s_failures == 0 ? 0 : 1);
        }
    }
}

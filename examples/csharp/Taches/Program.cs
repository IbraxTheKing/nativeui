using NativeUI;

/// <summary>Une application complète : des pages, une liste, un dialogue, une commande, et un calcul dans un autre thread.</summary>
internal sealed class Taches
{
    private readonly Window _window = new("Tâches") { Size = (760, 480) };
    private readonly LineEdit _entry = new() { Placeholder = "Nouvelle tâche", Expand = (true, false) };
    private readonly ListView _list = new("Lire la documentation", "Écrire une application") { AccessibleName = "Tâches", Expand = (true, true) };
    private readonly ProgressBar _progress = new();
    private readonly Button _start = new("Lancer le calcul") { Style = ButtonStyle.Accent };

    private Taches()
    {
        var add = new Button("Ajouter");
        add.Clicked += AddTask;
        _entry.Activated += AddTask;
        _start.Clicked += Compute;

        var text = new Label("Le calcul tourne dans un autre thread : la fenêtre reste vive.") { Wrap = true };
        _window.AddPage("tasks", "Tâches", Page(new Row(_entry, add) { Spacing = 8 }, _list), "check");
        _window.AddPage("work", "Calcul", Page(text, _progress, _start), "clock");
        _window.AddAction("clear", "Vider", "delete");
        _window.ActionInvoked += id =>
        {
            if (id == "clear") AskToClear();
        };
        _window.Show();
    }

    private static Column Page(params Widget[] children) => new(children) { Spacing = 12, Margins = 18 };

    private void AddTask()
    {
        if (_entry.Text != "")
        {
            _list.Add(_entry.Text, "Ajoutée à l'instant", "check");
            _entry.Text = "";
        }
        _entry.Focus();
    }

    private async void AskToClear()
    {
        int answer = await Dialogs.ShowMessageAsync(
            _window, DialogKind.Question, "Vider la liste ?", "Toutes les tâches seront retirées.",
            new("Vider", ButtonRole.Destructive), new("Annuler", ButtonRole.Cancel));
        if (answer != 0) return;
        _list.Clear();
        _window.Toast("Liste vidée", Tone.Success);
    }

    private async void Compute()
    {
        _start.Enabled = false;
        for (int i = 1; i <= 20; i++)
        {
            double value = await Task.Run(() => Work(i));
            // La fenêtre a pu se fermer entre-temps.
            if (!_window.IsAlive) return;
            _progress.Value = value;
        }
        _start.Enabled = true;
        _window.Toast("Calcul terminé", Tone.Success);
    }

    private static double Work(int step)
    {
        Thread.Sleep(60);
        return step / 20.0;
    }

    [STAThread]
    private static void Main()
    {
        using var app = new Application("org.exemple.taches");
        _ = new Taches();
        app.Run();
    }
}

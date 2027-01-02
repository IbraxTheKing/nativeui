using NativeUI;

/// <summary>Une liste de courses : la même source pour Android et iOS.</summary>
internal static class ShoppingList
{
    internal static void Start()
    {
        // `using` comme sur un ordinateur : sans effet ici, où le système garde l'application.
        using var app = new Application("ax.ibr.nativeui.courses");
        var count = new Label("Rien à acheter") { Style = TextStyle.Title };
        var field = new LineEdit { Placeholder = "Pain, tomates…" };
        var list = new ListView { Expand = (true, true) };
        var button = new Button("Ajouter") { Style = ButtonStyle.Accent };
        field.Activated += Add;
        button.Clicked += Add;

        new Window("Courses") { Child = new Column(count, field, button, list) { Spacing = 12, Margins = 16 } }.Show();
        app.Run();

        void Add()
        {
            if (field.Text.Length == 0) return;
            list.Add(field.Text);
            field.Text = "";
            count.Text = $"{list.Count} article{(list.Count > 1 ? "s" : "")}";
        }
    }
}

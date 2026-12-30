using NativeUI;

/// <summary>Une fenêtre, un bouton, un compteur.</summary>
internal static class Program
{
    // Windows demande [STAThread].
    [STAThread]
    private static void Main()
    {
        using var app = new Application("org.exemple.bonjour");
        int count = 0;
        var label = new Label("Bonjour depuis C# !") { Style = TextStyle.Title };
        var button = new Button("Appuyer") { Style = ButtonStyle.Accent };
        button.Clicked += () => label.Text = $"Appuyé {++count} fois";

        var window = new Window("Bonjour")
        {
            Size = (360, 200),
            Child = new Column(label, button) { Spacing = 12, Margins = 24 },
        };
        window.Show();
        app.Run();
    }
}

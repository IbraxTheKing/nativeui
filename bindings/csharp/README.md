# NativeUI pour .NET

Des interfaces natives depuis C# : WinUI 3 sous Windows, GTK 4 sous Linux, AppKit sous
macOS. .NET 8 ou plus récent.

```csharp
using NativeUI;

using var app = new Application("org.exemple.bonjour");
var button = new Button("Appuyer");
button.Clicked += () => button.Text = "Merci !";
new Window("Bonjour") { Child = button }.Show();
app.Run();
```

Guide : <https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/csharp.md>

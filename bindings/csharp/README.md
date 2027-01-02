# NativeUI pour .NET

Des interfaces natives depuis C# : WinUI 3 sous Windows, GTK 4 sous Linux, AppKit sous
macOS, et Android et iOS avec le paquet `ax.ibr.NativeUI.Android` ou `ax.ibr.NativeUI.iOS`.
.NET 8 ou plus récent ; .NET 10 pour un téléphone.

```csharp
using NativeUI;

using var app = new Application("org.exemple.bonjour");
var button = new Button("Appuyer");
button.Clicked += () => button.Text = "Merci !";
new Window("Bonjour") { Child = button }.Show();
app.Run();
```

Guide : <https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/csharp.md>

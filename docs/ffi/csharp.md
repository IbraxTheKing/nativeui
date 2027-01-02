# NativeUI en C#

Des classes .NET au-dessus de l'[interface C](contrat.md), par P/Invoke. .NET 8 ou plus
récent.

## Installer

Les paquets ne sont pas encore sur nuget.org. Une archive par système, à déclarer comme
source NuGet, est jointe aux releases, ou se fabrique avec
`tools/empaqueter_csharp.py <dossier>` :

```sh
dotnet nuget add source <dossier de l'archive> --name nativeui
dotnet add package ax.ibr.NativeUI --version <version>
dotnet add package ax.ibr.NativeUI.Runtime.linux-x64 --version <version>
```

Un paquet `Runtime` par système à livrer : `linux-x64`, `win-x64`, `osx-arm64`. L'espace de
noms est `NativeUI` ; le paquet porte un préfixe parce qu'un autre projet a déjà pris ce
nom sur nuget.org.

Restent à installer : sous Linux, GTK 4.14 et libadwaita 1.5 (Ubuntu 24.04 :
`libgtk-4-1 libadwaita-1-0`) ; sous Windows, le
[Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe).

Pour une autre bibliothèque native, dans le projet :

```xml
<RuntimeHostConfigurationOption Include="NativeUI.Library" Value="<chemin>" />
```

La compilation native (`PublishAot`) fonctionne.

## Première fenêtre

```csharp
using NativeUI;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using var app = new Application("org.exemple.bonjour");
        var label = new Label("Bonjour !");
        var button = new Button("Appuyer") { Style = ButtonStyle.Accent };
        button.Clicked += () => label.Text = "Merci !";
        new Window("Bonjour") { Child = new Column(label, button) { Spacing = 12 } }.Show();
        app.Run();
    }
}
```

**`Main` reste synchrone et porte `[STAThread]`** : Windows le demande, et macOS veut le
premier thread, qu'un `async Main` quitterait au premier `await`.

Exemple complet : [`Taches`](../../examples/csharp/Taches/Program.cs).

## Propriétés et événements

Les réglages sont des propriétés, à donner dans l'initialiseur. Une propriété sans lecture
est une valeur que NativeUI ne rend pas : seul ce que l'utilisateur peut changer se relit.

Les événements reçoivent directement leur valeur, sans `sender` ni `EventArgs` :
`slider.ValueChanged += v => …`. Un `sender` obligerait NativeUI à garder en mémoire chaque
objet écouté. `-=` se désabonne, comme d'habitude.

## Durée de vie

Un objet .NET tient son widget. Quand le programme l'oublie, le widget vit **tant que
quelque chose le tient** : son parent, l'écran, sa marche pour un minuteur. Il n'y a donc
rien à garder et rien à fermer ; un `SafeHandle` rend le reste.

`Dispose()` détruit tout de suite, **même à l'écran**. Il sert à l'application, et à
retirer un objet avant l'heure. Ne pas mettre `using` sur un widget qu'on vient de placer.

S'en servir après sa destruction lève `ObjectDisposedException` ; `IsAlive` le dit
d'avance. Un widget pris dans son propre rappel part avec son parent.

## Erreurs

Ce sont celles de .NET :

| Exception | Quand |
|---|---|
| `ArgumentException` | valeur refusée ; rien n'a changé |
| `ObjectDisposedException` | l'objet n'existe plus |
| `InvalidOperationException` | pas maintenant, ou hors du thread de l'interface |
| `PlatformNotSupportedException` | ce système ne sait pas le faire |
| `NativeUIException` | le système a refusé, ou défaut de NativeUI ; `Code` porte le [code](contrat.md#erreurs) |

Une exception qui sort d'un rappel arrête la boucle et **ressort de `app.Run()`**, qui ne
se relance pas. Pour la montrer et continuer :

```csharp
app.UnhandledException += e => window.Toast(e.Message, Tone.Error);
```

## Threads et `async`

Tout s'appelle depuis le thread qui a créé l'application, sauf `Application.Post`. Après un
`await`, le code revient de lui-même dans ce thread :

```csharp
button.Clicked += async () =>
{
    label.Text = await Task.Run(Load);
    int answer = await Dialogs.ShowMessageAsync(window, DialogKind.Info, "Terminé");
};
```

- `Dialogs` et `GetClipboardTextAsync` rendent des tâches. Celles qui attendent encore à la
  fermeture sont annulées.
- L'erreur d'une fonction `async void` suit le chemin de celles des rappels.
- Après la boucle, ce qui suit un `await` n'a plus lieu : l'interface n'existe plus.
- Ne pas bloquer le thread de l'interface avec `.Result` ou `.Wait()` : la suite de la tâche
  attend justement ce thread.

WPF et Windows Forms ont leur propre boucle et ne se mélangent pas avec NativeUI.

## Noms

Les noms sont ceux de l'interface C : `nui_label_set_text(label, …)` devient `label.Text`,
`NUI_EVENT_CLICKED` devient `Clicked`. Quelques-uns changent pour ne pas gêner .NET :
`ListView`, `UiTimer`, `ActionInvoked`, `Alignment`, et `SelectedIndex` (-1 : rien).

`tools/liaisons.py` écrit les imports et les énumérations depuis `nativeui.h`.

## Tester son application

`NativeUI.Testing.HeadlessApplication` est une application sans affichage, avec une vraie
boucle ; `Click`, `Type`, `AnswerDialog`… simulent l'utilisateur. Exemple :
[`Conformite`](../../bindings/csharp/Conformite/Program.cs).

## Mobile

Pas encore : ces classes servent au bureau. Le point d'entrée existe dans l'interface C
([mobile.md](mobile.md)) ; il reste à livrer les paquets NuGet pour Android et iOS.

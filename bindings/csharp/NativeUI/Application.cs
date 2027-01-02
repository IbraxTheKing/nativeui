using System.Runtime.CompilerServices;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;

namespace NativeUI;

/// <summary>
/// L'application : une seule à la fois, créée avant tout le reste, sur le thread qui fera tourner la
/// boucle. Sous macOS, c'est le thread principal ; sous Windows, <c>Main</c> porte <c>[STAThread]</c>.
/// </summary>
public class Application : IDisposable
{
    private static Application? s_current;

    private readonly ObjectHandle _handle;
    private readonly Subscriptions _events;
    private readonly SynchronizationContext? _previous;
    private Exception? _failure;
    /// <summary>Le système tient la boucle : elle tourne encore après <see cref="Run"/>.</summary>
    private bool _external;

    /// <summary>Crée l'application avec l'interface du système. <paramref name="id"/> : « org.exemple.bonjour ».</summary>
    public Application(string id) : this(Abi.ApplicationCreate(id)) { }

    private protected Application(ObjectHandle handle)
    {
        _handle = handle;
        _events = new Subscriptions(handle);
        s_current = this;
        // Ce qui suit un `await` revient ainsi dans l'interface.
        _previous = SynchronizationContext.Current;
        SynchronizationContext.SetSynchronizationContext(new UiSynchronizationContext());
    }

    /// <summary>L'application en cours, ou null.</summary>
    public static Application? Current => s_current;

    /// <summary>Version de NativeUI.</summary>
    public static string Version => Abi.Version();

    /// <summary>Vrai sur le thread de l'interface.</summary>
    public static bool IsUiThread => Abi.IsUiThread();

    /// <summary>
    /// Exécute une fonction dans le thread de l'interface, sans l'attendre. <b>S'appelle de n'importe
    /// quel thread.</b> Faux si l'application n'existe pas ou plus.
    /// </summary>
    public static bool Post(Action function)
    {
        ArgumentNullException.ThrowIfNull(function);
        try
        {
            Abi.ApplicationPost(new Callback(_ => function()));
            return true;
        }
        catch (InvalidOperationException)
        {
            return false;
        }
    }

    /// <summary>
    /// Lance une application depuis <c>Main</c> : <paramref name="start"/> la crée, montre une fenêtre et
    /// appelle <see cref="Run"/>. Sur un ordinateur, l'appelle simplement. <b>Sous iOS, ne rend jamais la
    /// main</b> : le système appelle <paramref name="start"/> quand l'écran est prêt. Sous Android,
    /// l'activité s'en charge : voir <c>NativeUiActivity</c>, du paquet <c>ax.ibr.NativeUI.Android</c>.
    /// </summary>
    public static unsafe void Launch(Action start)
    {
        ArgumentNullException.ThrowIfNull(start);
        if (OperatingSystem.IsAndroid()) throw new PlatformNotSupportedException("Sous Android, l'activité lance l'application : hériter de NativeUiActivity.");
        if (OperatingSystem.IsIOS()) Abi.Launch(&Launched, GCHandle.ToIntPtr(GCHandle.Alloc(start)));
        else start();
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    private static void Launched(nint start)
    {
        try
        {
            ((Action)GCHandle.FromIntPtr(start).Target!)();
        }
        catch (Exception e)
        {
            Uncaught(e);
        }
    }

    /// <summary>Personne à qui rendre l'exception : elle arrête le programme.</summary>
    private static void Uncaught(Exception e) => Environment.FailFast($"NativeUI : {e}", e);

    /// <summary>
    /// Fait tourner la boucle jusqu'à <see cref="Quit"/> ou à la fermeture de la dernière fenêtre, une
    /// seule fois. Lève l'exception sortie d'un rappel. Sous Android et iOS, rend la main tout de suite :
    /// l'application vit jusqu'à ce que le système la termine.
    /// </summary>
    public void Run()
    {
        Rethrow();
        Abi.ApplicationRun(_handle);
        _external = IsRunning;
        // Le système détruira l'application lui-même, avec cet abonnement.
        if (_external) Abi.ObjectConnect(_handle, Abi.EventClosing, new Callback(static _ => { }, Ended));
        Rethrow();
    }

    /// <summary>Vrai pendant <see cref="Run"/> ; sous Android et iOS, tant que le système garde l'application.</summary>
    public bool IsRunning => s_current == this && Abi.ApplicationIsRunning(_handle);

    /// <summary>Arrête la boucle.</summary>
    public void Quit() => Abi.ApplicationQuit(_handle);

    /// <summary>
    /// Reçoit les exceptions sorties des rappels et des fonctions <c>async void</c>. Sans abonné, elles
    /// arrêtent la boucle et ressortent de <see cref="Run"/> ; sous Android et iOS, elles arrêtent le programme.
    /// </summary>
    public event Action<Exception>? UnhandledException;

    /// <summary>
    /// Détruit l'application et tout ce qu'elle contient. Sans effet la seconde fois, et sous Android et iOS
    /// après <see cref="Run"/>.
    /// </summary>
    public void Dispose()
    {
        if (s_current != this || (_external && IsRunning)) return;
        Abi.ObjectDestroy(_handle);
        Ended();
        GC.SuppressFinalize(this);
    }

    private void Ended()
    {
        if (s_current != this) return;
        s_current = null;
        SynchronizationContext.SetSynchronizationContext(_previous);
    }

    internal static void Fail(Exception e)
    {
        Application? app = s_current;
        if (app is null)
        {
            // Plus personne à qui la rendre, et la laisser traverser le C arrêterait le programme.
            Console.Error.WriteLine(e);
            return;
        }
        if (app.UnhandledException is { } handlers)
        {
            try
            {
                handlers(e);
                return;
            }
            catch (Exception other)
            {
                e = other;
            }
        }
        if (app._external) Uncaught(e);
        app._failure = app._failure is null ? e : new AggregateException(app._failure, e);
        try
        {
            app.Quit();
        }
        catch (InvalidOperationException)
        {
            // Déjà en train de se fermer.
        }
    }

    private protected static void Rethrow()
    {
        if (s_current is not { _failure: { } failure } app) return;
        app._failure = null;
        ExceptionDispatchInfo.Throw(failure);
    }

    /// <summary>Handle C, pour ce que cette interface ne couvre pas.</summary>
    public nint Handle => _handle.Value;

    /// <summary>La fermeture de la dernière fenêtre arrête la boucle. Oui par défaut.</summary>
    public bool QuitOnLastWindow { set => Abi.ApplicationSetQuitOnLastWindow(_handle, value); }

    /// <summary>Apparence claire, sombre, ou celle du système.</summary>
    public ColorScheme ColorScheme { set => Abi.ApplicationSetColorScheme(_handle, value); }

    /// <summary>Couleur d'accent ; null : celle de l'utilisateur.</summary>
    public Color? AccentColor { set => Abi.ApplicationSetAccentColor(_handle, value); }

    /// <summary>L'interface est-elle sombre en ce moment ?</summary>
    public bool IsDark => Abi.ApplicationIsDark(_handle);

    /// <summary>Langue du système, « fr-FR ».</summary>
    public string Locale => Abi.ApplicationLocale(_handle);

    /// <summary>Système sur lequel tourne l'application.</summary>
    public Platform Platform => Abi.ApplicationPlatform(_handle);

    /// <summary>« GTK 4.14 / libadwaita 1.5 ».</summary>
    public string Toolkit => Abi.ApplicationToolkit(_handle);

    /// <summary>Ce système sait-il le faire ?</summary>
    public Support Supports(Capability feature) => Abi.ApplicationSupport(_handle, feature);

    /// <summary>Ajoute une feuille de style, ou remplace celle du même nom.</summary>
    public void SetStyleSheet(string name, string source) => Abi.ApplicationSetStyleSheet(_handle, name, source);

    /// <summary>Retire une feuille de style.</summary>
    public void RemoveStyleSheet(string name) => Abi.ApplicationRemoveStyleSheet(_handle, name);

    /// <summary>Fait dire un message aux lecteurs d'écran.</summary>
    public void Announce(string message, Politeness when = Politeness.Polite) => Abi.ApplicationAnnounce(_handle, message, when);

    /// <summary>Copie un texte dans le presse-papiers.</summary>
    public void SetClipboardText(string text) => Abi.ApplicationSetClipboardText(_handle, text);

    /// <summary>Lit le presse-papiers ; null s'il n'y a pas de texte.</summary>
    public Task<string?> GetClipboardTextAsync() => Answer.Of<string?>(c => Abi.ApplicationRequestClipboardText(_handle, c), e => e.OptionalText);

    /// <summary>Ouvre une adresse dans l'application prévue par le système.</summary>
    public void OpenUri(string uri) => Abi.ApplicationOpenUri(_handle, uri);

    /// <summary>Envoie une notification.</summary>
    public void Notify(string title, string body) => Abi.ApplicationNotify(_handle, title, body);

    /// <summary>Met un fichier ou un dossier à la corbeille.</summary>
    public void MoveToTrash(string path) => Abi.ApplicationMoveToTrash(_handle, path);

    /// <summary>Montre un fichier dans le gestionnaire de fichiers.</summary>
    public void RevealFile(string path) => Abi.ApplicationRevealFile(_handle, path);

    /// <summary>La boucle tourne.</summary>
    public event Action? Started
    {
        add => _events.Add(Abi.EventStarted, value);
        remove => _events.Remove(Abi.EventStarted, value);
    }

    /// <summary>Passage en arrière-plan, sur mobile.</summary>
    public event Action? Suspended
    {
        add => _events.Add(Abi.EventSuspended, value);
        remove => _events.Remove(Abi.EventSuspended, value);
    }

    /// <summary>Retour au premier plan.</summary>
    public event Action? Resumed
    {
        add => _events.Add(Abi.EventResumed, value);
        remove => _events.Remove(Abi.EventResumed, value);
    }

    /// <summary>La boucle est arrêtée, les widgets existent encore.</summary>
    public event Action? Closing
    {
        add => _events.Add(Abi.EventClosing, value);
        remove => _events.Remove(Abi.EventClosing, value);
    }

    /// <summary>L'apparence a changé ; reçoit vrai si elle est sombre.</summary>
    public event Action<bool>? AppearanceChanged
    {
        add => _events.Add(Abi.EventAppearanceChanged, value, static e => e.Checked);
        remove => _events.Remove(Abi.EventAppearanceChanged, value);
    }
}

/// <summary>Ramène dans l'interface ce qui suit un <c>await</c>.</summary>
internal sealed class UiSynchronizationContext : SynchronizationContext
{
    // Sans application, il n'y a plus d'interface où revenir : la suite n'a pas lieu.
    public override void Post(SendOrPostCallback d, object? state) => Application.Post(() => d(state));

    public override void Send(SendOrPostCallback d, object? state)
    {
        if (!Application.IsUiThread) throw new NotSupportedException("Attendre l'interface depuis un autre thread peut tout bloquer : utiliser Application.Post.");
        d(state);
    }

    public override SynchronizationContext CreateCopy() => this;
}

/// <summary>Une réponse qui arrive par un rappel, en tâche.</summary>
internal static class Answer
{
    internal static Task<T> Of<T>(Action<Callback> ask, Func<Event, T> read)
    {
        var answer = new TaskCompletionSource<T>();
        // Abandonnée avec l'application : la tâche est annulée. Sans effet après une réponse.
        ask(new Callback(e => answer.TrySetResult(read(e)), () => answer.TrySetCanceled()));
        return answer.Task;
    }
}

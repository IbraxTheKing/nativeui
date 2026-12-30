namespace NativeUI;

/// <summary>Échec du système, ou défaut de NativeUI. Les autres refus sont des exceptions de .NET.</summary>
public sealed class NativeUIException : Exception
{
    internal NativeUIException(int code, string message) : base(message) => Code = code;

    /// <summary>Code <c>NuiStatus</c> de l'interface C.</summary>
    public int Code { get; }
}

/// <summary>
/// Tout objet de NativeUI, sauf l'application. Quand le programme l'oublie, il vit tant qu'un parent ou
/// l'écran le tient : rien n'est à garder ni à fermer. <see cref="Dispose"/> le détruit avant.
/// </summary>
public abstract class NativeObject : IDisposable
{
    private readonly Subscriptions _events;

    private protected NativeObject(ObjectHandle handle)
    {
        Native = handle;
        _events = new Subscriptions(handle);
    }

    internal ObjectHandle Native { get; }

    /// <summary>Handle C, pour ce que cette interface ne couvre pas.</summary>
    public nint Handle => Native.Value;

    /// <summary>Vrai tant que l'objet existe.</summary>
    public bool IsAlive => Abi.ObjectIsAlive(Native);

    /// <summary>Détruit l'objet et son contenu maintenant, même à l'écran. Sans effet s'il n'existe plus.</summary>
    public void Dispose()
    {
        Abi.Dispose(Native);
        GC.SuppressFinalize(this);
    }

    /// <summary>L'objet n'existe plus.</summary>
    public event Action? Destroyed
    {
        add => On(Abi.EventDestroyed, value);
        remove => Off(Abi.EventDestroyed, value);
    }

    private protected void On(int kind, Action? handler) => _events.Add(kind, handler);

    private protected void On<T>(int kind, Action<T>? handler, Func<Event, T> read) => _events.Add(kind, handler, read);

    private protected void Off(int kind, Delegate? handler) => _events.Remove(kind, handler);

    /// <inheritdoc/>
    public override string ToString() => $"{GetType().Name} {Handle}{(IsAlive ? "" : " (détruit)")}";
}

/// <summary>Les abonnements d'un objet, pour que <c>-=</c> retrouve celui que <c>+=</c> a fait.</summary>
internal sealed class Subscriptions(ObjectHandle source)
{
    private List<(int Kind, Delegate Handler, nint Connection)>? _all;

    internal void Add(int kind, Action? handler)
    {
        if (handler is not null) Connect(kind, handler, _ => handler());
    }

    internal void Add<T>(int kind, Action<T>? handler, Func<Event, T> read)
    {
        if (handler is not null) Connect(kind, handler, e => handler(read(e)));
    }

    private void Connect(int kind, Delegate handler, Action<Event> run) =>
        (_all ??= []).Add((kind, handler, Abi.ObjectConnect(source, kind, new Callback(run))));

    internal void Remove(int kind, Delegate? handler)
    {
        int i = _all?.FindLastIndex(s => s.Kind == kind && s.Handler.Equals(handler)) ?? -1;
        if (i < 0) return;
        nint connection = _all![i].Connection;
        _all.RemoveAt(i);
        try
        {
            Abi.ConnectionDisconnect(connection);
        }
        catch (ObjectDisposedException)
        {
            // Terminé avec l'objet.
        }
    }
}

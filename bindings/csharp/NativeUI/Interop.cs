using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace NativeUI;

/// <summary>
/// Un handle de NativeUI. Quand .NET l'oublie, l'objet reste s'il est placé ou à l'écran, et
/// disparaît sinon : la bibliothèque l'accepte de n'importe quel thread.
/// </summary>
internal sealed class ObjectHandle : SafeHandle
{
    internal static readonly ObjectHandle None = new();

    public ObjectHandle() : base(0, ownsHandle: true) { }

    public override bool IsInvalid => handle == 0;

    internal nint Value => handle;

    protected override bool ReleaseHandle()
    {
        Abi.Release(handle);
        return true;
    }
}

/// <summary>Trouve la bibliothèque native et vérifie sa version.</summary>
internal static class Library
{
    internal const string Name = "nativeui_c";
    private const string Bootstrap = "Microsoft.WindowsAppRuntime.Bootstrap.dll";

    // Avant le premier appel, donc avant tout objet.
    [ModuleInitializer]
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Usage", "CA2255", Justification = "Seul moment qui précède tout appel natif.")]
    internal static void Register() => NativeLibrary.SetDllImportResolver(typeof(Library).Assembly, Resolve);

    private static nint Resolve(string name, Assembly assembly, DllImportSearchPath? path)
    {
        if (name != Name) return 0;
        // Sur un téléphone, l'application contient sa bibliothèque ; sous Android, c'est celle de Java.
        if (OperatingSystem.IsAndroid()) return NativeLibrary.Load("nativeui_jni", assembly, path);
        if (OperatingSystem.IsIOS()) return NativeLibrary.Load("@rpath/nativeui_c.framework/nativeui_c");
        // Sous Windows, elle appelle la DLL d'amorçage par son nom : la charger d'abord suffit.
        if (OperatingSystem.IsWindows()) NativeLibrary.TryLoad(Bootstrap, assembly, path, out _);
        try
        {
            return AppContext.GetData("NativeUI.Library") is string file ? NativeLibrary.Load(file) : NativeLibrary.Load(name, assembly, path);
        }
        catch (DllNotFoundException e)
        {
            string help = OperatingSystem.IsLinux() ? " et GTK 4.14 avec libadwaita 1.5 (Ubuntu 24.04 : apt install libgtk-4-1 libadwaita-1-0)" : "";
            throw new DllNotFoundException($"Bibliothèque native de NativeUI introuvable ou incomplète. Il faut le paquet ax.ibr.NativeUI.Runtime.{RuntimeInformation.RuntimeIdentifier}{help}. {e.Message}", e);
        }
    }
}

internal static unsafe partial class Abi
{
    static Abi()
    {
        uint abi = nui_abi_version();
        if (abi >> 16 != AbiVersionMajor || (abi & 0xFFFF) != AbiVersionMinor)
            throw new DllNotFoundException("L'assembly et la bibliothèque native de NativeUI n'ont pas la même version.");
    }

    [LibraryImport(Library.Name, EntryPoint = "nui_object_release")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    private static partial int ReleaseRaw(nint handle);

    [LibraryImport(Library.Name, EntryPoint = "nui_object_destroy")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    private static partial int DestroyRaw(ObjectHandle handle);

    [LibraryImport(Library.Name)]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    private static partial int nui_launch(delegate* unmanaged[Cdecl]<nint, void> function, nint data);

    internal static void Launch(delegate* unmanaged[Cdecl]<nint, void> function, nint data) => Check(nui_launch(function, data));

    internal static void Release(nint handle) => ReleaseRaw(handle);

    /// <summary>Détruit un objet, sans erreur s'il n'existe déjà plus.</summary>
    internal static void Dispose(ObjectHandle handle)
    {
        int status = DestroyRaw(handle);
        if (status is not (ErrorInvalidHandle or ErrorNotInitialized)) Check(status);
    }

    private static void Check(int status)
    {
        if (status != Ok) throw Error(status);
    }

    private static nint Check(nint pointer) => pointer != 0 ? pointer : throw Error(nui_last_error());

    private static ObjectHandle Check(ObjectHandle handle) => !handle.IsInvalid ? handle : throw Error(nui_last_error());

    private static string Borrowed(nint text) => Marshal.PtrToStringUTF8(text) ?? "";

    private static string Owned(nint text)
    {
        try
        {
            return Borrowed(Check(text));
        }
        finally
        {
            nui_string_free(text);
        }
    }

    /// <summary>Un caractère nul finirait le texte.</summary>
    private static string? Text(string? text) =>
        text?.Contains('\0') != true ? text : throw new ArgumentException("Le texte contient un caractère nul.");

    private static string[] Texts(string[] texts)
    {
        foreach (string text in texts)
        {
            ArgumentNullException.ThrowIfNull(text);
            Text(text);
        }
        return texts;
    }

    private static Exception Error(int status)
    {
        string message = Borrowed(nui_last_error_message());
        return status switch
        {
            ErrorNullArgument => new ArgumentNullException(null, message),
            ErrorInvalidArgument or ErrorInvalidUtf8 or ErrorWrongType => new ArgumentException(message),
            ErrorInvalidHandle => new ObjectDisposedException(null, message),
            ErrorWrongThread or ErrorNotInitialized or ErrorAlreadyInitialized or ErrorInvalidState => new InvalidOperationException(message),
            ErrorUnsupported => new PlatformNotSupportedException(message),
            _ => new NativeUIException(status, message),
        };
    }
}

/// <summary>Ce que donne la bibliothèque à un rappel.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct NativeEvent
{
    internal uint StructSize;
    internal int Kind;
    internal nint Source;
    internal nint Text;
    internal long Index;
    internal double Value;
    internal int Checked;
    internal int Width;
    internal int Height;
    internal int Year;
    internal int Month;
    internal int Day;
    internal nint Paths;
    internal nuint PathCount;
    internal double X;
    internal double Y;
    internal int Button;
    internal int Clicks;
}

/// <summary>Un événement, à lire pendant le rappel seulement.</summary>
internal readonly unsafe struct Event(NativeEvent* data)
{
    internal string? OptionalText => Marshal.PtrToStringUTF8(data->Text);

    internal string Text => OptionalText ?? "";

    internal int Index => (int)data->Index;

    internal double Value => data->Value;

    internal bool Checked => data->Checked != 0;

    internal (int Width, int Height) Size => (data->Width, data->Height);

    internal PointerEvent Pointer => new(data->X, data->Y, (PointerButton)data->Button, data->Clicks);

    internal (double X, double Y) Scroll => (data->X, data->Y);

    internal DateOnly? Date => data->Year == 0 ? null : new DateOnly(data->Year, data->Month, data->Day);

    internal IReadOnlyList<string> Paths
    {
        get
        {
            string[] paths = new string[(int)data->PathCount];
            for (int i = 0; i < paths.Length; i++) paths[i] = Marshal.PtrToStringUTF8(((nint*)data->Paths)[i]) ?? "";
            return paths;
        }
    }
}

/// <summary>Une fonction confiée à la bibliothèque, qui la tient jusqu'à ne plus en avoir besoin.</summary>
internal sealed unsafe class Callback(Action<Event> function, Action? dropped = null)
{
    internal nint Pin() => GCHandle.ToIntPtr(GCHandle.Alloc(this));

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    internal static void Run(NativeEvent* data, nint self)
    {
        // Une exception ne traverse pas le C.
        try
        {
            ((Callback)GCHandle.FromIntPtr(self).Target!).function(new Event(data));
        }
        catch (Exception e)
        {
            Application.Fail(e);
        }
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    internal static void Free(nint self)
    {
        GCHandle handle = GCHandle.FromIntPtr(self);
        Action? dropped = ((Callback)handle.Target!).dropped;
        handle.Free();
        try
        {
            dropped?.Invoke();
        }
        catch (Exception e)
        {
            Application.Fail(e);
        }
    }

    private readonly Action<Event> function = function;
    private readonly Action? dropped = dropped;
}

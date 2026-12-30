namespace NativeUI;

/// <summary>Fenêtre. Affichée, elle vit jusqu'à sa fermeture, même si le programme l'oublie.</summary>
public class Window : Widget
{
    /// <summary>Crée une fenêtre cachée.</summary>
    public Window(string title) : base(Abi.WindowCreate(title)) { }

    /// <summary>Titre.</summary>
    public string Title { set => Abi.WindowSetTitle(Native, value); }

    /// <summary>Sous-titre.</summary>
    public string Subtitle { set => Abi.WindowSetSubtitle(Native, value); }

    /// <summary>Taille du contenu, en pixels logiques.</summary>
    public (int Width, int Height) Size { set => Abi.WindowResize(Native, value.Width, value.Height); }

    /// <summary>Taille en dessous de laquelle la fenêtre ne se réduit pas.</summary>
    public override (int Width, int Height) MinimumSize { set => Abi.WindowSetMinimumSize(Native, value.Width, value.Height); }

    /// <summary>Contenu ; remplace le précédent.</summary>
    public Widget Child { set => Abi.WindowSetChild(Native, value.Native); }

    /// <summary>Identifiant de la page affichée.</summary>
    public string CurrentPage
    {
        get => Abi.WindowCurrentPage(Native);
        set => Abi.WindowSetCurrentPage(Native, value);
    }

    /// <summary>Montre ou replie la barre latérale.</summary>
    public bool SidebarVisible { set => Abi.WindowSetSidebarVisible(Native, value); }

    /// <summary>Menus de l'application ; leurs raccourcis sont actifs dans toute la fenêtre. Copiés.</summary>
    public IEnumerable<Menu> MenuBar
    {
        set
        {
            Menu[] menus = value.ToArray();
            Abi.WindowSetMenuBar(Native, Array.ConvertAll(menus, m => m.Handle));
            GC.KeepAlive(menus);
        }
    }

    /// <summary>Montre le champ de recherche, avec ce texte d'invite ; null l'enlève.</summary>
    public string? SearchPlaceholder { set => Abi.WindowSetSearch(Native, value); }

    /// <summary>Accepte les fichiers déposés.</summary>
    public bool AcceptFiles { set => Abi.WindowSetAcceptFiles(Native, value); }

    /// <summary>Fermer ne fait alors que signaler <see cref="CloseRequested"/> : au programme de fermer.</summary>
    public bool ConfirmClose { set => Abi.WindowSetConfirmClose(Native, value); }

    /// <summary>Ajoute une page à la barre latérale. Elle reste jusqu'à la fermeture.</summary>
    public void AddPage(string id, string title, Widget page, string? icon = null) => Abi.WindowAddPage(Native, id, title, icon, page.Native);

    /// <summary>Pastille d'une page ; null l'enlève.</summary>
    public void SetPageBadge(string id, string? badge) => Abi.WindowSetPageBadge(Native, id, badge);

    /// <summary>Ajoute un bouton à la barre de la fenêtre, qui arrive à <see cref="Widget.ActionInvoked"/>.</summary>
    public void AddAction(string id, string title, string? icon = null, bool secondary = false) => Abi.WindowAddAction(Native, id, title, icon, secondary);

    /// <summary>Active ou grise une commande de la barre et des menus.</summary>
    public void SetActionEnabled(string id, bool enabled) => Abi.WindowSetActionEnabled(Native, id, enabled);

    /// <summary>Message bref en bas de la fenêtre.</summary>
    public void Toast(string message, Tone tone = Tone.Neutral) => Abi.WindowToast(Native, message, tone);

    /// <summary>Affiche la fenêtre.</summary>
    public void Show() => Abi.WindowShow(Native);

    /// <summary>Ferme et détruit la fenêtre, avec son contenu. Sans effet si elle n'existe plus.</summary>
    public void Close()
    {
        if (IsAlive) Abi.WindowClose(Native);
    }

    /// <summary>Enregistre l'image de la fenêtre affichée.</summary>
    public void SavePng(string path) => Abi.WindowSavePng(Native, path);

    /// <summary>L'utilisateur veut fermer la fenêtre.</summary>
    public event Action? CloseRequested
    {
        add => On(Abi.EventCloseRequested, value);
        remove => Off(Abi.EventCloseRequested, value);
    }

    /// <summary>Nouvelle taille.</summary>
    public event Action<(int Width, int Height)>? Resized
    {
        add => On(Abi.EventResized, value, static e => e.Size);
        remove => Off(Abi.EventResized, value);
    }

    /// <summary>La fenêtre devient ou cesse d'être active.</summary>
    public event Action<bool>? ActiveChanged
    {
        add => On(Abi.EventActiveChanged, value, static e => e.Checked);
        remove => Off(Abi.EventActiveChanged, value);
    }

    /// <summary>Autre page affichée. Arrive aussi quand le programme en change.</summary>
    public event Action<string>? PageChanged
    {
        add => On(Abi.EventPageChanged, value, static e => e.Text);
        remove => Off(Abi.EventPageChanged, value);
    }

    /// <summary>Texte du champ de recherche.</summary>
    public event Action<string>? SearchChanged
    {
        add => On(Abi.EventSearchChanged, value, static e => e.Text);
        remove => Off(Abi.EventSearchChanged, value);
    }

    /// <summary>Fichiers déposés.</summary>
    public event Action<IReadOnlyList<string>>? FilesDropped
    {
        add => On(Abi.EventFilesDropped, value, static e => e.Paths);
        remove => Off(Abi.EventFilesDropped, value);
    }
}

/// <summary>Dialogue dont le contenu est un widget. Pour un simple message, voir <see cref="Dialogs"/>.</summary>
public sealed class Dialog : Widget
{
    /// <summary>Crée un dialogue caché, attaché à la fenêtre de <paramref name="owner"/>.</summary>
    public Dialog(Widget owner, string title, Widget child) : base(Abi.DialogCreate(owner.Native, title))
    {
        Child = child;
    }

    /// <summary>Contenu ; remplace le précédent.</summary>
    public Widget Child { set => Abi.DialogSetChild(Native, value.Native); }

    /// <summary>Ajoute un bouton. Choisi, il arrive à <see cref="Widget.ActionInvoked"/> ; le dialogue reste ouvert.</summary>
    public void AddButton(string id, string title, ButtonRole role = ButtonRole.Normal) => Abi.DialogAddButton(Native, id, title, role);

    /// <summary>Active ou grise un bouton.</summary>
    public void SetButtonEnabled(string id, bool enabled) => Abi.DialogSetButtonEnabled(Native, id, enabled);

    /// <summary>Affiche le dialogue. Refermé par l'utilisateur, il est masqué et peut resservir.</summary>
    public void Show() => Abi.DialogShow(Native);

    /// <summary>Ferme et détruit le dialogue. Sans effet s'il n'existe plus.</summary>
    public void Close()
    {
        if (IsAlive) Abi.DialogClose(Native);
    }

    /// <summary>Refermé par l'utilisateur.</summary>
    public event Action? Closed
    {
        add => On(Abi.EventClosed, value);
        remove => Off(Abi.EventClosed, value);
    }
}

/// <summary>Bulle attachée à un widget.</summary>
public sealed class Popover : Widget
{
    /// <summary>Crée une bulle cachée.</summary>
    public Popover(Widget anchor, Widget child) : base(Abi.PopoverCreate(anchor.Native))
    {
        Child = child;
    }

    /// <summary>Contenu ; remplace le précédent.</summary>
    public Widget Child { set => Abi.PopoverSetChild(Native, value.Native); }

    /// <summary>Affiche la bulle.</summary>
    public void Show() => Abi.PopoverShow(Native);

    /// <summary>Masque la bulle, qui peut resservir.</summary>
    public void Hide() => Abi.PopoverHide(Native);

    /// <summary>Refermé par l'utilisateur.</summary>
    public event Action? Closed
    {
        add => On(Abi.EventClosed, value);
        remove => Off(Abi.EventClosed, value);
    }
}

/// <summary>Bouton d'un message.</summary>
/// <param name="Title">Texte.</param>
/// <param name="Role">Place, touche et couleur.</param>
public sealed record DialogButton(string Title, ButtonRole Role = ButtonRole.Normal);

/// <summary>Questions posées par le système, à attendre par <c>await</c>.</summary>
public static class Dialogs
{
    /// <summary>
    /// Affiche un message ; sans bouton donné, « OK ». Rend la position du bouton choisi, -1 si le message
    /// est refermé.
    /// </summary>
    public static Task<int> ShowMessageAsync(Widget? owner, DialogKind kind, string title, string? message = null, params DialogButton[] buttons)
    {
        if (buttons.Length == 0) buttons = [new DialogButton("OK", ButtonRole.Default)];
        return Answer.Of(
            c => Abi.ShowMessage(
                Owner(owner), kind, title, message, Array.ConvertAll(buttons, b => b.Title), Array.ConvertAll(buttons, b => b.Role), c),
            e => e.Index);
    }

    /// <summary>Demande un texte. Rend null si l'utilisateur renonce.</summary>
    public static Task<string?> PromptTextAsync(Widget? owner, string title, string accept, string cancel, string? message = null, string? initialText = null) =>
        Answer.Of<string?>(c => Abi.ShowTextPrompt(Owner(owner), title, message, initialText, accept, cancel, c), e => e.Index == 0 ? e.Text : null);

    /// <summary>
    /// Sélecteur de fichiers. Rend les chemins, aucun si l'utilisateur renonce. <paramref name="filters"/> :
    /// nom et extensions, <c>("Images", "png;jpg")</c>.
    /// </summary>
    public static Task<IReadOnlyList<string>> ChooseFilesAsync(
        Widget? owner, FileDialogMode mode, string title, string? directory = null, string? fileName = null, params (string Name, string Extensions)[] filters) =>
        Answer.Of(
            c => Abi.ShowFileDialog(Owner(owner), mode, title, directory, fileName, filters.SelectMany(f => new[] { f.Name, f.Extensions }).ToArray(), c),
            e => e.Paths);

    private static ObjectHandle Owner(Widget? owner) => owner?.Native ?? ObjectHandle.None;
}

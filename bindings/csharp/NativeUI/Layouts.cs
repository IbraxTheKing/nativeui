namespace NativeUI;

/// <summary>Plusieurs widgets : <see cref="Column"/>, <see cref="Row"/>, <see cref="Flow"/> ou <see cref="Overlay"/>.</summary>
public abstract class Layout : Widget
{
    private protected Layout(ObjectHandle handle, Widget[] children) : base(handle)
    {
        foreach (Widget child in children) Add(child);
    }

    /// <summary>Espace entre les widgets.</summary>
    public int Spacing { set => Abi.LayoutSetSpacing(Native, value); }

    /// <summary>Même taille pour tous.</summary>
    public bool Homogeneous { set => Abi.LayoutSetHomogeneous(Native, value); }

    /// <summary>Ajoute un widget à la fin. Placé ailleurs, il est déplacé.</summary>
    public void Add(Widget child) => Abi.LayoutAdd(Native, child.Native);

    /// <summary>Insère un widget avant cette position.</summary>
    public void Insert(int position, Widget child) => Abi.LayoutInsert(Native, checked((nuint)position), child.Native);

    /// <summary>Ajoute un espace qui prend toute la place libre.</summary>
    public void AddStretch() => Abi.LayoutAddStretch(Native);

    /// <summary>Ajoute un espace fixe.</summary>
    public void AddSpacing(int pixels) => Abi.LayoutAddSpacing(Native, pixels);

    /// <summary>Détruit tout son contenu, même ce que le programme tient encore.</summary>
    public void Clear() => Abi.LayoutClear(Native);

    /// <summary>Nombre de widgets, espaces compris.</summary>
    public int Count => (int)Abi.LayoutCount(Native);

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Des widgets les uns sous les autres.</summary>
public sealed class Column : Layout
{
    /// <summary>Crée une colonne avec ces widgets.</summary>
    public Column(params Widget[] children) : base(Abi.LayoutCreate(Orientation.Vertical), children) { }
}

/// <summary>Des widgets côte à côte.</summary>
public sealed class Row : Layout
{
    /// <summary>Crée une rangée avec ces widgets.</summary>
    public Row(params Widget[] children) : base(Abi.LayoutCreate(Orientation.Horizontal), children) { }
}

/// <summary>Des widgets qui passent à la ligne quand la largeur manque.</summary>
public sealed class Flow : Layout
{
    /// <summary>Colonnes d'au moins <paramref name="itemWidth"/> pixels.</summary>
    public Flow(int itemWidth, params Widget[] children) : base(Abi.LayoutCreateFlow(itemWidth), children) { }
}

/// <summary>Des widgets les uns sur les autres ; le premier est au fond.</summary>
public sealed class Overlay : Layout
{
    /// <summary>Crée une superposition de ces widgets.</summary>
    public Overlay(params Widget[] children) : base(Abi.LayoutCreateOverlay(), children) { }
}

/// <summary>Grille.</summary>
public sealed class Grid : Widget
{
    /// <summary>Crée une grille vide.</summary>
    public Grid() : base(Abi.GridCreate()) { }

    /// <summary>Espace entre les lignes et entre les colonnes.</summary>
    public (int Rows, int Columns) Spacing { set => Abi.GridSetSpacing(Native, value.Rows, value.Columns); }

    /// <summary>Place un widget sur une ou plusieurs cases, comptées depuis 0.</summary>
    public void Place(Widget child, int row, int column, int rowSpan = 1, int columnSpan = 1) => Abi.GridSet(Native, child.Native, row, column, rowSpan, columnSpan);

    /// <summary>Détruit tout son contenu, même ce que le programme tient encore.</summary>
    public void Clear() => Abi.GridClear(Native);

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Carte.</summary>
public sealed class Card : Widget
{
    /// <summary>Crée une carte autour de ce widget.</summary>
    public Card(Widget child) : base(Abi.CardCreate())
    {
        Child = child;
    }

    /// <summary>Contenu ; remplace le précédent.</summary>
    public Widget Child { set => Abi.CardSetChild(Native, value.Native); }

    /// <summary>Marge intérieure.</summary>
    public int Padding { set => Abi.CardSetPadding(Native, value); }

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Zone défilante.</summary>
public sealed class ScrollArea : Widget
{
    /// <summary>Fait défiler ce widget.</summary>
    public ScrollArea(Widget child) : base(Abi.ScrollAreaCreate())
    {
        Child = child;
    }

    /// <summary>Contenu ; remplace le précédent.</summary>
    public Widget Child { set => Abi.ScrollAreaSetChild(Native, value.Native); }

    /// <summary>Reste en bas quand le contenu grandit.</summary>
    public bool FollowEnd { set => Abi.ScrollAreaSetFollowEnd(Native, value); }

    /// <summary>Fait défiler jusqu'à ce nombre de pixels du haut.</summary>
    public void ScrollTo(double offset) => Abi.ScrollAreaScrollTo(Native, offset);
}

/// <summary>Section repliable.</summary>
public sealed class Expander : Widget
{
    /// <summary>Crée une section dépliée.</summary>
    public Expander(string title, Widget child) : base(Abi.ExpanderCreate(title))
    {
        Child = child;
    }

    /// <summary>Contenu ; remplace le précédent.</summary>
    public Widget Child { set => Abi.ExpanderSetChild(Native, value.Native); }

    /// <summary>Dépliée ou repliée.</summary>
    public bool Expanded
    {
        get => Abi.ExpanderIsExpanded(Native);
        set => Abi.ExpanderSetExpanded(Native, value);
    }

    /// <summary>L'utilisateur a changé l'état.</summary>
    public event Action<bool>? Toggled
    {
        add => On(Abi.EventToggled, value, static e => e.Checked);
        remove => Off(Abi.EventToggled, value);
    }
}

/// <summary>Des pages, une seule visible.</summary>
public sealed class Stack : Widget
{
    /// <summary>Crée une pile de ces pages.</summary>
    public Stack(params Widget[] pages) : base(Abi.StackCreate())
    {
        foreach (Widget page in pages) Add(page);
    }

    /// <summary>Ajoute une page ; la première s'affiche.</summary>
    public void Add(Widget page) => Abi.StackAdd(Native, page.Native);

    /// <summary>Position de la page visible, -1 s'il n'y en a pas.</summary>
    public int SelectedIndex
    {
        get => (int)Abi.StackCurrent(Native);
        set => Abi.StackSetCurrent(Native, Index(value));
    }

    private static nuint Index(int value) => value >= 0 ? (nuint)value : throw new ArgumentOutOfRangeException(nameof(value));
}

/// <summary>Onglets.</summary>
public sealed class Tabs : Widget
{
    /// <summary>Crée une barre d'onglets vide.</summary>
    public Tabs() : base(Abi.TabsCreate()) { }

    /// <summary>Ajoute un onglet à la fin.</summary>
    public void Add(Widget page, string title, string? icon = null, bool closable = false) => Abi.TabsAdd(Native, page.Native, title, icon, closable);

    /// <summary>Retire un onglet ; sa page n'est pas détruite.</summary>
    public void RemoveAt(int position) => Abi.TabsRemove(Native, checked((nuint)position));

    /// <summary>Change le titre d'un onglet.</summary>
    public void SetTitle(int position, string title) => Abi.TabsSetTitle(Native, checked((nuint)position), title);

    /// <summary>Marque un onglet comme modifié, pas encore enregistré.</summary>
    public void SetModified(int position, bool modified) => Abi.TabsSetModified(Native, checked((nuint)position), modified);

    /// <summary>Position de l'onglet visible, -1 s'il n'y en a pas.</summary>
    public int SelectedIndex
    {
        get => (int)Abi.TabsCurrent(Native);
        set => Abi.TabsSetCurrent(Native, checked((nuint)value));
    }

    /// <summary>Nombre d'onglets.</summary>
    public int Count => (int)Abi.TabsCount(Native);

    /// <summary>Autre onglet visible ; reçoit sa position, -1 s'il n'y en a plus. Arrive aussi quand le programme en change.</summary>
    public event Action<int>? SelectionChanged
    {
        add => On(Abi.EventSelectionChanged, value, static e => e.Index);
        remove => Off(Abi.EventSelectionChanged, value);
    }

    /// <summary>L'utilisateur veut fermer cet onglet : au programme de le retirer.</summary>
    public event Action<int>? CloseRequested
    {
        add => On(Abi.EventTabCloseRequested, value, static e => e.Index);
        remove => Off(Abi.EventTabCloseRequested, value);
    }
}

/// <summary>Deux volets séparés par une poignée.</summary>
public sealed class Splitter : Widget
{
    /// <summary>Crée deux volets côte à côte, ou l'un sous l'autre.</summary>
    public Splitter(Orientation orientation, Widget start, Widget end) : base(Abi.SplitterCreate(orientation, start.Native, end.Native)) { }

    /// <summary>Taille du volet gardé, en pixels ; -1 si elle est inconnue. La changer garde le premier volet.</summary>
    public int Position
    {
        get => Abi.SplitterPosition(Native);
        set => SetPosition(value);
    }

    /// <summary>Change la taille d'un volet ; <paramref name="keepEnd"/> : c'est le second qui la garde quand la place change.</summary>
    public void SetPosition(int pixels, bool keepEnd = false) => Abi.SplitterSetPosition(Native, pixels, keepEnd);

    /// <summary>Poignée déplacée ; reçoit la taille du volet gardé.</summary>
    public event Action<int>? Moved
    {
        add => On(Abi.EventSplitMoved, value, static e => e.Index);
        remove => Off(Abi.EventSplitMoved, value);
    }
}

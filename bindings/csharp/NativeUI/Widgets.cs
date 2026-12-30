namespace NativeUI;

/// <summary>Texte.</summary>
public sealed class Label : Widget
{
    /// <summary>Crée un texte.</summary>
    public Label(string text) : base(Abi.LabelCreate(text)) { }

    /// <summary>Texte affiché.</summary>
    public string Text
    {
        get => Abi.LabelText(Native);
        set => Abi.LabelSetText(Native, value);
    }

    /// <summary>Rôle typographique.</summary>
    public TextStyle Style { set => Abi.LabelSetStyle(Native, value); }

    /// <summary>Couleur, selon le sens du texte.</summary>
    public Tone Tone { set => Abi.LabelSetTone(Native, value); }

    /// <summary>Passe à la ligne.</summary>
    public bool Wrap { set => Abi.LabelSetWrap(Native, value); }

    /// <summary>Coupe un texte trop long par des points de suspension.</summary>
    public bool Elided { set => Abi.LabelSetElided(Native, value); }

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Bouton. Sans texte, l'icône seule ; donner alors un nom accessible.</summary>
public sealed class Button : Widget
{
    /// <summary>Crée un bouton.</summary>
    public Button(string text) : base(Abi.ButtonCreate(text)) { }

    /// <summary>Texte du bouton.</summary>
    public string Text { set => Abi.ButtonSetText(Native, value); }

    /// <summary>Nom commun d'une icône : « save », « folder-open »…</summary>
    public string Icon { set => Abi.ButtonSetIcon(Native, value); }

    /// <summary>Apparence.</summary>
    public ButtonStyle Style { set => Abi.ButtonSetStyle(Native, value); }

    /// <summary>Enfoncé.</summary>
    public bool Checked { set => Abi.ButtonSetChecked(Native, value); }

    /// <summary>Menu ouvert par le bouton ; null l'enlève.</summary>
    public Menu? Menu { set => Abi.ButtonSetMenu(Native, value?.Native ?? ObjectHandle.None); }

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Champ de saisie d'une ligne.</summary>
public sealed class LineEdit : Widget
{
    /// <summary>Crée un champ vide.</summary>
    public LineEdit(LineEditKind kind = LineEditKind.Text) : base(Abi.LineEditCreate(kind)) { }

    /// <summary>Le texte saisi.</summary>
    public string Text
    {
        get => Abi.LineEditText(Native);
        set => Abi.LineEditSetText(Native, value);
    }

    /// <summary>Invite affichée quand le champ est vide.</summary>
    public string Placeholder { set => Abi.LineEditSetPlaceholder(Native, value); }

    /// <summary>L'utilisateur a changé le texte.</summary>
    public event Action<string>? TextChanged
    {
        add => On(Abi.EventTextChanged, value, static e => e.Text);
        remove => Off(Abi.EventTextChanged, value);
    }

    /// <summary>Touche Entrée.</summary>
    public event Action? Activated
    {
        add => On(Abi.EventActivated, value);
        remove => Off(Abi.EventActivated, value);
    }
}

/// <summary>Zone de texte.</summary>
public sealed class TextEdit : Widget
{
    /// <summary>Crée une zone vide ; <paramref name="code"/> : police à chasse fixe.</summary>
    public TextEdit(bool code = false) : base(Abi.TextEditCreate(code)) { }

    /// <summary>Le texte saisi.</summary>
    public string Text
    {
        get => Abi.TextEditText(Native);
        set => Abi.TextEditSetText(Native, value);
    }

    /// <summary>Passe à la ligne. Oui par défaut.</summary>
    public bool Wrap { set => Abi.TextEditSetWrap(Native, value); }

    /// <summary>L'utilisateur a changé le texte.</summary>
    public event Action<string>? TextChanged
    {
        add => On(Abi.EventTextChanged, value, static e => e.Text);
        remove => Off(Abi.EventTextChanged, value);
    }
}

/// <summary>Case à cocher.</summary>
public sealed class CheckBox : Widget
{
    /// <summary>Crée une case.</summary>
    public CheckBox(string text, bool isChecked = false) : base(Abi.CheckBoxCreate(text, isChecked)) { }

    /// <summary>Texte de la case.</summary>
    public string Text { set => Abi.CheckBoxSetText(Native, value); }

    /// <summary>Coché ou non.</summary>
    public bool Checked
    {
        get => Abi.CheckBoxIsChecked(Native);
        set => Abi.CheckBoxSetChecked(Native, value);
    }

    /// <summary>L'utilisateur a changé l'état.</summary>
    public event Action<bool>? Toggled
    {
        add => On(Abi.EventToggled, value, static e => e.Checked);
        remove => Off(Abi.EventToggled, value);
    }
}

/// <summary>Interrupteur.</summary>
public sealed class Switch : Widget
{
    /// <summary>Crée un interrupteur.</summary>
    public Switch(bool isChecked = false) : base(Abi.SwitchCreate(isChecked)) { }

    /// <summary>Allumé ou éteint.</summary>
    public bool Checked
    {
        get => Abi.SwitchIsChecked(Native);
        set => Abi.SwitchSetChecked(Native, value);
    }

    /// <summary>L'utilisateur a changé l'état.</summary>
    public event Action<bool>? Toggled
    {
        add => On(Abi.EventToggled, value, static e => e.Checked);
        remove => Off(Abi.EventToggled, value);
    }
}

/// <summary>Curseur.</summary>
public sealed class Slider : Widget
{
    /// <summary>Crée un curseur.</summary>
    public Slider(double minimum, double maximum, double step) : base(Abi.SliderCreate(minimum, maximum, step)) { }

    /// <summary>Change les bornes et le pas.</summary>
    public void SetRange(double minimum, double maximum, double step) => Abi.SliderSetRange(Native, minimum, maximum, step);

    /// <summary>Valeur.</summary>
    public double Value
    {
        get => Abi.SliderValue(Native);
        set => Abi.SliderSetValue(Native, value);
    }

    /// <summary>L'utilisateur a changé la valeur.</summary>
    public event Action<double>? ValueChanged
    {
        add => On(Abi.EventValueChanged, value, static e => e.Value);
        remove => Off(Abi.EventValueChanged, value);
    }
}

/// <summary>Champ numérique.</summary>
public sealed class NumberField : Widget
{
    /// <summary>Crée un champ numérique.</summary>
    public NumberField(double minimum, double maximum, double step) : base(Abi.NumberFieldCreate(minimum, maximum, step)) { }

    /// <summary>Change les bornes et le pas.</summary>
    public void SetRange(double minimum, double maximum, double step) => Abi.NumberFieldSetRange(Native, minimum, maximum, step);

    /// <summary>Valeur.</summary>
    public double Value
    {
        get => Abi.NumberFieldValue(Native);
        set => Abi.NumberFieldSetValue(Native, value);
    }

    /// <summary>Chiffres après la virgule.</summary>
    public int Digits { set => Abi.NumberFieldSetDigits(Native, checked((uint)value)); }

    /// <summary>L'utilisateur a changé la valeur.</summary>
    public event Action<double>? ValueChanged
    {
        add => On(Abi.EventValueChanged, value, static e => e.Value);
        remove => Off(Abi.EventValueChanged, value);
    }
}

/// <summary>Barre de progression.</summary>
public sealed class ProgressBar : Widget
{
    /// <summary>Crée une barre vide.</summary>
    public ProgressBar() : base(Abi.ProgressBarCreate()) { }

    /// <summary>Avancement, de 0 à 1.</summary>
    public double Value { set => Abi.ProgressBarSetValue(Native, value); }
}

/// <summary>Indicateur d'activité.</summary>
public sealed class Spinner : Widget
{
    /// <summary>Crée un indicateur en marche.</summary>
    public Spinner() : base(Abi.SpinnerCreate())
    {
        Active = true;
    }

    /// <summary>En marche, ou caché.</summary>
    public bool Active { set => Abi.SpinnerSetActive(Native, value); }
}

/// <summary>Liste déroulante, ou segments.</summary>
public sealed class Choice : Widget
{
    /// <summary>Crée un choix ; rien n'est choisi au départ.</summary>
    public Choice(ChoiceKind kind, params string[] items) : base(Abi.ChoiceCreate(kind, items)) { }

    /// <summary>Crée une liste déroulante.</summary>
    public Choice(params string[] items) : this(ChoiceKind.Combo, items) { }

    /// <summary>Textes proposés. Les remplacer annule le choix.</summary>
    public IEnumerable<string> Items { set => Abi.ChoiceSetItems(Native, value.ToArray()); }

    /// <summary>Position choisie, -1 si rien ne l'est.</summary>
    public int SelectedIndex
    {
        get => (int)Abi.ChoiceCurrent(Native);
        set => Abi.ChoiceSetCurrent(Native, value);
    }

    /// <summary>L'utilisateur a choisi ; reçoit la position, -1 s'il n'y en a pas.</summary>
    public event Action<int>? SelectionChanged
    {
        add => On(Abi.EventSelectionChanged, value, static e => e.Index);
        remove => Off(Abi.EventSelectionChanged, value);
    }
}

/// <summary>Liste de lignes.</summary>
public sealed class ListView : Widget
{
    /// <summary>Crée une liste avec ces titres.</summary>
    public ListView(params string[] titles) : base(Abi.ListCreate())
    {
        if (titles.Length > 0) Titles = titles;
    }

    /// <summary>Remplace toutes les lignes ; celles qui ne changent pas gardent leur affichage.</summary>
    public IEnumerable<string> Titles { set => Abi.ListSetTitles(Native, value.ToArray()); }

    /// <summary>Ajoute une ligne à la fin.</summary>
    public void Add(string title, string? subtitle = null, string? icon = null) => Insert(Count, new ListItem(title, subtitle, icon));

    /// <summary>Insère une ligne avant cette position.</summary>
    public void Insert(int position, ListItem item) => Abi.ListInsert(Native, checked((nuint)position), item.Title, item.Subtitle, item.Icon);

    /// <summary>Remplace une ligne.</summary>
    public void Replace(int position, ListItem item) => Abi.ListSet(Native, checked((nuint)position), item.Title, item.Subtitle, item.Icon);

    /// <summary>Retire des lignes à partir de cette position.</summary>
    public void RemoveAt(int position, int count = 1) => Abi.ListRemove(Native, checked((nuint)position), checked((nuint)count));

    /// <summary>Retire toutes les lignes.</summary>
    public void Clear() => Titles = [];

    /// <summary>Nombre de lignes.</summary>
    public int Count => (int)Abi.ListCount(Native);

    /// <summary>Position de la ligne choisie, -1 si aucune ne l'est.</summary>
    public int SelectedIndex
    {
        get => (int)Abi.ListCurrent(Native);
        set => Abi.ListSetCurrent(Native, value);
    }

    /// <summary>L'utilisateur a choisi ; reçoit la position, -1 s'il n'y en a pas.</summary>
    public event Action<int>? SelectionChanged
    {
        add => On(Abi.EventSelectionChanged, value, static e => e.Index);
        remove => Off(Abi.EventSelectionChanged, value);
    }
}

/// <summary>Date.</summary>
public sealed class DatePicker : Widget
{
    /// <summary>Crée un choix de date, vide.</summary>
    public DatePicker() : base(Abi.DatePickerCreate()) { }

    /// <summary>La date, ou null.</summary>
    public DateOnly? Date
    {
        get => Abi.DatePickerDate(Native) is (not 0, _, _) and var (year, month, day) ? new DateOnly(year, month, day) : null;
        set => Abi.DatePickerSetDate(Native, value?.Year ?? 0, value?.Month ?? 0, value?.Day ?? 0);
    }

    /// <summary>L'utilisateur a changé la date ; null s'il l'a effacée.</summary>
    public event Action<DateOnly?>? DateChanged
    {
        add => On(Abi.EventDateChanged, value, static e => e.Date);
        remove => Off(Abi.EventDateChanged, value);
    }
}

/// <summary>Image.</summary>
public sealed class Image : Widget
{
    /// <summary>Crée une image vide.</summary>
    public Image() : base(Abi.ImageCreate()) { }

    /// <summary>Change les pixels : quatre octets chacun, ligne par ligne, sans marge. Copiés.</summary>
    public void SetRgba(int width, int height, ReadOnlySpan<byte> pixels) => Abi.ImageSetRgba(Native, checked((uint)width), checked((uint)height), pixels);

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Icône du système, par son nom commun.</summary>
public sealed class Icon : Widget
{
    /// <summary>Crée une icône ; <paramref name="size"/> : côté en pixels.</summary>
    public Icon(string name, int size = 16) : base(Abi.IconCreate(name, size)) { }

    /// <summary>Couleur, selon le sens.</summary>
    public Tone Tone { set => Abi.IconSetTone(Native, value); }

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Pastille.</summary>
public sealed class Badge : Widget
{
    /// <summary>Crée une pastille.</summary>
    public Badge(string text, Tone tone = Tone.Neutral) : base(Abi.BadgeCreate(text, tone)) { }

    /// <summary>Change le texte et la couleur.</summary>
    public void Set(string text, Tone tone) => Abi.BadgeSet(Native, text, tone);

    /// <summary>Clic, ou activation au clavier.</summary>
    public event Action? Clicked
    {
        add => On(Abi.EventClicked, value);
        remove => Off(Abi.EventClicked, value);
    }
}

/// <summary>Bandeau d'information.</summary>
public sealed class InfoBar : Widget
{
    /// <summary>Crée un bandeau.</summary>
    public InfoBar(string title, string message, Tone tone = Tone.Neutral) : base(Abi.InfoBarCreate(title, message, tone)) { }

    /// <summary>Le message.</summary>
    public string Text { set => Abi.InfoBarSetText(Native, value); }

    /// <summary>Bouton de fermeture.</summary>
    public bool Closable { set => Abi.InfoBarSetClosable(Native, value); }

    /// <summary>Son bouton, qui arrive à <see cref="Widget.ActionInvoked"/>.</summary>
    public void SetAction(string id, string title) => Abi.InfoBarSetAction(Native, id, title);

    /// <summary>Refermé par l'utilisateur.</summary>
    public event Action? Closed
    {
        add => On(Abi.EventClosed, value);
        remove => Off(Abi.EventClosed, value);
    }
}

/// <summary>Trait de séparation.</summary>
public sealed class Separator : Widget
{
    /// <summary>Crée un trait.</summary>
    public Separator() : base(Abi.SeparatorCreate()) { }
}

/// <summary>Menu, à donner à une fenêtre, à un bouton ou à un widget, qui en prennent une copie. Le choix d'une commande arrive à leur <see cref="Widget.ActionInvoked"/>.</summary>
public sealed class Menu : NativeObject
{
    /// <summary>Crée un menu vide.</summary>
    public Menu(string title) : base(Abi.MenuCreate(title)) { }

    /// <summary>Ajoute une commande ; <paramref name="shortcut"/> : « Primary+S ».</summary>
    public Menu Add(string id, string title, string? icon = null, string? shortcut = null)
    {
        Abi.MenuAddItem(Native, id, title, icon, shortcut);
        return this;
    }

    /// <summary>Ajoute un séparateur.</summary>
    public Menu AddSeparator()
    {
        Abi.MenuAddSeparator(Native);
        return this;
    }

    /// <summary>Ajoute une copie d'un autre menu.</summary>
    public Menu Add(Menu submenu)
    {
        Abi.MenuAddSubmenu(Native, submenu.Native);
        return this;
    }

    /// <summary>Active ou grise une commande.</summary>
    public void SetEnabled(string id, bool enabled) => Abi.MenuSetEnabled(Native, id, enabled);

    /// <summary>Fait d'une commande une case, cochée ou non.</summary>
    public void SetChecked(string id, bool isChecked) => Abi.MenuSetChecked(Native, id, isChecked);

    /// <summary>Signale une commande qui détruit des données.</summary>
    public void SetDestructive(string id, bool destructive) => Abi.MenuSetDestructive(Native, id, destructive);
}

/// <summary>Minuteur dans le thread de l'interface. En marche, il bat jusqu'à <see cref="Stop"/>, même si le programme l'oublie. (<c>Timer</c> est déjà pris par .NET.)</summary>
public sealed class UiTimer : NativeObject
{
    /// <summary>Crée un minuteur arrêté.</summary>
    public UiTimer(TimeSpan interval) : base(Abi.TimerCreate(Milliseconds(interval))) { }

    /// <summary>Délai entre deux battements.</summary>
    public TimeSpan Interval { set => Abi.TimerSetInterval(Native, Milliseconds(value)); }

    /// <summary>Démarre, ou repart de zéro.</summary>
    public void Start() => Abi.TimerStart(Native);

    /// <summary>Arrête.</summary>
    public void Stop() => Abi.TimerStop(Native);

    /// <summary>Battement.</summary>
    public event Action? Tick
    {
        add => On(Abi.EventTimeout, value);
        remove => Off(Abi.EventTimeout, value);
    }

    private static uint Milliseconds(TimeSpan t) => checked((uint)t.TotalMilliseconds);
}

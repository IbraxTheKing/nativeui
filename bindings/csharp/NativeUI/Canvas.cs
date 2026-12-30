namespace NativeUI;

/// <summary>Souris, doigt ou stylet dans une <see cref="Canvas"/>, en pixels logiques.</summary>
/// <param name="X">Abscisse dans la surface.</param>
/// <param name="Y">Ordonnée dans la surface.</param>
/// <param name="Button">Bouton concerné.</param>
/// <param name="Clicks">Nombre de clics : 2 pour un double-clic.</param>
public readonly record struct PointerEvent(double X, double Y, PointerButton Button, int Clicks);

/// <summary>Pour écrire un composant fait d'autres widgets. Il se place et se règle comme tout widget.</summary>
/// <example><code>
/// sealed class Setting : Component
/// {
///     public Switch Toggle { get; }
///
///     public Setting(string title) : this(title, new Switch()) { }
///
///     private Setting(string title, Switch toggle) : base(new Row(new Label(title), toggle)) => Toggle = toggle;
/// }
/// </code></example>
public abstract class Component : Widget
{
    /// <summary><paramref name="root"/> : le widget extérieur, qui contient les autres.</summary>
    protected Component(Widget root) : base(root.Native) { }
}

/// <summary>
/// Dessin d'une <see cref="Canvas"/>. Un tracé se compose (<see cref="Rect"/>, <see cref="MoveTo"/>…), puis
/// <see cref="Paint"/> le peint et en commence un autre. En pixels logiques, depuis le coin haut gauche.
/// </summary>
public sealed class Drawing : NativeObject
{
    internal Drawing() : base(Abi.DrawingCreate()) { }

    internal void Clear() => Abi.DrawingClear(Native);

    /// <summary>Commence une ligne.</summary>
    public Drawing MoveTo(double x, double y)
    {
        Abi.DrawingMoveTo(Native, x, y);
        return this;
    }

    /// <summary>Droite jusqu'au point donné.</summary>
    public Drawing LineTo(double x, double y)
    {
        Abi.DrawingLineTo(Native, x, y);
        return this;
    }

    /// <summary>Courbe de Bézier jusqu'à (x, y), par deux points de contrôle.</summary>
    public Drawing CubicTo(double x1, double y1, double x2, double y2, double x, double y)
    {
        Abi.DrawingCubicTo(Native, x1, y1, x2, y2, x, y);
        return this;
    }

    /// <summary>Arc de cercle, relié à ce qui précède. En radians : 0 à droite, dans le sens des aiguilles d'une montre.</summary>
    public Drawing Arc(double centerX, double centerY, double radius, double start, double sweep)
    {
        Abi.DrawingArc(Native, centerX, centerY, radius, start, sweep);
        return this;
    }

    /// <summary>Relie le dernier point au premier.</summary>
    public Drawing ClosePath()
    {
        Abi.DrawingClosePath(Native);
        return this;
    }

    /// <summary>Rectangle ; <paramref name="radius"/> : rayon des coins.</summary>
    public Drawing Rect(double x, double y, double width, double height, double radius = 0)
    {
        Abi.DrawingRect(Native, x, y, width, height, radius);
        return this;
    }

    /// <summary>Cercle.</summary>
    public Drawing Circle(double centerX, double centerY, double radius)
    {
        Abi.DrawingCircle(Native, centerX, centerY, radius);
        return this;
    }

    /// <summary>Peint l'intérieur et le trait du tracé ; null : sans.</summary>
    public Drawing Paint(Color? fill = null, Color? stroke = null, double strokeWidth = 1)
    {
        Abi.DrawingPaint(Native, fill, stroke, strokeWidth);
        return this;
    }

    /// <summary>
    /// Écrit une ligne dans la police de l'interface. <paramref name="horizontal"/> et <paramref name="vertical"/> :
    /// ce que (x, y) désigne dans le texte, son début, son milieu ou sa fin.
    /// </summary>
    public Drawing Text(
        double x, double y, string text, double size, Color color, bool bold = false, Align horizontal = Align.Start, Align vertical = Align.Center)
    {
        Abi.DrawingText(Native, x, y, text, size, bold, color, horizontal, vertical);
        return this;
    }

    /// <summary>Limite la suite du dessin à un rectangle, jusqu'à <see cref="PopClip"/>.</summary>
    public Drawing PushClip(double x, double y, double width, double height)
    {
        Abi.DrawingPushClip(Native, x, y, width, height);
        return this;
    }

    /// <summary>Lève la dernière limite.</summary>
    public Drawing PopClip()
    {
        Abi.DrawingPopClip(Native);
        return this;
    }
}

/// <summary>
/// Surface dessinée par le programme : la classe à étendre pour écrire son propre widget. Un constructeur
/// finit par <see cref="Update"/>, qui donne la première taille. La surface se tient en vie elle-même jusqu'à
/// sa destruction : une qui n'est jamais placée se détruit par <c>Dispose</c>. Provisoire, comme toute
/// l'interface 0.x.
/// </summary>
/// <example><code>
/// sealed class Gauge : Canvas
/// {
///     private double _value;
///
///     public Gauge() => Update();
///
///     public double Value { get => _value; set { _value = value; Update(); } }
///
///     protected override (int Width, int Height)? Measure(int width) => (120, 24);
///
///     protected override void Paint(Drawing drawing, int width, int height) =>
///         drawing.Rect(0, 0, width * Value, height, 4).Paint(new Color(53, 132, 228));
/// }
/// </code></example>
public class Canvas : Widget
{
    private Drawing? _drawing;
    private (int Width, int Height)? _measured;

    /// <summary>Crée une surface vide.</summary>
    public Canvas() : base(Abi.CanvasCreate()) => On(Abi.EventResized, Update);

    /// <summary>Dessine le contenu. Appelée quand la taille change et par <see cref="Update"/>.</summary>
    protected virtual void Paint(Drawing drawing, int width, int height) { }

    /// <summary>
    /// Taille dont le contenu a besoin, pour la largeur actuelle (0 au départ) ; null : celle de
    /// <c>MinimumSize</c>. La largeur rendue ne doit pas dépendre de celle reçue.
    /// </summary>
    protected virtual (int Width, int Height)? Measure(int width) => null;

    /// <summary>Mesure et dessine à nouveau : à appeler quand le contenu change.</summary>
    public void Update()
    {
        (int width, int height) = Size;
        if (Measure(width) is { } need && need != _measured)
        {
            _measured = need;
            Abi.WidgetSetMinimumSize(Native, need.Width, need.Height);
        }
        if (width == 0 || height == 0) return;
        _drawing ??= new Drawing();
        _drawing.Clear();
        Paint(_drawing, width, height);
        Abi.CanvasSetDrawing(Native, _drawing.Native);
    }

    /// <summary>Taille actuelle ; 0 tant que la surface n'est pas à l'écran.</summary>
    public (int Width, int Height) Size => Abi.CanvasSize(Native);

    /// <summary>Bouton enfoncé, ou doigt posé.</summary>
    public event Action<PointerEvent>? PointerDown
    {
        add => On(Abi.EventPointerDown, value, static e => e.Pointer);
        remove => Off(Abi.EventPointerDown, value);
    }

    /// <summary>Déplacement, bouton enfoncé ou non.</summary>
    public event Action<PointerEvent>? PointerMoved
    {
        add => On(Abi.EventPointerMoved, value, static e => e.Pointer);
        remove => Off(Abi.EventPointerMoved, value);
    }

    /// <summary>Bouton relâché.</summary>
    public event Action<PointerEvent>? PointerUp
    {
        add => On(Abi.EventPointerUp, value, static e => e.Pointer);
        remove => Off(Abi.EventPointerUp, value);
    }

    /// <summary>Le pointeur entre dans la surface.</summary>
    public event Action<PointerEvent>? PointerEntered
    {
        add => On(Abi.EventPointerEntered, value, static e => e.Pointer);
        remove => Off(Abi.EventPointerEntered, value);
    }

    /// <summary>Le pointeur sort de la surface.</summary>
    public event Action? PointerLeft
    {
        add => On(Abi.EventPointerLeft, value);
        remove => Off(Abi.EventPointerLeft, value);
    }

    /// <summary>Geste interrompu : <see cref="PointerUp"/> ne viendra pas.</summary>
    public event Action? PointerCancelled
    {
        add => On(Abi.EventPointerCancelled, value);
        remove => Off(Abi.EventPointerCancelled, value);
    }

    /// <summary>Molette ou défilement, en pixels.</summary>
    public event Action<(double X, double Y)>? Scrolled
    {
        add => On(Abi.EventScrolled, value, static e => e.Scroll);
        remove => Off(Abi.EventScrolled, value);
    }

    /// <summary>Touche qui n'écrit rien, ou raccourci : « Left », « Primary+C ».</summary>
    public event Action<string>? KeyPressed
    {
        add => On(Abi.EventKeyPressed, value, static e => e.Text);
        remove => Off(Abi.EventKeyPressed, value);
    }

    /// <summary>Texte tapé, déjà composé.</summary>
    public event Action<string>? TextInput
    {
        add => On(Abi.EventTextInput, value, static e => e.Text);
        remove => Off(Abi.EventTextInput, value);
    }

    /// <summary>Autre thème du système ; vrai s'il est sombre.</summary>
    public event Action<bool>? AppearanceChanged
    {
        add => On(Abi.EventAppearanceChanged, value, static e => e.Checked);
        remove => Off(Abi.EventAppearanceChanged, value);
    }
}

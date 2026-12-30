namespace NativeUI.Testing;

/// <summary>
/// Pour les tests : application sans affichage, avec une vraie boucle, et gestes simulés. Se relance, et se
/// recrée après <see cref="Application.Dispose"/>. Les gestes lèvent l'exception sortie d'un rappel. Sans
/// garantie de version.
/// </summary>
public sealed class HeadlessApplication : Application
{
    /// <summary>Crée l'application.</summary>
    public HeadlessApplication() : base(Abi.TestApplicationCreate("ax.ibr.nativeui.essais")) { }

    private static void Perform(Action gesture)
    {
        try
        {
            gesture();
        }
        finally
        {
            Rethrow();
        }
    }

    /// <summary>Clic.</summary>
    public static void Click(Widget widget) => Perform(() => Abi.TestClick(widget.Native));

    /// <summary>Saisie : le champ contient maintenant ce texte.</summary>
    public static void Type(Widget widget, string text) => Perform(() => Abi.TestType(widget.Native, text));

    /// <summary>Touche Entrée.</summary>
    public static void Activate(Widget widget) => Perform(() => Abi.TestActivate(widget.Native));

    /// <summary>Coche, décoche, déplie ou replie.</summary>
    public static void Toggle(Widget widget, bool isChecked) => Perform(() => Abi.TestToggle(widget.Native, isChecked));

    /// <summary>Règle un curseur ou un champ numérique.</summary>
    public static void SetValue(Widget widget, double value) => Perform(() => Abi.TestSetValue(widget.Native, value));

    /// <summary>Choisit un élément ; -1 : aucun.</summary>
    public static void Select(Widget widget, int position) => Perform(() => Abi.TestSelect(widget.Native, position));

    /// <summary>Choisit une commande de menu ou de barre, ou un bouton de dialogue.</summary>
    public static void InvokeAction(Widget widget, string id) => Perform(() => Abi.TestAction(widget.Native, id));

    /// <summary>Ferme une fenêtre ou un dialogue, comme l'utilisateur.</summary>
    public static void CloseByUser(Widget widget) => Perform(() => Abi.TestClose(widget.Native));

    /// <summary>Répond au plus ancien message ; <paramref name="text"/> pour une demande de texte.</summary>
    public static void AnswerDialog(int button, string? text = null) => Perform(() => Abi.TestAnswerDialog(button, text));

    /// <summary>Répond au plus ancien sélecteur de fichiers.</summary>
    public static void AnswerFiles(params string[] paths) => Perform(() => Abi.TestAnswerFiles(paths));

    /// <summary>Donne cette taille à une surface.</summary>
    public static void Resize(Canvas canvas, int width, int height) => Perform(() => Abi.TestCanvasResize(canvas.Native, width, height));

    /// <summary>Bouton enfoncé dans une surface.</summary>
    public static void PointerDown(Canvas canvas, double x, double y) => Perform(() => Abi.TestCanvasPointer(canvas.Native, Abi.EventPointerDown, x, y));

    /// <summary>Souris déplacée dans une surface.</summary>
    public static void PointerMove(Canvas canvas, double x, double y) => Perform(() => Abi.TestCanvasPointer(canvas.Native, Abi.EventPointerMoved, x, y));

    /// <summary>Bouton relâché dans une surface.</summary>
    public static void PointerUp(Canvas canvas, double x, double y) => Perform(() => Abi.TestCanvasPointer(canvas.Native, Abi.EventPointerUp, x, y));

    /// <summary>Touche, écrite comme un raccourci : « Left », « Primary+S ».</summary>
    public static void Key(Canvas canvas, string key) => Perform(() => Abi.TestCanvasKey(canvas.Native, key));

    /// <summary>Ce que montre une surface, une opération par ligne.</summary>
    public static string Drawing(Canvas canvas) => Abi.TestCanvasDrawing(canvas.Native);

    /// <summary>Provoque un défaut interne.</summary>
    public static void Panic() => Perform(() => Abi.TestPanic());
}

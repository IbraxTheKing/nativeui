namespace NativeUI;

/// <summary>Ce que tous les widgets savent faire.</summary>
public abstract class Widget : NativeObject
{
    private protected Widget(ObjectHandle handle) : base(handle) { }

    /// <summary>Visible ou caché.</summary>
    public bool Visible { set => Abi.WidgetSetVisible(Native, value); }

    /// <summary>Utilisable, ou grisé.</summary>
    public bool Enabled { set => Abi.WidgetSetEnabled(Native, value); }

    /// <summary>Bulle d'aide.</summary>
    public string Tooltip { set => Abi.WidgetSetTooltip(Native, value); }

    /// <summary>Marges extérieures.</summary>
    public Margins Margins { set => Abi.WidgetSetMargins(Native, value.Top, value.Right, value.Bottom, value.Left); }

    /// <summary>Prend la place disponible, en largeur et en hauteur.</summary>
    public (bool Horizontal, bool Vertical) Expand { set => Abi.WidgetSetExpand(Native, value.Horizontal, value.Vertical); }

    /// <summary>Placement dans la place donnée, en largeur et en hauteur.</summary>
    public (Align Horizontal, Align Vertical) Alignment { set => Abi.WidgetSetAlign(Native, value.Horizontal, value.Vertical); }

    /// <summary>Taille minimale, en pixels ; -1 : celle du système.</summary>
    public virtual (int Width, int Height) MinimumSize { set => Abi.WidgetSetMinimumSize(Native, value.Width, value.Height); }

    /// <summary>Largeur maximale, en pixels ; -1 : aucune.</summary>
    public int MaximumWidth { set => Abi.WidgetSetMaximumWidth(Native, value); }

    /// <summary>Opacité, de 0 à 1.</summary>
    public double Opacity { set => Abi.WidgetSetOpacity(Native, value); }

    /// <summary>Couleur du texte ; null : celle du système.</summary>
    public Color? Foreground { set => Abi.WidgetSetForeground(Native, value); }

    /// <summary>Couleur du fond ; null : celle du système.</summary>
    public Color? Background { set => Abi.WidgetSetBackground(Native, value); }

    /// <summary>Rayon des coins, en pixels.</summary>
    public int CornerRadius { set => Abi.WidgetSetCornerRadius(Native, value); }

    /// <summary>Matériau voulu ; le système donne celui qu'il a.</summary>
    public Material Material { set => Abi.WidgetSetMaterial(Native, value); }

    /// <summary>Nom pour les feuilles de style (<c>#nom</c>).</summary>
    public string Name { set => Abi.WidgetSetName(Native, value); }

    /// <summary>Style propre à ce widget : « margin: 4; tone: dim ».</summary>
    public string InlineStyle { set => Abi.WidgetSetStyle(Native, value); }

    /// <summary>Nom lu par les lecteurs d'écran.</summary>
    public string AccessibleName { set => Abi.WidgetSetAccessibleName(Native, value); }

    /// <summary>Description lue après le nom.</summary>
    public string AccessibleDescription { set => Abi.WidgetSetAccessibleDescription(Native, value); }

    /// <summary>Rôle pour les lecteurs d'écran. À donner avant l'affichage.</summary>
    public AccessibleRole AccessibleRole { set => Abi.WidgetSetAccessibleRole(Native, value); }

    /// <summary>Widget qui nomme celui-ci.</summary>
    public Widget AccessibleLabel { set => Abi.WidgetSetAccessibleLabel(Native, value.Native); }

    /// <summary>Menu du clic droit ; null l'enlève. Le choix arrive à <see cref="ActionInvoked"/>.</summary>
    public Menu? ContextMenu { set => Abi.WidgetSetContextMenu(Native, value?.Native ?? ObjectHandle.None); }

    /// <summary>Ajoute ou retire une classe de style (<c>.classe</c>).</summary>
    public void SetStyleClass(string name, bool on) => Abi.WidgetSetClass(Native, name, on);

    /// <summary>Retire le widget de son parent.</summary>
    public void RemoveFromParent() => Abi.WidgetRemoveFromParent(Native);

    /// <summary>Donne le focus clavier au widget.</summary>
    public void Focus() => Abi.WidgetFocus(Native);

    /// <summary>Le focus clavier est-il dans le widget ou son contenu ?</summary>
    public bool HasFocus => Abi.WidgetHasFocus(Native);

    /// <summary>Place dans la fenêtre ; une erreur si le widget n'est pas affiché.</summary>
    public Rect Bounds => Abi.WidgetBounds(Native);

    /// <summary>Le focus clavier entre dans le widget (vrai) ou en sort.</summary>
    public event Action<bool>? FocusChanged
    {
        add => On(Abi.EventFocusChanged, value, static e => e.Checked);
        remove => Off(Abi.EventFocusChanged, value);
    }

    /// <summary>Commande choisie dans son menu ou sa barre, par son identifiant.</summary>
    public event Action<string>? ActionInvoked
    {
        add => On(Abi.EventAction, value, static e => e.Text);
        remove => Off(Abi.EventAction, value);
    }
}

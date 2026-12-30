namespace NativeUI;

/// <summary>Couleur, chaque valeur de 0 à 255.</summary>
/// <param name="Red">Rouge.</param>
/// <param name="Green">Vert.</param>
/// <param name="Blue">Bleu.</param>
/// <param name="Alpha">Opacité : 0 transparent, 255 opaque.</param>
[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
public readonly record struct Color(byte Red, byte Green, byte Blue, byte Alpha = 255);

/// <summary>Place d'un widget dans sa fenêtre, en pixels logiques.</summary>
/// <param name="X">Bord gauche.</param>
/// <param name="Y">Bord haut.</param>
/// <param name="Width">Largeur.</param>
/// <param name="Height">Hauteur.</param>
[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
public readonly record struct Rect(double X, double Y, double Width, double Height);

/// <summary>Marges en pixels. Un seul nombre vaut pour les quatre côtés : <c>Margins = 12</c>.</summary>
/// <param name="Top">En haut.</param>
/// <param name="Right">À droite.</param>
/// <param name="Bottom">En bas.</param>
/// <param name="Left">À gauche.</param>
public readonly record struct Margins(int Top, int Right, int Bottom, int Left)
{
    /// <summary>La même marge des quatre côtés.</summary>
    public static implicit operator Margins(int all) => new(all, all, all, all);
}

/// <summary>Ligne de liste.</summary>
/// <param name="Title">Titre.</param>
/// <param name="Subtitle">Seconde ligne, plus discrète.</param>
/// <param name="Icon">Nom commun d'une icône, comme « folder ».</param>
public sealed record ListItem(string Title, string? Subtitle = null, string? Icon = null);

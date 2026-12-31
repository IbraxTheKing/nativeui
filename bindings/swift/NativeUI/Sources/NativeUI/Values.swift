/// Couleur, chaque valeur de 0 à 255.
public struct Color: Equatable, Hashable, Sendable {
    /// Rouge.
    public var red: UInt8
    /// Vert.
    public var green: UInt8
    /// Bleu.
    public var blue: UInt8
    /// Opacité : 0 transparent, 255 opaque.
    public var alpha: UInt8

    /// Crée une couleur, opaque par défaut.
    public init(red: UInt8, green: UInt8, blue: UInt8, alpha: UInt8 = 255) {
        (self.red, self.green, self.blue, self.alpha) = (red, green, blue, alpha)
    }
}

/// Place d'un widget dans sa fenêtre, en pixels logiques.
public struct Rect: Equatable, Hashable, Sendable {
    /// Bord gauche.
    public var x: Double
    /// Bord haut.
    public var y: Double
    /// Largeur.
    public var width: Double
    /// Hauteur.
    public var height: Double

    /// Crée un rectangle.
    public init(x: Double, y: Double, width: Double, height: Double) {
        (self.x, self.y, self.width, self.height) = (x, y, width, height)
    }
}

/// Un jour du calendrier, sans heure ni fuseau.
public struct CalendarDate: Equatable, Hashable, Sendable {
    /// Année.
    public var year: Int
    /// Mois, de 1 à 12.
    public var month: Int
    /// Jour, de 1 à 31.
    public var day: Int

    /// Crée une date.
    public init(year: Int, month: Int, day: Int) {
        (self.year, self.month, self.day) = (year, month, day)
    }

    /// Tout à 0 : aucune date.
    init?(_ year: Int32, _ month: Int32, _ day: Int32) {
        if year == 0 { return nil }
        self.init(year: Int(year), month: Int(month), day: Int(day))
    }
}

/// Ligne de liste.
public struct ListItem: Equatable, Hashable, Sendable {
    /// Titre.
    public var title: String
    /// Seconde ligne, plus discrète.
    public var subtitle: String?
    /// Nom commun d'une icône, comme « folder ».
    public var icon: String?

    /// Crée une ligne.
    public init(_ title: String, subtitle: String? = nil, icon: String? = nil) {
        (self.title, self.subtitle, self.icon) = (title, subtitle, icon)
    }
}

/// Souris, doigt ou stylet dans une ``Canvas``, en pixels logiques.
public struct PointerEvent: Equatable, Sendable {
    /// Abscisse dans la surface.
    public var x: Double
    /// Ordonnée dans la surface.
    public var y: Double
    /// Bouton concerné.
    public var button: PointerButton
    /// Nombre de clics : 2 pour un double-clic.
    public var clicks: Int

    /// Crée un événement, pour un test.
    public init(x: Double, y: Double, button: PointerButton, clicks: Int) {
        (self.x, self.y, self.button, self.clicks) = (x, y, button, clicks)
    }
}

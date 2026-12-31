// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.

/// Placement d'un widget dans la place qu'on lui donne.
public enum Align: Int32, CaseIterable, Sendable {
    /// Occupe tout l'espace.
    case fill = 0
    /// À gauche, ou en haut.
    case start = 1
    /// Au centre.
    case center = 2
    /// À droite, ou en bas.
    case end = 3
}

/// Direction d'une disposition ou de volets.
public enum Orientation: Int32, CaseIterable, Sendable {
    /// De gauche à droite.
    case horizontal = 0
    /// De haut en bas.
    case vertical = 1
}

/// Rôle typographique d'un texte.
public enum TextStyle: Int32, CaseIterable, Sendable {
    /// Texte courant.
    case body = 0
    /// Grand titre de page.
    case largeTitle = 1
    /// Titre.
    case title = 2
    /// Intertitre.
    case heading = 3
    /// Légende.
    case caption = 4
    /// Chiffres à chasse fixe.
    case numeric = 5
    /// Chasse fixe.
    case monospace = 6
    /// Très grands chiffres.
    case display = 7
    /// Texte secondaire en gras.
    case strong = 8
}

/// Ton d'un texte, d'une icône ou d'un message.
public enum Tone: Int32, CaseIterable, Sendable {
    /// Couleur ordinaire.
    case neutral = 0
    /// Couleur d'accent.
    case accent = 1
    /// Réussite.
    case success = 2
    /// Avertissement.
    case warning = 3
    /// Erreur.
    case error = 4
    /// Texte secondaire.
    case dim = 5
}

/// Apparence d'un bouton.
public enum ButtonStyle: Int32, CaseIterable, Sendable {
    /// Bouton ordinaire.
    case standard = 0
    /// Action principale.
    case accent = 1
    /// Sans fond.
    case flat = 2
    /// Action qui détruit des données.
    case destructive = 3
    /// En verre, là où le système en a.
    case glass = 4
    /// Lien.
    case link = 5
    /// Fond léger.
    case tonal = 6
}

/// Rôle d'un bouton de dialogue.
public enum ButtonRole: Int32, CaseIterable, Sendable {
    /// Bouton ordinaire.
    case normal = 0
    /// Action recommandée (Entrée).
    case `default` = 1
    /// Action qui perd des données.
    case destructive = 2
    /// Renonce (Échap).
    case cancel = 3
}

/// Gravité d'un message.
public enum DialogKind: Int32, CaseIterable, Sendable {
    /// Information.
    case info = 0
    /// Question.
    case question = 1
    /// Avertissement.
    case warning = 2
    /// Erreur.
    case error = 3
}

/// Ce que choisit un sélecteur de fichiers.
public enum FileDialogMode: Int32, CaseIterable, Sendable {
    /// Un fichier.
    case open = 0
    /// Plusieurs fichiers.
    case openMany = 1
    /// Un dossier.
    case folder = 2
    /// Où enregistrer.
    case save = 3
}

/// Apparence claire ou sombre.
public enum ColorScheme: Int32, CaseIterable, Sendable {
    /// Celui du système.
    case system = 0
    /// Toujours clair.
    case light = 1
    /// Toujours sombre.
    case dark = 2
}

/// Matériau voulu ; le système donne celui qu'il a.
public enum Material: Int32, CaseIterable, Sendable {
    /// Fond opaque.
    case solid = 0
    /// Verre (Liquid Glass, Acrylic).
    case glass = 1
    /// Verre très transparent.
    case clearGlass = 2
    /// Fond d'application (Mica).
    case surface = 3
    /// Barre latérale.
    case sidebar = 4
}

/// Rôle lu par les lecteurs d'écran.
public enum AccessibleRole: Int32, CaseIterable, Sendable {
    /// Conteneur sans sémantique propre.
    case generic = 0
    /// Décoratif.
    case presentation = 1
    /// Groupe.
    case group = 2
    /// Bouton.
    case button = 3
    /// Lien.
    case link = 4
    /// Image.
    case image = 5
    /// Titre de premier niveau.
    case heading = 6
    /// Liste.
    case list = 7
    /// Ligne d'une liste.
    case listItem = 8
    /// Alerte.
    case alert = 9
    /// Zone d'état.
    case status = 10
}

/// Une annonce attend, ou interrompt.
public enum Politeness: Int32, CaseIterable, Sendable {
    /// Quand il a fini sa phrase.
    case polite = 0
    /// Tout de suite.
    case assertive = 1
}

/// Système.
public enum Platform: Int32, CaseIterable, Sendable {
    /// Système que cette version de l'interface C ne connaît pas.
    case unknown = 0
    /// Linux, GTK 4 et libadwaita.
    case linux = 1
    /// Windows, WinUI 3.
    case windows = 2
    /// macOS, AppKit.
    case macos = 3
    /// Android.
    case android = 4
    /// iOS et iPadOS.
    case ios = 5
    /// Sans affichage :
    case headless = 6
}

/// Niveau de prise en charge.
public enum Support: Int32, CaseIterable, Sendable {
    /// Absente.
    case unsupported = 0
    /// Présente, avec une limite.
    case partial = 1
    /// Présente.
    case full = 2
}

/// Ce qu'un système sait faire ou non.
public enum Capability: Int32, CaseIterable, Sendable {
    /// Dialogues du système.
    case messageDialogs = 0
    /// Sélecteurs de fichiers.
    case fileDialogs = 1
    /// Écrire dans le presse-papiers.
    case clipboardWrite = 2
    /// Lire le presse-papiers.
    case clipboardRead = 3
    /// Ouvrir une adresse.
    case openUri = 4
    /// Flou natif derrière une fenêtre ou une surface.
    case nativeBlur = 5
    /// Notifications.
    case notifications = 6
    /// Corbeille.
    case trash = 7
    /// Montrer un fichier dans le gestionnaire de fichiers.
    case revealFile = 8
    /// Voir la fonction du même nom.
    case widgetBounds = 9
    /// Voir la fonction du même nom.
    case windowCapture = 10
    /// Menus contextuels.
    case contextMenus = 11
    /// Déposer des fichiers sur une fenêtre.
    case fileDrop = 12
    /// Voir la fonction du même nom.
    case windowFocus = 13
    /// Voir la fonction du même nom.
    case widgetFocus = 14
    /// Noms et rôles donnés aux lecteurs d'écran.
    case accessibility = 15
    /// Voir la fonction du même nom.
    case announcements = 16
    /// Voir la fonction du même nom.
    case suspendResume = 17
}

/// Sorte de champ de saisie.
public enum LineEditKind: Int32, CaseIterable, Sendable {
    /// Texte ordinaire.
    case text = 0
    /// Mot de passe, masqué.
    case password = 1
    /// Recherche.
    case search = 2
}

/// Forme d'un choix.
public enum ChoiceKind: Int32, CaseIterable, Sendable {
    /// Liste déroulante.
    case combo = 0
    /// Segments, tous visibles.
    case segmented = 1
}

/// Bouton de la souris.
public enum PointerButton: Int32, CaseIterable, Sendable {
    /// Aucun : simple survol.
    case none = 0
    /// Principal, gauche pour un droitier ; aussi le doigt et le stylet.
    case primary = 1
    /// Celui du milieu.
    case middle = 2
    /// Secondaire, droit pour un droitier.
    case secondary = 3
}

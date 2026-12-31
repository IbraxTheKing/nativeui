# Contrôles natifs par système

Ce que chaque élément de NativeUI devient sur les trois bureaux. Android et iOS ont leurs
propres pages : [android.md](android.md), [ios.md](ios.md). Pour atteindre l'objet
lui-même : [extensions-natives.md](extensions-natives.md).

## Fenêtre

| Élément            | Windows 11 (WinUI 3)                       | macOS (AppKit)                                     | GNOME (libadwaita)                         |
|--------------------|--------------------------------------------|----------------------------------------------------|--------------------------------------------|
| Barre latérale     | `NavigationView`                           | `NSSplitViewController` + source list              | `AdwOverlaySplitView` + `.navigation-sidebar` |
| Bouton de bascule  | ☰ dans la barre de titre → mode **compact** (icônes) | `toggleSidebar` dans la toolbar → **masquée** | `sidebar-show` dans la header bar → **masquée** |
| Matériau sidebar   | Mica Alt                                   | Liquid Glass flottant (26) / Vibrancy (≤ 15)       | aucun (fond Adwaita)                        |
| Titre de page      | en-tête de `NavigationView`                | titre de fenêtre + sous-titre                      | titre de la header bar du contenu           |
| Actions            | barre de titre / `CommandBar`              | `NSToolbarItem` à droite                           | boutons de header bar                       |
| Recherche          | `AutoSuggestBox` dans la barre de titre    | `NSSearchToolbarItem`                              | loupe + `GtkSearchBar` (Ctrl+F)             |
| Fenêtre étroite    | pane en superposition                      | sidebar repliée                                    | superposition sous 600 sp                   |
| Couleur d'accent   | celle du système                           | celle de l'utilisateur (jamais forcée)             | personnalisable par l'app                   |

## Matériaux : uniquement ceux qui existent

On exprime une intention ; la couche métier choisit le matériau **réel**
de la plateforme. Rien n'est émulé : sous GNOME, qui n'a pas de matériau
système, tout reste en apparence Adwaita.

| Intention    | macOS 26           | macOS ≤ 15         | Windows 11 | Windows 10 | GNOME |
|--------------|--------------------|--------------------|------------|------------|-------|
| `Glass`      | Liquid Glass       | Vibrancy           | Acrylic    | Acrylic    | Solid |
| `ClearGlass` | Liquid Glass Clear | Vibrancy HUD       | Acrylic    | Acrylic    | Solid |
| `Surface`    | Solid              | Solid              | Mica       | Solid      | Solid |
| `Sidebar`    | Liquid Glass       | Vibrancy Sidebar   | Mica Alt   | Acrylic    | Solid |

Règle commune aux trois guides de style : le verre est réservé à la couche
**navigation / flottante** (barres, panneaux posés sur le contenu). Les
cartes de contenu (`Card::new()`) prennent le style standard de l'OS.

## Textes

| Contrôle   | Windows 11 (WinUI 3)                          | macOS (AppKit)                                | GNOME (libadwaita)            |
|------------|-----------------------------------------------|-----------------------------------------------|-------------------------------|
| `RichText` | `TextBlock` + `Inlines` (`Bold`, `Italic`, `Hyperlink`), sélection native | `NSTextField` à texte attribué, sélectionnable | `GtkLabel` à balisage Pango, sélectionnable |

## Atelier

| Élément         | Windows 11 (WinUI 3)                         | macOS (AppKit)                                  | GNOME (libadwaita)                         |
|-----------------|----------------------------------------------|-------------------------------------------------|--------------------------------------------|
| `Splitter`      | `Grid` + poignée déplaçable (curseur ↔/↕)    | `NSSplitView` (séparateur fin)                  | `GtkPaned`                                 |
| `TabWidget`     | `TabView`                                    | barre d'onglets « recessed » + `NSTabView`      | `AdwTabBar` + `AdwTabView`                 |
| `Menu` + raccourcis | `MenuBar` sous la barre de titre, `KeyboardAccelerator` | barre de menus, `keyEquivalent` (⌘)   | menu principal ☰, `GtkShortcutController` |
| `Canvas`        | `UserControl` + `Canvas` XAML (`TextBlock` DirectWrite, éléments recyclés) | `NSView` dessinée (Core Text)   | widget GSK + Pango, `GtkIMMulticontext` |
| `clipboard`     | presse-papiers Win32 (texte Unicode)         | `NSPasteboard`                                  | `GdkClipboard`                             |

Le `Canvas` remonte la taille, les dimensions de la police (`CanvasMetrics`),
le thème sombre/clair et l'accent du système, souris (nombre de clics de
l'OS), molette en pixels, touches et texte saisi (accents, AltGr, touches
mortes). Limite actuelle : la composition des méthodes de saisie CJK n'est
reliée que sous GNOME et macOS, pas encore sous Windows.

## Formulaires, retours, bulles

| Widget          | Windows 11 (WinUI 3)                         | macOS (AppKit)                                  | GNOME (libadwaita)                         |
|-----------------|----------------------------------------------|-------------------------------------------------|--------------------------------------------|
| `Slider`        | `Slider`                                     | `NSSlider`                                      | `GtkScale`                                 |
| `NumberField`   | `NumberBox` (flèches en ligne)               | `NSTextField` + `NSStepper`                     | `GtkSpinButton`                            |
| `CheckBox`      | `CheckBox`                                   | `NSButton` case à cocher                        | `GtkCheckButton`                           |
| `DatePicker`    | `CalendarDatePicker`                         | `NSDatePicker`                                  | bouton + `GtkCalendar` en bulle            |
| `Expander`      | `Expander`                                   | triangle de divulgation                         | `AdwExpanderRow`                           |
| `TreeView`      | `ListView` en retrait, chevrons, glisser-déposer | `NSTableView` en retrait, glisser-déposer   | `GtkListView` + `GtkTreeListModel`         |
| `FlowLayout`    | `Grid` disposée en lignes repliées           | lignes `NSStackView` refaites à la largeur      | `GtkFlowBox`                               |
| `Overlay`       | `Grid` à une cellule                         | `NSView` superposée                             | `GtkOverlay`                               |
| `InfoBar`       | `InfoBar`                                    | `NSBox` teintée                                 | `AdwBanner` / bandeau                      |
| `Spinner`       | `ProgressRing`                               | `NSProgressIndicator` tournant                  | `AdwSpinner`                               |
| `Dialog`        | `ContentDialog` à contenu libre              | feuille (`beginSheet`)                          | `AdwDialog`                                |
| `Popover`       | `Flyout`                                     | `NSPopover`                                     | `GtkPopover`                               |
| message éphémère (`MainWindow::toast`) | `InfoBar` en bas de fenêtre | bandeau en bas de fenêtre                 | `AdwToast`                                 |
| menus contextuels, boutons à menu | `MenuFlyout` (icônes, coches, rouge) | `NSMenu`                                  | `GtkPopoverMenu`                           |

Les tracés d'un `Canvas` (`Drawing`) passent par `XamlReader` et `Path` sous WinUI, `NSBezierPath` et
`NSGradient` sous AppKit, Cairo sous GTK.

Sous Windows, les interfaces absentes des liaisons générées (`Slider`,
`NumberBox`, `CalendarDatePicker`, `Expander`, `InfoBar`, `Flyout`,
notifications…) sont décrites à la main dans `src/bindings_ext.rs`, au
même format minimal, par `tools/handbind/gen.py` (IID et ordre des tables
virtuelles repris des métadonnées publiées).

## Animations

Chaque backend garde les transitions de son système, et toutes se coupent
quand l'utilisateur réduit les animations :

| Transition              | Windows (WinUI 3)                        | macOS (AppKit)                         | GNOME (libadwaita)              |
|-------------------------|------------------------------------------|----------------------------------------|---------------------------------|
| Changement de page      | entrée Fluent (fondu + glissement)       | immédiat, comme les apps Apple         | fondu enchaîné (`GtkStack`)     |
| Barre latérale          | `NavigationView`                         | `NSSplitView`                          | `AdwOverlaySplitView`           |
| Liste vivante (`ListView<T>`) | ajout/retrait + glissement des voisins | fondu + voisins qui glissent           | fondu                           |
| Interrupteurs, boutons… | natifs                                   | natifs                                 | natifs                          |

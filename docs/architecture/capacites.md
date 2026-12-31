# Capacités et fonctionnalités non prises en charge

Règle : **aucune dégradation silencieuse**. Ce document décrit le contrat
introduit en phase 1 (fiche d'évolution, § 3).

## Trois catégories

| Catégorie | Sens | Exemples (`Capability::…`) |
|---|---|---|
| **Core** | Garantie par l'API commune sur chaque plateforme officielle. Un backend officiel qui ne la fournit pas est non conforme (`Capabilities::missing_core()`). | `Widgets`, `Windows`, `MessageDialogs`, `FileDialogs`, `ClipboardWrite`, `ClipboardRead`, `OpenUri`, `SystemAppearance`, `Timers`, `Canvas` |
| **Platform** | Dépend du système, de sa version ou du backend : à interroger. | `NativeBlur`, `SystemNotifications`, `Trash`, `RevealInFileManager`, `WidgetBounds`, `WindowCapture`, `CanvasIme`, `NativeAnimations`, `AdaptiveSidebar`, `ContextMenus`, `FileDrop`, `RichText`, `WindowFocusEvents`, `FocusEvents`, `Printing`, `Share`, `GlobalShortcuts`, `FileDrag`, `AccessibilityInspection`, `AppSuspendResume`, `ViewportEvents`, `IncrementalLists`, `Accessibility`, `AccessibilityAnnouncements`, `SwipeNavigation`, et pour le mobile `ScreenMetrics`, `Touch`, `SoftKeyboard`, `OrientationLock`, `Permissions` |
| **Native** | Seulement par une extension propre à la plateforme. | `NativeHandles` |

`Capability::tier()` donne la catégorie, `Capability::ALL` la liste complète.

## Niveaux de prise en charge

```rust
pub enum Support {
    Supported,
    Partial { note },       // disponible, avec des limites décrites
    Unsupported { reason }, // indisponible
    NativeOnly { note },    // possible seulement par une extension native
}
```

Le backend actif déclare ses capacités dans `Backend::capabilities()`
(`Capabilities::features`). Une capacité qu'il ne déclare pas vaut
`Unsupported { reason: "non déclarée par le backend" }`. Seule exception :
`NativeBlur`, déduit des matériaux déclarés si le backend ne le précise pas.

```rust
let caps = app.capabilities();
if caps.supports(Capability::NativeBlur) { /* … */ }
match caps.support(Capability::CanvasIme) {
    Support::Partial { note } => eprintln!("IME limité : {note}"),
    _ => {}
}
caps.require(Capability::Trash, "supprimer")?; // Err(Unsupported) explicite
```

## Erreurs explicites

Les services du système renvoient `PlatformResult<T>` :

```rust
pub enum PlatformError {
    Unsupported(Unsupported), // la fonctionnalité n'existe pas : rien n'a été fait
    Failed(String),           // elle existe, mais le système a échoué ou refusé
}
```

Concerné : presse-papiers, dialogues, sélecteurs de fichiers, corbeille,
« afficher dans le gestionnaire de fichiers », ouverture d'adresse,
notifications, capture de fenêtre, `Widget::bounds()`. Pour une méthode à
callback (`show_dialog`, `request_text`…), `Err` garantit que le callback ne
sera **jamais** appelé.

## Trait `Backend` : méthodes par défaut

| Méthode | Par défaut |
|---|---|
| `appearance` | **obligatoire** (capacité Core) |
| `grab_to_png`, `set_clipboard_text`, `request_clipboard_text`, `show_dialog`, `show_file_dialog`, `move_to_trash`, `reveal_in_file_manager`, `bounds`, `open_uri`, `notify`, `announce` | `Err(PlatformError::Unsupported)` avec la capacité concernée |
| `locale` | neutre et documenté : `LANG` du processus, sinon « en » |

## Mutations inapplicables

Une `Mutation` ne renvoie pas de résultat. Quand un backend reçoit une
propriété qu'il ne sait pas appliquer à un type de widget, il appelle
`report_unsupported_prop(platform, kind, &prop)` au lieu de l'ignorer :

- premier signalement de chaque cas écrit sur `stderr` ;
- liste consultable : `nativeui::unsupported_reports()` ;
- `NATIVEUI_STRICT=1` : panique immédiate (CI, développement d'un backend).

## Déclarations actuelles des backends

✅ `Supported` · ◐ `Partial` · ❌ `Unsupported` · ↕ selon la version du système.

La suite de conformité relit ce tableau sur chaque système et échoue s'il ne dit
pas la même chose que le backend (`nativeui_conformance::check_documented`).

| Capacité | GTK 4 | WinUI 3 | AppKit | Android | UIKit |
|---|---|---|---|---|---|
| `Widgets` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `Windows` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `MessageDialogs` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `FileDialogs` | ✅ | ✅ | ✅ | ◐ | ◐ |
| `ClipboardWrite` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `ClipboardRead` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `OpenUri` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `SystemAppearance` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `Timers` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `Canvas` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `NativeBlur` | ❌ | ↕ | ✅ | ❌ | ✅ |
| `SystemNotifications` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `Trash` | ✅ | ✅ | ✅ | ❌ | ❌ |
| `RevealInFileManager` | ✅ | ✅ | ✅ | ❌ | ❌ |
| `WidgetBounds` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `WindowCapture` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `CanvasIme` | ✅ | ◐ | ✅ | ✅ | ✅ |
| `NativeAnimations` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `AdaptiveSidebar` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `ContextMenus` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `FileDrop` | ✅ | ✅ | ✅ | ◐ | ◐ |
| `RichText` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `WindowFocusEvents` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `ViewportEvents` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `IncrementalLists` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `Accessibility` | ✅ | ◐ | ◐ | ✅ | ✅ |
| `AccessibilityAnnouncements` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `AppSuspendResume` | ❌ | ❌ | ❌ | ✅ | ✅ |
| `ScreenMetrics` | ❌ | ❌ | ❌ | ✅ | ✅ |
| `Touch` | ❌ | ❌ | ❌ | ✅ | ✅ |
| `SoftKeyboard` | ❌ | ❌ | ❌ | ✅ | ✅ |
| `OrientationLock` | ❌ | ❌ | ❌ | ✅ | ✅ |
| `Permissions` | ❌ | ❌ | ❌ | ✅ | ✅ |
| `NativeHandles` | ✅ | ✅ | ✅ | ✅ | ✅ |
| `SwipeNavigation` | ✅ | ✅ | ✅ | ❌ | ❌ |
| `FocusEvents` | ✅ | ✅ | ✅ | ✅ | ◐ |
| `Printing` | ✅ | ◐ | ✅ | ✅ | ✅ |
| `Share` | ❌ | ◐ | ✅ | ◐ | ✅ |
| `GlobalShortcuts` | ◐ | ✅ | ✅ | ❌ | ❌ |
| `FileDrag` | ✅ | ✅ | ✅ | ◐ | ✅ |
| `AccessibilityInspection` | ❌ | ✅ | ✅ | ✅ | ◐ |

Limites et raisons, telles que les backends les donnent :

- WinUI 3, `NativeBlur` ↕ : Mica et Acrylic, selon la version de Windows et la
  carte graphique ; déduit des matériaux déclarés.
- Android, `FileDialogs` ◐ : ouverture seulement : le fichier choisi est copié dans le cache de l'application ; ni dossier, ni enregistrement.
- UIKit, `FileDialogs` ◐ : ouverture seulement : iOS donne une copie du fichier choisi ; ni dossier, ni enregistrement.
- GTK 4, `NativeBlur` ❌ : GNOME ne propose pas de matériau translucide.
- Android, `NativeBlur` ❌ : Android réserve le flou de fenêtre à certains appareils.
- Android, `Trash` ❌ : Android n'a pas de corbeille pour les chemins de fichiers.
- UIKit, `Trash` ❌ : iOS n'a pas de corbeille pour les chemins de fichiers.
- Android, `RevealInFileManager` ❌ : Android n'a pas de gestionnaire de fichiers commun.
- UIKit, `RevealInFileManager` ❌ : iOS ne permet pas d'ouvrir Fichiers sur un chemin.
- WinUI 3, `Printing` ◐ : remis à l'application PDF par défaut, qui imprime sans dialogue.
- GTK 4, `Share` ❌ : les bureaux Linux n'ont pas de feuille de partage.
- WinUI 3, `Share` ◐ : absente de certaines éditions, dont Windows Server : `share` rend alors une erreur.
- Android, `Share` ◐ : un fichier demande de déclarer `ax.ibr.nativeui.SharedFiles` dans le manifeste ; ni dossier.
- GTK 4, `GlobalShortcuts` ◐ : par le portail du bureau (GNOME 48, KDE Plasma) ; l'utilisateur donne son accord et choisit les touches.
- Android, `GlobalShortcuts` ❌ : Android ne donne pas le clavier aux applications en arrière-plan.
- UIKit, `GlobalShortcuts` ❌ : iOS ne donne pas le clavier aux applications en arrière-plan.
- WinUI 3, `Accessibility` ◐ : états coché, déplié, sélectionné et occupé d'une vue dessinée lus en texte (`ItemStatus`), sans motif d'automatisation.
- AppKit, `Accessibility` ◐ : `AccessibleHidden` ne retire que la vue (pas son sous-arbre).
- GTK 4, `AccessibilityInspection` ❌ : GTK ne relit pas ses propriétés ; l'arbre est lu de l'extérieur, par le bus AT-SPI (`tests/atspi.rs`).
- Android, `FileDrag` ◐ : après un appui long ; demande de déclarer `ax.ibr.nativeui.SharedFiles` dans le manifeste ; ni dossier.
- WinUI 3, `CanvasIme` ◐ : texte final seulement : composition (CoreTextEditContext) non reliée.
- UIKit, `FocusEvents` ◐ : champs et vues dessinées ; les autres contrôles n'ont pas de focus clavier que l'application puisse lire.
- UIKit, `AccessibilityInspection` ◐ : les contrôles d'UIKit ne se décrivent que si une aide technique (VoiceOver, un inspecteur) est active.
- Android, `FileDrop` ◐ : fichiers copiés dans le cache de l'application ; les lignes d'une liste ne se glissent pas.
- UIKit, `FileDrop` ◐ : fichiers copiés dans le dossier temporaire de l'application ; les lignes d'une liste ne se glissent pas.

Le niveau de validation de chaque backend est dans
[conformite.md](conformite.md#états-de-validation--121).

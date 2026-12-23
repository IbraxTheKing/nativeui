# Capacités et fonctionnalités non prises en charge

Règle : **aucune dégradation silencieuse**. Ce document décrit le contrat
introduit en phase 1 (fiche d'évolution, § 3).

## Trois catégories

| Catégorie | Sens | Exemples (`Capability::…`) |
|---|---|---|
| **Core** | Garantie par l'API commune sur chaque plateforme officielle. Un backend officiel qui ne la fournit pas est non conforme (`Capabilities::missing_core()`). | `Widgets`, `Windows`, `MessageDialogs`, `FileDialogs`, `ClipboardWrite`, `ClipboardRead`, `OpenUri`, `SystemAppearance`, `Timers`, `Canvas` |
| **Platform** | Dépend du système, de sa version ou du backend : à interroger. | `NativeBlur`, `SystemNotifications`, `Trash`, `RevealInFileManager`, `WidgetBounds`, `WindowCapture`, `CanvasIme`, `NativeAnimations`, `AdaptiveSidebar`, `ContextMenus`, `FileDrop`, `RichText`, `WindowFocusEvents`, `AppSuspendResume`, `ViewportEvents`, `IncrementalLists`, `Accessibility`, `AccessibilityAnnouncements`, et pour le mobile `ScreenMetrics`, `Touch`, `SoftKeyboard`, `OrientationLock`, `Permissions` |
| **Native** | Seulement par une extension propre à la plateforme (phase 4). | `NativeHandles` |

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

| Capacité | GTK 4 | WinUI 3 | AppKit |
|---|---|---|---|
| Core (toutes) | ✅ | ✅ | ✅ |
| `NativeBlur` | ❌ GNOME n'en propose pas | ✅ Mica / Acrylic | ✅ Vibrancy / Liquid Glass |
| `SystemNotifications` | ✅ | ✅ | ✅ |
| `Trash`, `RevealInFileManager` | ✅ | ✅ | ✅ |
| `WidgetBounds` | ✅ | ❌ pas encore | ❌ pas encore |
| `WindowCapture` | ✅ | ✅ | ✅ |
| `CanvasIme` | ✅ | ◐ texte final seulement | ◐ texte final seulement |
| `NativeAnimations` | ✅ | ✅ | ◐ changement de page instantané |
| `AdaptiveSidebar`, `ContextMenus`, `FileDrop`, `RichText` | ✅ | ✅ | ✅ |
| `ViewportEvents`, `IncrementalLists` | ✅ | ✅ | ✅ |
| `Accessibility` | ✅ | ◐ rôle par `LocalizedControlType`, états des contrôles natifs seulement | ◐ `AccessibleHidden` sur la vue seule ; occupé/invalide non exposés |
| `AccessibilityAnnouncements` | ✅ | ✅ | ✅ |
| `WindowFocusEvents`, `AppSuspendResume` | ❌ | ❌ | ❌ |
| `NativeHandles` | ❌ (phase 4) | ❌ | ❌ |
| **Validation** (§ 12.1) | `Conformance` (15/15) | `Conformance` (14/15, 1 sauté) | `Conformance` (14/15, 1 sauté) |

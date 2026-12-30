# Extensions natives

Quand l'API commune ne couvre pas un besoin, une application peut atteindre
l'objet du toolkit derrière un widget NativeUI. C'est un accès **explicite** :
il passe par `nativeui::native::<toolkit>`, un module compilé seulement sur le
système concerné. Un appel propre à une plateforme se voit donc à la lecture,
et l'API commune n'en porte aucune trace.

| Module | Système | Fonctions | Objets rendus |
|---|---|---|---|
| `nativeui::native::gtk` | Linux | `widget`, `focus_widget`, `window` | `gtk::Widget`, `adw::Window` |
| `nativeui::native::winui` | Windows | `element`, `window`, `hwnd` | `IInspectable`, `HWND` (`isize`) |
| `nativeui::native::appkit` | macOS | `view`, `focus_view`, `window` | `Retained<NSView>`, `Retained<NSWindow>` |
| `nativeui::native::android` | Android | `with_activity`, `with_view` | `JObject`, le temps d'un appel |
| `nativeui::native::uikit` | iOS | `view`, `window`, `top_controller` | `Retained<UIView>`, `Retained<UIWindow>`, `Retained<UIViewController>` |

`widget` / `view` rend l'objet inséré chez le parent ; `focus_…` rend celui
qui reçoit la saisie, parfois à l'intérieur (la `GtkTextView` d'un `TextEdit`).

## Exemple

```rust
let label = Label::new("Total");

#[cfg(target_os = "linux")]
{
    use nativeui::native::gtk::{self, gtk::prelude::*};
    gtk::widget(&label)?.add_css_class("numeric");
}

#[cfg(target_os = "macos")]
{
    use nativeui::native::appkit;
    appkit::window(&window)?.setMovableByWindowBackground(true);
}
```

Les crates du toolkit (`gtk`, `adw`, `objc2*`, `windows_core`, `jni`) sont
réexportées par chaque module : les utiliser garantit la même version que le
backend. Sous Windows, `cast` convertit l'`IInspectable` vers les liaisons
WinUI de l'application.

## Placer une vue native

`embed` fait l'inverse : il place dans l'interface une vue que l'application a créée,
pour un contrôle du système que NativeUI n'a pas (carte, lecteur vidéo, calendrier).
Le résultat, `NativeView`, est un widget comme un autre.

| Module | Reçoit | Taille naturelle |
|---|---|---|
| `gtk::embed` | un `gtk::Widget` sans parent | celle du widget |
| `winui::embed` | un `UIElement` sans parent, en `IInspectable` | celle de l'élément |
| `appkit::embed` | une `NSView` sans parent | Auto Layout, `intrinsicContentSize` |
| `android::embed` | une fonction qui crée la vue avec l'activité | `onMeasure` |
| `uikit::embed` | une `UIView` sans parent | `sizeThatFits:` |

La vue reste à l'application, avec ses événements. Détruire le widget la retire de
l'écran. Exemple complet, avec repli sur un contrôle commun :
[`vue_native.rs`](../../crates/nativeui/examples/vue_native.rs).

## Règles

1. **Thread.** Uniquement sur le thread UI, comme tout NativeUI. Depuis un
   autre thread, passer par un canal.
2. **Durée de vie.** Les objets rendus sont des références comptées (GObject,
   COM, Objective-C), jamais des pointeurs nus : les garder ne provoque pas
   d'accès invalide. Mais NativeUI peut retirer ou détruire l'objet avec son
   widget ; le redemander plutôt que le conserver. Un `HWND` n'est pas une
   référence : il n'est valable que tant que la fenêtre existe.
3. **Propriétés gérées par NativeUI.** Une propriété déjà posée par l'API
   commune peut être réécrite à la prochaine mise à jour. Une extension sert à
   ce que NativeUI ne règle pas.
   Sous Android, la vue est même recréée quand le thème change : d'où les
   fonctions `with_…`, qui ne la prêtent que le temps d'un appel.
4. **Arborescence.** Ne pas déplacer, détruire ni reparenter un objet rendu par
   NativeUI.

## Erreurs

| Situation | Résultat |
|---|---|
| Backend sans extension native (tests, autre système) | `PlatformError::Unsupported`, capacité `NativeHandles` |
| Widget détruit | `PlatformError::Failed` |

`nativeui::native::available()` répond sans rien demander d'autre.

## Pour un backend tiers

Redéfinir `Backend::native()` pour renvoyer `Some(self)`, déclarer
`Capability::NativeHandles` et offrir des méthodes publiques qui rendent des
références comptées à partir d'un `WidgetId`. Pour `embed`, le
backend crée un emplacement vide pour `WidgetKind::Native`. La suite de conformité vérifie
que la déclaration et la méthode concordent (cas `extensions_natives`).

Ces modules suivent les versions des toolkits : ils sont **expérimentaux** au
sens de [stabilite-api.md](stabilite-api.md).

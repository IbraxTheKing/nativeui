# Objets natifs

Quand NativeUI n'a pas ce qu'il faut, ces modules donnent l'objet du système derrière un widget, et placent un contrôle du système dans l'interface.

| Système | Module | Fonctionnalité Cargo | Lire | Placer |
|---|---|---|---|---|
| Linux | `native::gtk` | `native-gtk` | `widget`, `window` | `embed` |
| Windows | `native::winui` | `native-winui` | `element`, `window`, `hwnd` | `embed` |
| macOS | `native::appkit` | `native-appkit` | `view`, `window` | `embed` |
| Android | `native::android` | `native-android` | `with_view`, `with_activity` | `embed` |
| iOS | `native::uikit` | `native-uikit` | `view`, `window` | `embed` |

Chaque module n'existe que sur son système :

```rust,ignore
#[cfg(target_os = "linux")]
fn level(value: f64) -> PlatformResult<nativeui::native::NativeView> {
    use nativeui::native::gtk::{self, gtk::LevelBar};
    let bar = LevelBar::for_interval(0.0, 5.0);
    bar.set_value(value);
    gtk::embed(&bar)
}
```

Un `NativeView` est un widget : il se place, se cache et se détruit comme les autres. Exemple complet : [`vue_native.rs`](../../../crates/nativeui/examples/vue_native.rs).

Ces fonctions rendent des types des bibliothèques du système (`gtk4`, `objc2`, `windows`, `jni`), dont les versions suivent [d'autres règles](../../architecture/stabilite-api.md) que le reste. Ne pas changer par ce chemin ce que NativeUI règle déjà : il réécrirait par-dessus. Le détail : [Extensions natives](../../architecture/extensions-natives.md).

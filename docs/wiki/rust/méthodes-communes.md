# Méthodes communes

Tout ce qui se place dans une interface implémente `Widget`. `WidgetExt`, importé par le `prelude`, donne à chacun les mêmes méthodes : taille, place, visibilité, style, focus, menus, accessibilité.

```rust,no_run
use nativeui::prelude::*;

let field = LineEdit::new();
field.set_hexpand(true);                       // prend la largeur libre
field.set_maximum_width(480);
field.set_margins(Margins::new(8, 12, 8, 12)); // haut, droite, bas, gauche
field.set_tool_tip("Nom du projet");
field.set_accessible_name("Nom du projet");
field.set_focus();
```

### Place et taille

Un widget prend sa taille naturelle. Ce qui reste de la place va à ceux qui l'ont demandée avec `set_hexpand` ou `set_vexpand` ; `set_alignment` les range dans la leur. Il n'y a pas de coordonnées à calculer. Les règles exactes : [Mise en page](../../architecture/mise-en-page.md).

### Suivre une propriété

```rust,no_run
use nativeui::prelude::*;

let logged_in = Property::new(false);
let panel = VBoxLayout::new();
let sign_in = PushButton::new("Se connecter");
panel.bind_visible(&logged_in);
sign_in.bind_enabled(&logged_in.map(|yes| !yes));
```

### Durée de vie

- Un widget est une **poignée** : le cloner désigne le même.
- Il vit tant que son parent le tient. Le retirer d'une disposition ne le détruit pas ; `delete_later` le détruit avec ses enfants.
- `own` attache un abonnement à un widget : il s'arrête avec lui.

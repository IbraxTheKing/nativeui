# Apparence

Par défaut, une application suit le système : clair ou sombre, couleur d'accent, police, effets de transparence, contraste élevé, animations réduites. Rien n'est à écrire pour cela.

### Laisser choisir l'utilisateur

```rust,no_run
use nativeui::prelude::*;

set_color_scheme(ColorScheme::Dark);              // System pour y revenir
set_accent_color(Some(Color::hex("#0f7b6c")));    // None : celui du système
```

### Matériaux

Un matériau est la matière d'un fond. On demande une intention ; chaque système prend la sienne, et une couleur unie là où il n'en a pas.

```rust,no_run
use nativeui::prelude::*;

let window = MainWindow::new();
let got = window.set_material(Material::Sidebar);
println!("obtenu : {got:?}");

// L'ordre de préférence peut aussi être donné : le premier disponible l'emporte.
window.set_material(Material::Prefer(vec![
    NativeMaterial::LiquidGlass(GlassStyle::Regular),
    NativeMaterial::Mica,
    NativeMaterial::Solid,
]));
```

### La même allure sur tous les systèmes

`set_look` choisit des icônes et des polices communes. Les contrôles restent natifs. À appeler **avant** `Application::new`.

```rust,no_run
use nativeui::prelude::*;

set_look(Look { icon_set: IconSet::Bundled, ..Default::default() });
let app = Application::new("org.exemple.marque");
```

Pour des couleurs et des dimensions propres à l'application, employer les [styles et thèmes](../../guides/themes.md). Le choix entre allure du système et allure commune est discuté dans [Vues et styles](../../vues-et-styles.md#apparence-commune-à-tous-les-os).

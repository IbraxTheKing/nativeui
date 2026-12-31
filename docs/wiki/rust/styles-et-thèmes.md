# Styles et thèmes

Un style `.nuis` règle les propriétés natives d'une application à partir d'un fichier texte. Un thème est un style avec un nom, que l'utilisateur peut choisir et remplacer.

```rust,no_run
use nativeui::prelude::*;
use nativeui::{theme, Theme};

# fn main() -> Result<(), Box<dyn std::error::Error>> {
nativeui::markup::set_style("app", "
    $espace: 12;
    VBox.page { spacing: $espace; padding: 24; }
    Label.titre { text-style: title; }
")?;

let night = Theme::parse(r##"
    @theme { name: "Nuit bleue"; scheme: dark; accent: #4a6fd0; }
    Card { background: #1f2335; corner-radius: 14; }
"##)?;
night.apply();
println!("{:?}", theme::current().get().map(|t| t.name));
theme::reset();
# Ok(()) }
```

La référence de toutes les propriétés est dans [Styles .nuis](../../vues-et-styles.md#styles-nuis), le guide complet dans [Thèmes](../../guides/themes.md). Le bas de cette page sert surtout aux outils qui lisent des styles.

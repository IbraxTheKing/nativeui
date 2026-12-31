# Vues

Une vue `.nuiv` décrit une interface dans un fichier texte. Elle crée les mêmes widgets natifs que le code Rust, et se recharge sans recompiler pendant le développement.

```rust,no_run
use nativeui::prelude::*;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let app = Application::new("org.exemple.vue");
let view = View::parse(r#"
    <VBox spacing="12" padding="24">
        <Label text-style="title">Compte</Label>
        <LineEdit id="name" placeholder="Prénom" bind:text="user.name"/>
        <Button id="save" style="button-style: accent" on:click="save">Enregistrer</Button>
    </VBox>
"#)?;

let name = Property::new(String::new());
view.bind("user.name", &name)?;                      // bind:text dans la vue
view.on("save", move |_| println!("enregistré : {}", name.get()));

let save: PushButton = view.get("save");             // retrouver un widget par son id
save.set_tool_tip("Enregistrer le compte");

let window = MainWindow::new();
window.set_central_widget(&view);
window.show();
app.exec();
# Ok(()) }
```

Dans une application, la vue est un fichier embarqué avec `View::from_source(include_ui!("ui/compte.nuiv"))`. Lancée avec `NATIVEUI_HOT_RELOAD=1`, l'application relit le fichier à chaque enregistrement.

La liste des éléments, de leurs attributs et de leurs événements est dans [Éléments .nuiv](../../vues-et-styles.md). Les outils de vérification et d'aperçu : [Outils](../../architecture/outils.md).

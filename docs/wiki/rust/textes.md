# Textes

On choisit un **rôle** (`TextStyle::Title`) et un **sens** (`Tone::Error`), pas une taille ni une couleur : la police, la taille et la teinte viennent du système et suivent les réglages de l'utilisateur.

| Je veux montrer… | J'utilise |
|---|---|
| un texte court | `Label` |
| un paragraphe avec du gras, des liens, du code | `RichText` |
| un document Markdown | `Markdown` |
| un état ou un compte | `Badge` |

```rust,no_run
use nativeui::prelude::*;

let title = Label::styled("Sauvegardes", TextStyle::Title);

let state = Label::new("Dernière copie : hier");
state.set_tone(Tone::Dim);

let path = Label::new("/home/camille/Documents/Projets/2026/rapport-final.pdf");
path.set_elided(true);              // coupé par « … » au lieu d'élargir la fenêtre
path.set_hexpand(true);

let count = Property::new(3);
let label = Label::new("");
label.bind(&count, |n| format!("{n} fichier(s)"));
```

### Texte riche

```rust,no_run
use nativeui::prelude::*;

let help = RichText::from_markdown("Lire **d'abord** le [guide](https://github.com/IbraxTheKing/nativeui/wiki).");
help.set_selectable(true);
```

### Markdown, même en flux

Rappeler `set_markdown` avec un texte plus long ne recrée que le dernier bloc : la réponse d'un modèle peut s'afficher au fil de l'eau.

```rust,no_run
use nativeui::prelude::*;

let answer = Markdown::new();
answer.set_code_actions(vec![("insert".into(), "Insérer".into(), Some(StandardIcon::Add))]);
answer.code_action().connect(|(action, code)| println!("{action} : {code}"));
answer.set_markdown("## Résultat\n\n```rust\nlet x = 1;\n```\n");
```

`RichText::set_markdown` et `Markdown` demandent la fonctionnalité Cargo `markdown`, active par défaut.

# Dessin

`Canvas` donne une surface à dessiner et reçoit la souris, le toucher et le clavier. À réserver à ce qu'aucun contrôle natif ne sait montrer : un graphique, un plan, un éditeur.

```rust,no_run
use nativeui::prelude::*;

let canvas = Canvas::new();
canvas.set_minimum_size(200, 120);
canvas.set_accessible_role(AccessibleRole::Image);
canvas.set_accessible_name("Avancement : 70 %");

canvas.on_draw({
    let canvas = canvas.clone();
    move |width, height| {
        let look = canvas.appearance();
        let ink = if look.dark { Color::rgb(255, 255, 255) } else { Color::rgb(30, 30, 30) };
        let mut d = Drawing::new();
        d.fill(Path::rounded_rect(Rect::new(8.0, 8.0, (width - 16.0) * 0.7, 24.0), 6.0), look.accent);
        d.stroke(Path::rounded_rect(Rect::new(8.0, 8.0, width - 16.0, 24.0), 6.0), Stroke::new(1.0, ink));
        d.text(width / 2.0, height - 24.0, "70 %", 16.0, ink, TextAlign::Center, TextBaseline::Middle);
        d
    }
});

// Redessiner quand le thème change, ou quand une donnée change.
canvas.appearance_changed().connect({
    let canvas = canvas.clone();
    move |_| canvas.update()
});
```

L'origine est en haut à gauche et l'unité est le pixel logique : un écran dense affiche plus fin, sans calcul.

### Souris et clavier

```rust,no_run
use nativeui::prelude::*;

let canvas = Canvas::new();
canvas.pointer().connect(|e| {
    if e.phase == PointerPhase::Down && e.button == MouseButton::Primary {
        println!("appui en {}, {}", e.x, e.y);
    }
});
canvas.key_pressed().connect(|e| if e.key == Key::Delete { println!("effacer") });
```

Un dessin n'a pas de sens pour un lecteur d'écran : lui donner un rôle et un nom, et permettre au clavier tout ce que permet la souris. Le guide [Écrire un composant](../../guides/composants.md) construit un cadran complet ; [Éditeur de code](../../architecture/editeur-de-code.md) montre un dessin qui reçoit du texte.

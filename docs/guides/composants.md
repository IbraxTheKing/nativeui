# Écrire un composant

Un composant est un type à vous qui implémente `Widget`. Il se place alors dans
une disposition et reçoit toutes les méthodes de `WidgetExt` (taille, marges,
visibilité, style, accessibilité…).

```rust
impl Widget for Dial {
    fn widget_id(&self) -> WidgetId {
        self.canvas.widget_id()   // le widget extérieur du composant
    }
}
```

## Assembler des widgets

C'est le cas courant : le composant garde ses widgets et rend celui qui les
contient.

```rust
#[derive(Clone)]
struct Setting { root: HBoxLayout, switch: Switch }

impl Setting {
    fn new(title: &str, on: bool) -> Self {
        let root = HBoxLayout::with_spacing(12);
        let label = Label::new(title);
        label.set_hexpand(true);
        let switch = Switch::new(on);
        switch.set_accessible_name(title);
        root.add_widget(&label);
        root.add_widget(&switch);
        Self { root, switch }
    }
    fn toggled(&self) -> &Signal<bool> { self.switch.toggled() }
}

impl Widget for Setting {
    fn widget_id(&self) -> WidgetId { self.root.widget_id() }
}
```

## Dessiner

Quand aucun contrôle natif ne convient, `Canvas` donne une surface. L'exemple
[`composant.rs`](../../crates/nativeui/examples/composant.rs) écrit un cadran de
bout en bout. Les étapes :

1. **Dessiner** dans `on_draw(|largeur, hauteur| …)`, qui rend un `Drawing`. La
   fonction est rappelée quand la taille change.
2. **Redessiner** avec `canvas.update()` quand une valeur ou le thème change
   (`appearance_changed`). Prendre les couleurs dans `canvas.appearance()`.
3. **Réagir** à `pointer()`, `key_pressed()` et, pour du texte, `text_input()`
   et `preedit_changed()`. Tout ce qui se fait à la souris doit se faire au
   clavier.
4. **Décrire** le composant aux lecteurs d'écran : `set_accessible_role` et
   `set_accessible_name`. Sans cela, il est invisible pour eux.

## Règles utiles

- Une `Property` publique vaut mieux qu'une paire « lire / écrire » : elle se lie
  au reste de l'interface.
- `#[derive(Clone)]` : une copie doit désigner le même composant.
- Une fermeture qui garde un widget le garde en mémoire. Ne pas y mettre une
  grosse donnée qui n'y sert pas.
- Pour les styles `.nuis`, `add_class("cadran")` et `style_number("--epaisseur")`
  rendent un composant réglable de l'extérieur.
- Un composant qui a besoin d'un vrai contrôle du système absent de NativeUI
  passe par les [extensions natives](../architecture/extensions-natives.md).

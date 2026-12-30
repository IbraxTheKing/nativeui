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

C'est le cas courant. `Component` relie un widget extérieur et un état à vous :

```rust
struct SettingState { switch: Switch, on: Property<bool> }

#[derive(Clone)]
struct Setting(Component<SettingState>);

impl Setting {
    fn new(title: &str, on: bool) -> Self {
        let root = HBoxLayout::with_spacing(12);
        let label = Label::new(title);
        label.set_hexpand(true);
        let switch = Switch::new(on);
        switch.set_accessible_name(title);
        root.add_widget(&label);
        root.add_widget(&switch);

        let me = Component::new(&root, SettingState { switch, on: Property::new(on) });
        me.on(me.switch.toggled(), |me, on| me.on.set(*on));
        me.observe(&me.on, |me, on| me.switch.set_checked(*on));
        Self(me)
    }
    fn on(&self) -> &Property<bool> { &self.0.on }
}

impl Widget for Setting {
    fn widget_id(&self) -> WidgetId { self.0.widget_id() }
}
```

- **État** : les clones partagent le même ; il vit autant que le widget.
- **Abonnements** : `on` et `observe` donnent le composant à la fonction. Elle n'a pas à
  en garder un clone, ce qui créerait une boucle que rien ne libère.
- **Destruction** : `on_destroy(|| …)` libère le reste (fichier, tâche, minuteur). Les
  enfants sont détruits avant, et la fonction n'est appelée qu'une fois.

## Dessiner

Quand aucun contrôle natif ne convient, `Canvas` donne une surface. L'exemple
[`composant.rs`](../../crates/nativeui/examples/composant.rs) écrit un cadran de
bout en bout. Les étapes :

1. **Dessiner** dans `on_draw(|largeur, hauteur| …)`, qui rend un `Drawing`. La
   fonction est rappelée quand la taille change.
2. **Redessiner** avec `canvas.update()` quand une valeur ou le thème change
   (`appearance_changed`). Prendre les couleurs dans `canvas.appearance()`.
3. **Mesurer** avec `on_measure(|largeur| (largeur, hauteur))`, ou plus simplement
   `set_minimum_size` si la taille ne change pas. Règles :
   [mise-en-page.md](../architecture/mise-en-page.md).
4. **Réagir** à `pointer()`, `key_pressed()` et, pour du texte, `text_input()`
   et `preedit_changed()`. Tout ce qui se fait à la souris doit se faire au
   clavier.
5. **Décrire** le composant aux lecteurs d'écran : `set_accessible_role` et
   `set_accessible_name`. Sans cela, il est invisible pour eux.

## Vocabulaire

Les widgets de NativeUI suivent ces règles ; un composant qui les reprend n'a rien à
expliquer.

| Pour | On écrit |
|---|---|
| ce que l'utilisateur change | `value()`, `set_value(v)`, `value_changed()`, `bind_value(&property)` ; `is_checked` et `toggled` pour un oui ou non |
| ce que seule l'application change | `set_x(v)` |
| un contenu unique | `set_widget(&w)`, qui remplace |
| des contenus | `add_widget(&w)`, `remove_widget(&w)` |
| un événement passé | un participe : `clicked()`, `closed()`, `moved()` |
| une demande que l'application peut refuser | `close_requested()` |

- Le signal d'une valeur ne part que si **l'utilisateur** l'a changée ; `set_…` ne
  l'émet pas.
- `bind_…` va dans les deux sens et meurt avec le widget.
- Retirer un widget ne le détruit pas : il peut être replacé, ou détruit par
  `delete_later`.

## Écrire l'arbre comme il se lit

```rust
let form = nativeui::view!(VBoxLayout::with_spacing(8) => {
    Label::styled("Profil", TextStyle::Title);
    HBoxLayout::with_spacing(6) => {
        Label::new("Nom");
        &name;                       // un widget déjà nommé
    }
    if advanced => { &expert; }
});
```

`view!` n'ajoute rien à l'exécution : ce sont les mêmes appels à `add_widget`. Pour qu'un
conteneur à soi y serve, implémenter `Container`.

## Règles utiles

- Une `Property` publique vaut mieux qu'une paire « lire / écrire » : elle se lie
  au reste de l'interface.
- `#[derive(Clone)]` : une copie doit désigner le même composant.
- Une fermeture qui garde un widget le garde en mémoire. Ne pas y mettre une
  grosse donnée qui n'y sert pas.
- Pour les styles `.nuis`, `add_class("cadran")` et `style_number("--epaisseur")`
  rendent un composant réglable de l'extérieur.
- Un composant qui a besoin d'un vrai contrôle du système absent de NativeUI
  se place avec `embed` ([extensions natives](../architecture/extensions-natives.md)).
- Pour encadrer un groupe actif, `on_focus_changed` sur son conteneur suffit.

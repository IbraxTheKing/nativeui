# Vues `.nuiv` et styles `.nuis`

NativeUI décrit une interface avec deux fichiers texte, sans rien changer à
son principe : **chaque élément reste un contrôle natif de l'OS** (WinUI 3,
AppKit, GTK 4/libadwaita). Il n'y a ni moteur de rendu, ni HTML, ni DOM.

| Fichier | Rôle | Équivalent natif |
|---------|------|------------------|
| `.nuiv` (vue) | quels widgets, dans quel ordre, avec quels textes | XAML, fichiers `.ui` de Qt Designer / GtkBuilder, NIB |
| `.nuis` (style) | réglages des propriétés natives : marges, espacements, typographie et tons du système, couleurs, matériau | styles XAML, QSS de Qt, `NSAppearance` |

Le comportement reste en Rust : on récupère les widgets par leur `id`.

```rust
use nativeui::prelude::*;

let app = Application::new("com.exemple.app");
nativeui::markup::load_style("app", nativeui::include_ui!("ui/app.nuis"))?;
let view = View::from_source(nativeui::include_ui!("ui/main.nuiv"))?;

let save: PushButton = view.get("save");          // typé ; panique si l'id manque
view.fill("editor", &my_canvas);                  // <Slot id="editor"/>
view.action_triggered().connect(|id| println!("{id}")); // <Button action="file.save"/>
window.set_central_widget(&view);
```

`include_ui!` embarque le fichier dans l'exécutable (chemin relatif à la
racine du crate) et retient son chemin pour le rechargement à chaud.

## Vues `.nuiv`

Un balisage à éléments et attributs, un seul élément racine. Commentaires
`<!-- -->`, entités `&lt; &gt; &amp; &quot; &apos; &#nn;`, en-tête `<?xml … ?>`
facultatif.

```xml
<VBox id="root">
  <HBox id="toolbar" class="bar">
    <Button id="run" icon="play" action="run.start" tooltip="Exécuter"/>
    <Spacer/>
    <Label id="status" class="dim">Prêt</Label>
  </HBox>
  <HSplitter keep="start" position="260">
    <Slot id="explorer"/>
    <Tabs id="documents">
      <Tab title="Bienvenue" icon="home"><Label>Bonjour</Label></Tab>
    </Tabs>
  </HSplitter>
</VBox>
```

### Éléments

| Élément | Widget Rust | Attributs propres |
|---------|-------------|-------------------|
| `VBox`, `HBox` | `VBoxLayout`, `HBoxLayout` | — |
| `Grid` | `GridLayout` | enfants : `row`, `column`, `row-span`, `column-span` |
| `Flow` | `FlowLayout` | `item-width` |
| `Overlay` | `Overlay` | — |
| `Card` | `Card` (un enfant) | `glass` |
| `ScrollArea` | `ScrollArea` (un enfant) | — |
| `Stack` | `StackedWidget` | `current` |
| `Splitter`, `HSplitter`, `VSplitter` | `Splitter` (deux enfants) | `orientation`, `keep` (`start`/`end`), `position` |
| `Tabs` + `Tab` | `TabWidget` | `Tab` : `title`, `icon`, `closable`, `modified` ; un enfant (la page) |
| `Expander` | `Expander` (un enfant) | `title`, `subtitle`, `expanded` |
| `Label`, `Badge` | `Label`, `Badge` | `text` ou contenu |
| `RichText` | `RichText` | `text` ou contenu, en Markdown en ligne (`**gras**`, `*italique*`, `` `code` ``, `[lien](https://…)`) |
| `Markdown` | `Markdown` | `text` ou contenu : Markdown complet (titres, listes, blocs de code, citations, tableaux) ; classes `markdown`, `md-code`, `md-quote`, `md-list`, `md-table`, `md-heading`, `md-h1`… |
| `Button` | `PushButton` | `text` ou contenu, `icon`, `checked`, `action` |
| `LineEdit`, `PasswordField`, `SearchField` | `LineEdit` | `text`, `placeholder` |
| `Switch` | `Switch` | `checked` |
| `CheckBox` | `CheckBox` | `text` ou contenu, `checked` |
| `ProgressBar` | `ProgressBar` | `min`, `max`, `value` |
| `Slider`, `NumberField` | `Slider`, `NumberField` | `min`, `max`, `step`, `value` (+ `digits`) |
| `Icon` | `Icon` | `icon`, `size` |
| `TextEdit` | `TextEdit` | `text`, `code` |
| `ComboBox`, `Segmented` | `ComboBox`, `SegmentedControl` | `<Item>` enfants ou `items="a;b"`, `selected` |
| `List`, `Tree`, `DatePicker`, `Image`, `Canvas`, `Separator`, `Spinner`, `InfoBar` | idem | `InfoBar` : `title`, `text`, `closable` ; `Spinner` : `active` |
| `Spacer` | espace extensible | `size` : espace fixe |
| `Slot` | emplacement rempli par `View::fill` | — (l'`id` est obligatoire) |

Attributs communs : `id` (nom pour `View::get` et `#id` des styles), `class`
(classes séparées par des espaces), `tooltip`, `enabled`, `style` (déclarations
`.nuis`), et **toute propriété de style** (`spacing="0"`, `tone="dim"`,
`visible="false"`…) : elles forment le style en ligne de l'élément.

Les icônes portent le nom de `StandardIcon` en kebab-case (`folder-open`,
`play`, `branch`…, voir `StandardIcon::name`).

Une erreur (élément ou attribut inconnu, id en double, `<Splitter>` sans deux
enfants…) est signalée avec le fichier, la ligne et la colonne.

### Fenêtre

Une vue peut décrire la fenêtre entière. `<Window>` n'est permis qu'à la racine et
contient un élément :

```xml
<Window title="Profil" width="480" height="320">
  <VBox>…</VBox>
</Window>
```

```rust
let window = view.create_window().unwrap(); // une fenêtre par vue, pas encore affichée
window.show();
```

### Évènements

`on:…="nom"` donne un nom à ce que fait l'utilisateur. Le code s'y abonne sans
connaître l'élément :

```xml
<LineEdit id="name" on:submit="save"/>
<Button on:click="save">Enregistrer</Button>
```

```rust
view.on("save", |e| println!("{} : {:?}", e.element, e.value));
```

| Évènement | Éléments | Valeur |
|---|---|---|
| `click` | `Button` | — |
| `change` | champs de texte, `TextEdit` | texte |
| | `Switch`, `CheckBox`, `Expander` | booléen |
| | `Slider`, `NumberField` | nombre |
| | `ComboBox`, `Segmented`, `List`, `Tabs` | index |
| | `DatePicker` | date `AAAA-MM-JJ`, vide si elle est effacée |
| `submit` | `LineEdit`, `PasswordField`, `SearchField` | texte |
| `close` | `InfoBar` | — |

### Liaisons

`bind:…="nom"` relie un attribut à une donnée de l'application. La valeur écrite à
côté sert d'exemple dans les outils, et d'affichage tant que rien n'est relié :

```xml
<Label bind:text="user.name">Camille</Label>
<LineEdit bind:text="user.name"/>
```

```rust
let name = Property::new("Ada".to_string());
view.bind("user.name", &name)?; // les deux ; le champ met aussi `name` à jour
```

| Attribut | Type | Éléments |
|---|---|---|
| `text`, `title` | `String` | ceux qui ont cet attribut ; dans les deux sens pour les champs de saisie |
| `checked`, `expanded` | `bool` | `Switch`, `CheckBox`, `Expander`, dans les deux sens |
| `value` | `f64` | `Slider`, `NumberField` dans les deux sens ; `ProgressBar` |
| `selected` | `Option<usize>` | `ComboBox`, `Segmented`, dans les deux sens |
| `active` | `bool` | `Spinner` |
| `visible`, `enabled` | `bool` | tous |

Un nom absent de la vue ou un type qui ne convient pas est une erreur de `bind`.
`View::bindings` donne la liste, pour vérifier que tout est relié.

La vue ne contient que des noms : ni expression, ni code. Le même fichier peut servir
à une application écrite dans un autre langage.

### Composants d'un module

```rust
nativeui::markup::register_element("Rating", &["max"], |el| {
    let max = el.attr("max").unwrap_or("5").parse().map_err(|_| "max : nombre attendu")?;
    Ok(Rating::new(max))
});
// <Rating id="note" max="3"/>
let note: Rating = view.custom("note").unwrap();
```

L'enregistrement précède la construction des vues. Un composant ajouté ainsi n'a pas
d'enfants. Pour qu'un éditeur le connaisse, le décrire dans un
[fichier de composants](architecture/outils.md#composants-dun-module).

### Notes des outils

Les attributs `design:…` sont ignorés par l'application : un concepteur graphique y
garde ses réglages (`design:platform="windows"`).

### Emplacements

`<Slot id="x"/>` réserve une place pour un widget construit en Rust (éditeur
dessiné, liste vivante). `view.fill("x", &widget)` l'y met : le widget prend
l'id `x` (s'il n'a pas de nom) et les classes de l'emplacement, donc les
règles `#x` s'appliquent à lui. Remplir à nouveau remplace le widget.

## Styles `.nuis`

```css
// Variables, éventuellement conditionnelles.
$panneau: #f7f8fa;
@scheme dark { $panneau: #2b2d30; }

#status-bar { spacing: 12; margin: 0 8; }      // #id
#status-bar Label { text-style: caption; }     // descendant
.bar > Button { button-style: flat; }          // enfant direct, .classe
Card.important, #alerte { background: $panneau; corner-radius: 8; }

@platform macos { .bar { margin: 4 12; } }     // windows, macos, linux, android, ios
@high-contrast { .dim { tone: neutral; } }     // @reduced-motion aussi
```

- **Sélecteurs** : `Type`, `#id`, `.classe`, `*`, combinaisons (`Label.dim`),
  descendant (espace), enfant (`>`), listes (`a, b`). Les noms de type sont
  ceux des vues ; `Box` vise `VBox` et `HBox`, `Splitter` les deux sens,
  `TextField` les trois champs de texte.
- **Cascade** : spécificité (`#id` > `.classe` > `Type`), puis ordre (couches
  dans l'ordre d'ajout, règles dans l'ordre du fichier), puis le style en
  ligne de la vue. **Une propriété réglée par le code** (`label.set_tone(…)`)
  **l'emporte toujours** : le style ne la touche plus.
- **Valeurs** : nombres en pixels logiques (`px` facultatif, `%` pour 0…1),
  couleurs `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()` (alpha 0…1 ou
  0…255), `hsl()`, `mix(a, b, t)`, `alpha(c, a)`, `transparent`, `white`,
  `black` et `accent` (accent choisi par l'utilisateur dans son système).
- **Commentaires** : `//` et `/* */`.

### Propriétés

| Propriété | Valeurs | Propriété native |
|-----------|---------|------------------|
| `margin`, `padding` (+ `-top`, `-right`, `-bottom`, `-left`) | 1 à 4 nombres (haut droite bas gauche) | `Margins`, `Padding` |
| `spacing`, `row-spacing`, `column-spacing`, `homogeneous` | nombre / booléen | espacement des layouts |
| `min-width`, `min-height`, `max-width` | nombre (`none` pour `max-width`) | `MinSize`, `MaxWidth` |
| `expand` / `h-expand`, `v-expand` | `none`, `horizontal`, `vertical`, `both` / booléen | `HExpand`, `VExpand` |
| `align` / `h-align`, `v-align` | `fill`, `start`, `center`, `end` (1 ou 2 valeurs) | `HAlign`, `VAlign` |
| `visible` | booléen | `Visible` |
| `text-style` | `large-title`, `title`, `heading`, `body`, `caption`, `numeric`, `monospace`, `display`, `strong` | typographie du système |
| `tone` | `neutral`, `accent`, `success`, `warning`, `error`, `dim` | couleur sémantique du système |
| `button-style` | `standard`, `accent`, `flat`, `destructive`, `glass`, `link`, `tonal` | style de bouton natif |
| `compact`, `wrap`, `framed`, `follow-end`, `animated-children` | booléen | idem |
| `icon-size` | nombre | `IconSize` |
| `material` | `solid`, `glass`, `clear-glass`, `surface`, `sidebar` | matériau réel de l'OS (Mica, Liquid Glass…) |
| `background`, `color`, `tint` | couleur ou `none` | `Background`, `Foreground`, `Tint` |
| `border` | `none` ou `<épaisseur> <couleur>` | `Border` |
| `corner-radius` | nombre | `CornerRadius` |
| `opacity`, `translate`, `scale`, `transform-origin` | nombres | transformations natives |
| `font` / `font-family`, `font-size` | `monospace`, `ui` ou `"Nom"`, puis la taille | police d'un `Canvas` |
| `cursor` | `default`, `text`, `pointer` | pointeur |
| `page-transition` | `platform`, `none`, `crossfade`, `slide-forward`, `slide-back` | transition d'une pile |
| `native-class` | noms | classe propre au toolkit (échappatoire) |
| `--nom` | toute valeur | propriété personnalisée, lue par l'application |

Chaque backend applique ces propriétés à ses contrôles et **ignore celles qui
n'ont pas de sens** pour un contrôle ou un OS, comme toute `Prop`. Préférez
`tone` et `text-style` aux couleurs et tailles en dur : ils suivent le thème,
le contraste élevé et les conventions de chaque système.

### Propriétés personnalisées

Une vue dessinée par l'application (`Canvas` : éditeur de code, terminal,
diagramme) lit ses couleurs dans le style :

```css
@scheme dark { Canvas.code-editor { --editor-background: #1e1e1e; --editor-selection: alpha(accent, 90); } }
```

```rust
let bg = canvas.style_color("--editor-background");  // du widget ou d'un ancêtre
let c = nativeui::markup::style_changed().connect(move |_| { /* relire, redessiner */ });
canvas.own(c);                                          // libérée avec le widget
```

## Couches et thèmes

`load_style(couche, source)`, `load_style_file(couche, chemin)` et
`set_style(couche, texte)` ajoutent ou remplacent une **couche** ; les couches
s'appliquent dans l'ordre d'ajout. Une application charge son style, puis le
thème de l'utilisateur par-dessus.

Un thème qui porte un nom, à choisir dans un menu et à partager, est une feuille avec un
bloc `@theme` : [guide des thèmes](guides/themes.md).

Le style est recalculé quand une feuille change, qu'un widget est inséré,
renommé ou change de classe (`add_class`, `set_class`), et quand le système
passe du clair au sombre. Sans aucune feuille ni style, le moteur ne fait
rien (aucun coût).

## Rechargement à chaud

Avec `NATIVEUI_HOT_RELOAD=1`, les fichiers embarqués par `include_ui!` sont
relus depuis le disque et surveillés :

- une feuille `.nuis` modifiée s'applique aussitôt (une propriété qu'aucune
  règle ne règle plus revient à sa valeur neutre quand elle en a une) ;
  une feuille en erreur est signalée et l'ancienne reste ;
- une vue `.nuiv` dont seuls les attributs changent (textes, classes, styles,
  icônes, info-bulles, évènements…) est mise à jour sur place ; si sa structure, une
  liaison ou un attribut d'un composant de module change, il faut relancer
  l'application.

`load_style_file` surveille toujours son fichier (thème de l'utilisateur).

## Choix de conception

- **Balisage pour la structure, feuille pour l'apparence** : la même vue
  s'adapte à chaque OS par des blocs `@platform` plutôt que par des vues
  différentes.
- **Des noms, pas de code dans le balisage** : une vue dit quelle donnée elle montre
  et quel évènement elle déclenche. Les `Property` et les fonctions restent dans
  l'application, et leur type est vérifié quand on les relie.
- **Le code gagne** sur le style, comme un attribut explicite : un état
  dynamique (`set_tone(Tone::Error)`) n'est jamais écrasé par un rechargement.
- **Fautes signalées tôt** : propriété, élément, attribut ou icône inconnus
  sont refusés à la lecture, avec ligne et colonne.

## Apparence commune à tous les OS

Par défaut, chaque backend garde les icônes et la police de son système.
Une application qui veut la même apparence partout (un IDE, par exemple)
le déclare **avant** `Application::new` :

```rust
nativeui::set_look(nativeui::Look {
    icon_set: nativeui::IconSet::Bundled,          // icônes Phosphor embarquées
    font_files: vec!["fonts/Inter-Regular.ttf".into(), "fonts/JetBrainsMono-Regular.ttf".into()],
    ui_font: Some(("Inter".into(), 10.0)),         // police de l'interface (points)
});
```

| | GTK | WinUI 3 | AppKit |
|---|---|---|---|
| Icônes | SVG symboliques installés dans le thème d'icônes | police `NativeUI Icons` à la place de `SymbolThemeFontFamily` | images modèle dessinées depuis les tracés |
| Polices | fontconfig (police de l'application) | `ms-appx:///` sous le dossier de l'exécutable, sinon chemin du fichier | Core Text, portée du processus |
| Police de l'interface | `gtk-font-name` | `ContentControlThemeFontFamily` | chaque contrôle et les styles de texte |

Les contrôles restent ceux de l'OS. Dans une feuille `.nuis`, un canevas
utilise une police chargée par son nom : `Canvas.code { font: "JetBrains Mono" 13; }`.
`nativeui::set_color_scheme` et `nativeui::set_accent_color` changent le
schéma et l'accent depuis n'importe quel point de l'application (choix d'un
thème dans un menu).

# Mesure, disposition et focus

Règles communes aux cinq backends. Chaque toolkit garde son moteur de mise en page ;
les tailles exactes d'un contrôle natif diffèrent donc d'un système à l'autre, pas
ces règles.

## Taille d'un widget

1. **Taille naturelle** : celle que demande son contenu. Un contrôle natif la connaît,
   un `Canvas` ne demande rien.
2. **Taille minimale** : `set_minimum_size(largeur, hauteur)`. Le widget ne reçoit
   jamais moins (**vérifié**, cas `mise_en_page.taille_minimale`).
3. **Largeur maximale** : `set_maximum_width`, pour une colonne de lecture.
4. **Marges** : `set_contents_margins` est à l'extérieur du widget, `set_padding` à
   l'intérieur d'un conteneur.

Toutes les distances sont en pixels logiques : le système applique l'échelle de l'écran.

## Place libre

- Un conteneur donne d'abord à chaque enfant visible sa taille naturelle.
- Ce qui reste va aux enfants qui s'étendent (`set_hexpand`, `set_vexpand`), à parts
  égales. Sans aucun, la place reste vide à la fin.
- Un conteneur s'étend si l'un de ses enfants visibles s'étend.
- Dans sa place, un enfant est aligné par `set_halign` et `set_valign` ; `Fill`, la
  valeur par défaut, la remplit. Quelques contrôles (interrupteur, segments, badge)
  gardent leur taille d'eux-mêmes.
- Un widget caché n'occupe aucune place et n'ajoute pas d'espacement.
- Le contenu d'une `ScrollArea` prend la hauteur qu'il veut et la largeur de la zone.

## Mesurer un widget dessiné

`Canvas::on_measure(|largeur| (largeur, hauteur))` donne la place dont le contenu a
besoin. La fonction est rappelée quand la largeur change : la hauteur peut suivre
(texte à la ligne, vignettes). `update_measure()` la rappelle quand le contenu change.

- La largeur rendue ne doit pas dépendre de la largeur reçue : elle grandirait sans fin.
- La nouvelle hauteur est prise en compte à la mise en page suivante.

## Focus clavier

- `set_focus()` donne le focus ; `has_focus()` et `on_focus_changed()` le suivent, sur
  n'importe quel widget. Un conteneur a le focus tant qu'un de ses descendants l'a :
  passer d'un champ à l'autre dans un groupe ne le signale pas (**vérifié**, cas
  `focus.clavier` et tests).
- **Ordre de tabulation** : celui de l'arbre, donc celui de la lecture. Pour le changer,
  changer l'ordre des widgets. Un ordre à part, comme `tabindex`, finit toujours par
  contredire ce que lit un lecteur d'écran ; NativeUI n'en propose pas.
- `set_focusable(false)` retire un contrôle du parcours (croix d'effacement, bouton
  doublé par un raccourci). Sur un conteneur, et sous iOS, la demande est signalée et
  sans effet.
- Tous les contrôles ne prennent pas le focus sur tous les systèmes : macOS ne le donne
  aux boutons que si l'utilisateur l'a choisi, iOS seulement aux champs.
- L'événement arrive au tour de boucle suivant, une fois le focus posé.

Capacité : `FocusEvents`.

## Widgets natifs, composés et dessinés

| | Natif (`PushButton`, `LineEdit`…) | Composé (`VirtualListView`, `Markdown`…) | Dessiné (`Canvas`, `CodeEditorView`) |
|---|---|---|---|
| Aspect | celui du système | celui de ses parties | celui de l'application |
| Taille naturelle | connue du système | celle de ses parties | `on_measure`, sinon rien |
| Clavier | celui du système | celui de ses parties | à écrire (`key_pressed`) |
| Lecteur d'écran | automatique | automatique, plus un nom de groupe | à décrire (`set_accessible_*`) |
| Thème et contraste | automatiques | automatiques | à lire dans `appearance()` |

Préférer toujours la colonne la plus à gauche qui convient.

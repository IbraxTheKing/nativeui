# Éditeur de code

`CodeEditorView` est un composant à part de `Canvas`. `Canvas` reste une
surface générique (graphiques, visualisations) ; tout ce qui concerne le texte
vit dans la crate `nativeui-editor`.

```text
CodeEditorView (nativeui)     événements, presse-papiers, signaux
        │
nativeui-editor               texte, curseurs, annulation, coloration, dessin
        │                     ne dépend que des types de nativeui-platform
        ▼
Vec<DrawOp>                   rendu natif : Pango, DirectWrite, Core Text
```

Le moteur n'a ni toolkit, ni thread, ni `cfg(target_os)`. Ses tests tournent
sans affichage, et une autre surface peut l'utiliser.

## Utilisation

```rust
use nativeui::editor::{Diagnostic, Severity, SimpleHighlighter};

let editor = CodeEditorView::new();
editor.set_highlighter(SimpleHighlighter::rust());
editor.set_text(&source);
editor.modified_changed().connect(move |m| tabs.set_tab_modified(i, *m));

// Tout le reste passe par le moteur ; la vue redessine et émet les signaux.
editor.update(|e| e.replace(range, "nouveau_nom"));
let line = editor.with(|e| e.selection().head.line);
```

`set_key_filter` voit chaque touche avant l'éditeur (liste de complétion).
Exemple complet : `cargo run -p nativeui --example editeur`.

## Fonctions de la fiche d'évolution (§ 7.2)

| Demandé | État |
|---|---|
| Virtualisation des lignes | ✅ lignes **et** colonnes : seul ce qui est visible devient une opération |
| Rendu incrémental | ◐ la coloration ne relit que les lignes dont l'état change, les jetons visibles sont gardés, un dessin identique n'est pas renvoyé. Un dessin différent est renvoyé en entier (la partie visible) |
| Sélection avancée, multi-curseurs | ✅ Alt+clic, colonnes avec Alt+glisser, occurrence suivante, curseur au-dessus ou en dessous, copier-coller réparti |
| IME | ◐ composition dessinée au curseur sous GNOME, macOS, Android et iOS ; WinUI ne transmet que le texte final (`CanvasIme` : `Partial`) |
| Ligatures, façonnage | ◐ chaque jeton est façonné d'un bloc par le moteur de texte natif, donc avec les ligatures de la police. Les colonnes restent celles d'une grille : écritures de droite à gauche et écritures à chasse variable ne sont pas positionnées correctement |
| Diagnostics, annotations | ✅ soulignés, repères dans la marge, texte en fin de ligne ; ils suivent les modifications |
| Numéros de ligne, défilement, grands textes | ✅ l'analyse d'un saut lointain est étalée sur plusieurs dessins (20 000 lignes au plus chacun) |
| Thèmes syntaxiques | ✅ `EditorTheme`, clair et sombre selon le système par défaut |
| Recherche, remplacement | ✅ casse, mots entiers, occurrences surlignées et tenues à jour à la frappe, remplacement une à une ou en une seule étape d'annulation. Une occurrence tient sur une ligne ; pas d'expressions régulières |
| Repli de blocs | ✅ d'après le retrait, donc pour tout langage ; repères dans la marge, blocs imbriqués. Modifier l'intérieur d'un bloc replié (annulation, remplacement) le déplie |
| Retour à la ligne automatique | ✅ `set_soft_wrap`, désactivé par défaut ; coupe après une espace, au retrait de la ligne. ↑ ↓, Début et Fin suivent les rangées affichées. Une frappe prend 0,5 ms avec 200 000 lignes coupées ; élargir la vue recoupe tout le texte (0,14 s dans ce cas) |
| Navigation clavier avancée | ✅ conventions PC et Mac (`KeyProfile`) |

Pas encore là : contenu exposé aux lecteurs d'écran (la surface a un rôle et un
nom, pas son texte).

## Recherche

Le moteur trouve, surligne et remplace ; la barre de recherche appartient à
l'application, qui la dessine avec ses propres widgets. Ctrl+F émet
`find_requested`.

```rust
editor.update(|e| {
    e.set_search(Some(SearchQuery::new("total")));
    e.find_from_caret();       // pendant la frappe ; ensuite find_next, find_previous
    e.replace_match("somme");  // l'occurrence sélectionnée, puis la suivante
});
```

L'exemple `editeur` contient une barre complète.

## Raccourcis

| Action | Windows, Linux | macOS |
|---|---|---|
| Mot précédent / suivant | Ctrl+←/→ | ⌥←/→ |
| Début / fin du document | Ctrl+Origine/Fin | ⌘↑/↓ |
| Annuler / rétablir | Ctrl+Z / Ctrl+Y ou Ctrl+Maj+Z | ⌘Z / ⇧⌘Z |
| Occurrence suivante | Ctrl+D | ⌘D |
| Dupliquer / supprimer la ligne | Ctrl+Maj+D / Ctrl+Maj+K | ⇧⌘D / ⇧⌘K |
| Déplacer la ligne | Alt+↑/↓ | ⌥↑/↓ |
| Curseur au-dessus / en dessous | Ctrl+Alt+↑/↓ | ⌥⌘↑/↓ |
| Rechercher | Ctrl+F | ⌘F |
| Occurrence trouvée suivante / précédente | F3 / Maj+F3 | ⌘G / ⇧⌘G ou F3 |
| Replier / déplier le bloc | Ctrl+- / Ctrl+= (ou Ctrl++) | ⌘- / ⌘= |
| Commenter | Ctrl+/ | ⌘/ |

## Coloration

Un `Highlighter` colore une ligne à partir d'un état de 32 bits laissé par la
précédente. Après une modification, l'analyse repart de la ligne touchée et
s'arrête dès que l'état retombe sur celui d'avant : taper dans un fichier de
300 000 lignes en relit quelques-unes, ouvrir un commentaire de bloc relit
jusqu'à sa fermeture. `SimpleHighlighter` suffit aux langages à la C ; un
analyseur complet s'y branche avec le même trait.

# Éditeur de code

`CodeEditorView` est un éditeur de code complet : coloration, plusieurs curseurs, repli de blocs, recherche, diagnostics, annotations. Il n'affiche que les lignes visibles : un texte de plusieurs centaines de milliers de lignes reste fluide.

```rust,no_run
use nativeui::editor::{Diagnostic, Position, Range, SearchQuery, Severity, SimpleHighlighter};
use nativeui::prelude::*;

let editor = CodeEditorView::new();
editor.set_accessible_name("Code source");
editor.set_vexpand(true);
editor.set_highlighter(SimpleHighlighter::rust());
editor.set_text("fn main() {\n    println!(\"bonjour\");\n}\n");

editor.set_diagnostics(vec![Diagnostic {
    range: Range::new(Position::new(1, 4), Position::new(1, 12)),
    severity: Severity::Warning,
    message: "macro à remplacer".into(),
}]);

editor.update(|e| {
    e.set_search(Some(SearchQuery::new("main")));
    e.find_from_caret();
});
editor.text_changed().connect({
    let editor = editor.clone();
    move |_| println!("modifié : {}", editor.is_modified())
});
```

Les lignes et les colonnes commencent à zéro ; une colonne se compte en octets UTF-8 dans la ligne.

### Trois niveaux

- `CodeEditorView`, le widget : ce qu'il faut à une application.
- `EditorEngine`, le moteur sans fenêtre : `with` le lit, `update` le modifie. Il se teste sans écran.
- `Highlighter`, à implémenter pour un langage ou pour brancher un analyseur comme tree-sitter.

Pour du texte simple, `TextEdit` suffit et reste un contrôle du système. Fonctionnement interne : [Éditeur de code](../../architecture/editeur-de-code.md). Le widget vient de la fonctionnalité Cargo `editor`, active par défaut.

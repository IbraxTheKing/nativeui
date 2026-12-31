# Exemples en Swift

- `Bonjour` : une fenêtre, un bouton, un compteur.
- `Taches` : pages, liste, dialogue et calcul avec `async`.

Depuis la racine du dépôt :

```sh
tools/empaqueter_swift.py --sur-place
swift run --package-path examples/swift Taches
```

Sous Windows, ajouter d'abord `bindings\swift\NativeUI\lib` à `PATH`.

Guide : [docs/ffi/swift.md](../../docs/ffi/swift.md).

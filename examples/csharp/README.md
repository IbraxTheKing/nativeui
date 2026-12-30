# Exemples en C#

- `Bonjour` : une fenêtre, un bouton, un compteur.
- `Taches` : pages, liste, dialogue et calcul avec `async`.

```sh
cargo build -p nativeui-ffi
export NATIVEUI_LIBRARY=$PWD/target/debug/libnativeui_c.so   # .dylib sous macOS, nativeui_c.dll sous Windows
dotnet run --project examples/csharp/Taches
```

Guide : [docs/ffi/csharp.md](../../docs/ffi/csharp.md).

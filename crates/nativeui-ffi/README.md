# nativeui-ffi

L'interface C de NativeUI, base commune des autres langages : `include/nativeui.h` et la
bibliothèque `nativeui_c`.

- [Utiliser NativeUI en C](../../docs/ffi/c.md)
- [Contrat](../../docs/ffi/contrat.md) : handles, propriété, mémoire, erreurs, rappels, threads
- [Versions de l'ABI](../../docs/ffi/versions.md)
- [Scénarios de conformité](../../docs/ffi/conformite.md)

## Ajouter une fonction

1. L'écrire dans `src/`, à travers `status::status`, `run` ou `pointer` : ils arrêtent les
   paniques et retiennent l'erreur. Sa documentation devient celle de l'en-tête.
2. Augmenter `NUI_ABI_VERSION_MINOR` si la dernière version publiée ne l'a pas
   ([règles](../../docs/ffi/versions.md)).
3. `tools/entete_c.py` régénère l'en-tête (`cargo install cbindgen --version 0.29.4 --locked`).
4. L'ajouter à `bindings/cpp/include/nativeui.hpp` : un test refuse un oubli.
5. La vérifier dans `tests/c/conformite.c`, puis `cargo test -p nativeui-ffi`.

Tout le code `unsafe` de NativeUI destiné aux autres langages est ici, chaque bloc avec sa
justification.

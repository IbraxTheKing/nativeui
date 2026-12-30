# Exemples en C++

- `bonjour.cpp` : une fenêtre, un bouton, un compteur.
- `taches.cpp` : pages, liste, dialogue, calcul dans un autre thread.

```sh
tools/empaqueter_c.py /tmp/paquet && tar -xzf /tmp/paquet/nativeui-c-*.tar.gz -C /tmp/paquet
cmake -S examples/cpp -B /tmp/build -DCMAKE_PREFIX_PATH="$(ls -d /tmp/paquet/nativeui-c-*/)"
cmake --build /tmp/build
```

Guide : [docs/ffi/cpp.md](../../docs/ffi/cpp.md).

# Exemples en Python

- `bonjour.py` : une fenêtre, un bouton, un compteur.
- `taches.py` : pages, liste, dialogue, fonctions `async`, calcul dans un autre thread.
- `jauge.py` : un widget écrit en Python, dessiné, réglé à la souris et au clavier.

```sh
tools/empaqueter_python.py /tmp/paquet && pip install /tmp/paquet/nativeui-*.whl
python examples/python/bonjour.py
```

Guide : [docs/ffi/python.md](../../docs/ffi/python.md).

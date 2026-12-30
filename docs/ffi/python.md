# NativeUI en Python

Un paquet en Python pur au-dessus de l'[interface C](contrat.md), par `ctypes` : aucune
dépendance, et un seul paquet par système pour toutes les versions de Python à partir
de 3.9. Typé pour mypy et pyright.

## Installer

Le paquet n'est pas encore sur PyPI. Il est joint aux releases, ou se fabrique avec
`tools/empaqueter_python.py <dossier>` :

```sh
pip install nativeui-<version>-py3-none-<système>.whl
```

Il contient la bibliothèque native. Restent à installer : sous Linux, GTK 4.14 et
libadwaita 1.5 (Ubuntu 24.04 : `libgtk-4-1 libadwaita-1-0`) ; sous Windows, le
[Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe).
`NATIVEUI_LIBRARY` donne le chemin d'une autre bibliothèque.

## Première fenêtre

```python
from nativeui import Application, Button, Column, Label, Window

app = Application("org.exemple.bonjour")
label = Label("Bonjour !")
button = Button("Appuyer")

def pressed():
    label.text = "Merci !"

button.on_clicked(pressed)
Window("Bonjour", Column(label, button, spacing=12, margins=24)).show()
app.run()
```

Exemple complet : [`taches.py`](../../examples/python/taches.py).

Les valeurs sont des propriétés, données à la création ou ensuite :
`Button("Enregistrer", icon="save", tooltip="Ctrl+S")`, `button.enabled = False`. Une
propriété que l'utilisateur peut changer (`line.text`, `box.checked`) lit la vraie
valeur ; les autres rendent la dernière donnée par le programme, `None` s'il n'y en a pas.

## Durée de vie

Un objet Python tient son widget. Quand Python l'oublie, le widget vit **tant que
quelque chose le tient** : son parent, l'écran pour une fenêtre ou un dialogue affiché,
sa marche pour un minuteur. Il n'y a donc rien à garder et rien à détruire.

À l'inverse, garder l'objet n'empêche pas un widget de partir avec sa fenêtre : s'en
servir ensuite lève `DestroyedError`, `is_alive` le dit d'avance.

L'application se ferme avec `close`, à la sortie d'un bloc `with Application(…) as app:`
ou à la fin du programme.

Une fonction donnée à `on_…` est tenue jusqu'à la destruction du widget, ou jusqu'à
`Connection.disconnect`. Un widget pris dans son propre rappel part avec son parent :
le ramasse-miettes de Python, lui, ne voit pas ce cycle.

## Erreurs

| Exception | Aussi | Quand |
|---|---|---|
| `InvalidArgumentError` | `ValueError` | valeur refusée ; rien n'a changé |
| `DestroyedError` | `ReferenceError` | l'objet n'existe plus |
| `WrongThreadError` | `RuntimeError` | pas le thread de l'interface |
| `InvalidStateError` | `RuntimeError` | pas maintenant |
| `UnsupportedError` | | ce système ne sait pas le faire |
| `PlatformError` | | le système a refusé |

Toutes dérivent de `NativeUIError`, qui porte le [code](contrat.md#erreurs) dans `code`.

Une exception qui sort d'un rappel arrête la boucle et **ressort de `app.run()`**, avec
sa trace ; s'il en survient plusieurs, la première. `run` ne se relance pas. Pour montrer
les erreurs et continuer :

```python
app.on_error = lambda error: window.toast(str(error), Tone.ERROR)
```

## Threads, GIL et boucle d'événements

- **Un seul thread d'interface** : celui qui crée l'application, le principal sous
  macOS. Ailleurs, un appel lève `WrongThreadError`.
- **`post(f, *arguments)`** s'appelle de n'importe où : `f` s'exécute dans le thread de
  l'interface, dans l'ordre des demandes.
- **Le GIL est relâché pendant tout appel à la bibliothèque**, donc tant que `run`
  attend : les autres threads Python avancent. Il est repris pour chaque rappel et gardé
  pendant qu'il s'exécute.
- Un rappel long fige l'interface, comme partout. Un calcul en Python pur dans un autre
  thread partage le GIL avec elle : elle répond, mais moins vite. Préférer un
  sous-processus pour un long calcul.
- **Ctrl+C** arrête la boucle, et `run` lève `KeyboardInterrupt`. Un gestionnaire de
  signal du programme est respecté.
- Le ramasse-miettes peut libérer un objet dans n'importe quel thread : c'est permis.
- `fork` après la création de l'application n'est pas permis, comme pour GTK et AppKit :
  avec `multiprocessing`, choisir `spawn`.

## asyncio

`aio.run(app)` remplace `app.run()`. Un rappel peut alors être une fonction `async`, qui
s'exécute dans le thread de l'interface sans la figer :

```python
from nativeui import aio

async def load():
    button.enabled = False
    label.text = await asyncio.to_thread(fetch)
    button.enabled = True

button.on_clicked(load)
aio.run(app)
```

`aio.show_message`, `show_text_prompt`, `show_file_dialog` et `clipboard_text`
s'attendent. `aio.run(app, main())` s'arrête aussi à la fin de `main` et rend son
résultat. Une coroutine qui échoue arrête la boucle, comme un rappel.

La boucle reste celle du système : un thread surveille les sockets et les échéances
d'asyncio et demande un tour quand il y a de quoi faire. Rien ne tourne à vide. Limite :
sous Windows, `asyncio.create_subprocess_exec` n'y est pas disponible ; passer par
`asyncio.to_thread(subprocess.run, …)`.

## Noms

Les noms sont ceux de l'interface C : `nui_label_set_text(label, …)` devient
`label.text = …`, `NUI_EVENT_CLICKED` devient `on_clicked`, `NUI_BUTTON_ACCENT` devient
`ButtonStyle.ACCENT`. Un chemin est un `Path`, une position absente `None`, une date un
`datetime.date`. `handle` donne le handle C.

`tools/liaisons.py` écrit les déclarations et les énumérations depuis `nativeui.h`.

## Tester son application

```python
from nativeui import testing

with testing.HeadlessApplication() as app:
    testing.click(button)
    testing.answer_dialog(0)
```

Une application sans affichage, avec une vraie boucle ; les gestes lèvent l'exception
sortie d'un rappel. Exemple : [`conformite.py`](../../bindings/python/tests/conformite.py).

# NativeUI

Des interfaces natives depuis Python : WinUI 3 sous Windows, GTK 4 sous Linux, AppKit
sous macOS. Python 3.9 ou plus récent, aucune dépendance.

```python
from nativeui import Application, Button, Window

app = Application("org.exemple.bonjour")
button = Button("Appuyer")
button.on_clicked(lambda: print("Merci !"))
Window("Bonjour", button).show()
app.run()
```

- Linux : GTK 4.14 et libadwaita 1.5 ou plus récents (Ubuntu 24.04 :
  `apt install libgtk-4-1 libadwaita-1-0`).
- Windows : [Windows App Runtime 2.7](https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe).

[Guide](https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/python.md) ·
[Exemples](https://github.com/IbraxTheKing/nativeui/tree/main/examples/python)

Licence MIT ou Apache-2.0, au choix.

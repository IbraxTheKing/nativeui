"""Une fenêtre, un bouton, un compteur."""

import nativeui as nui

app = nui.Application("org.exemple.bonjour")
label = nui.Label("Bonjour depuis Python !", text_style=nui.TextStyle.TITLE)
button = nui.Button("Appuyer", button_style=nui.ButtonStyle.ACCENT)
count = 0


def pressed() -> None:
    global count
    count += 1
    label.text = f"Appuyé {count} fois"


button.on_clicked(pressed)
nui.Window("Bonjour", nui.Column(label, button, spacing=12, margins=24), size=(360, 200)).show()
app.run()

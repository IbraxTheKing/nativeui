"""Une application complète : des pages, une liste, un dialogue, une commande, et un
calcul dans un autre thread, attendu par une fonction `async`."""

import asyncio
import time

import nativeui as nui
from nativeui import aio


class Tasks:
    def __init__(self) -> None:
        self.window = nui.Window("Tâches", size=(760, 480))
        self.window.add_page("tasks", "Tâches", self.tasks_page(), "check")
        self.window.add_page("work", "Calcul", self.work_page(), "clock")
        self.window.add_action("clear", "Vider", "delete")
        self.window.on_action(self.action)
        self.window.show()

    def tasks_page(self) -> nui.Widget:
        self.entry = nui.LineEdit(placeholder="Nouvelle tâche", expand=(True, False))
        self.entry.on_activated(self.add_task)
        add = nui.Button("Ajouter")
        add.on_clicked(self.add_task)
        self.list = nui.List(["Lire la documentation", "Écrire une application"], accessible_name="Tâches", expand=(True, True))
        return nui.Column(nui.Row(self.entry, add, spacing=8), self.list, spacing=12, margins=18)

    def work_page(self) -> nui.Widget:
        text = nui.Label("Le calcul tourne dans un autre thread : la fenêtre reste vive.", wrap=True)
        self.progress = nui.ProgressBar()
        self.start = nui.Button("Lancer le calcul", button_style=nui.ButtonStyle.ACCENT)
        self.start.on_clicked(self.compute)
        return nui.Column(text, self.progress, self.start, spacing=12, margins=18)

    def add_task(self) -> None:
        if self.entry.text:
            self.list.append(nui.ListItem(self.entry.text, "Ajoutée à l'instant", "check"))
            self.entry.text = ""
        self.entry.focus()

    async def action(self, id: str) -> None:
        if id != "clear":
            return
        buttons = [("Vider", nui.ButtonRole.DESTRUCTIVE), ("Annuler", nui.ButtonRole.CANCEL)]
        question = "Toutes les tâches seront retirées."
        if await aio.show_message("Vider la liste ?", question, buttons, kind=nui.DialogKind.QUESTION, owner=self.window) == 0:
            self.list.clear()
            self.window.toast("Liste vidée", nui.Tone.SUCCESS)

    async def compute(self) -> None:
        self.start.enabled = False
        for step in range(1, 21):
            await asyncio.to_thread(time.sleep, 0.06)
            self.progress.value = step / 20
        self.start.enabled = True
        self.window.toast("Calcul terminé", nui.Tone.SUCCESS)


if __name__ == "__main__":
    with nui.Application("org.exemple.taches") as app:
        tasks = Tasks()
        aio.run(app)

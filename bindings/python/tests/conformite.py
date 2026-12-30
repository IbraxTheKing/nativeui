"""Conformité de la liaison Python : les scénarios de docs/ffi/conformite.md.

    python tests/conformite.py            application sans affichage
    python tests/conformite.py natif      interface réelle du système
"""

import asyncio
import contextlib
import datetime
import faulthandler
import gc
import os
import signal
import sys
import threading
import time
import traceback
import weakref
from pathlib import Path

import nativeui as nui
from nativeui import _native, aio, testing

NATIVE = sys.argv[1:] == ["natif"]
failures = 0
scenario = ""


def check(ok, what=""):
    global failures
    if not ok:
        failures += 1
        print(f"  ÉCHEC {scenario}:{sys._getframe(1).f_lineno} {what}")


def fails(error, function, *arguments, **options):
    global failures
    try:
        function(*arguments, **options)
    except error as e:
        if str(e):
            return
    except Exception as e:
        print(f"  reçu : {e!r}")
    failures += 1
    print(f"  ÉCHEC {scenario}:{sys._getframe(1).f_lineno} : {error.__name__} attendue")


def handler(calls):
    """Une fonction, et de quoi savoir si elle est encore tenue."""

    def function(*data):
        calls.append(data)

    return function, weakref.ref(function)


def settle(app, ms=50):
    """Sans affichage seulement : la boucle du système ne tourne qu'une fois."""
    t = nui.Timer(ms, app.quit)
    t.start()
    app.run()
    t.stop()


def until(ready):
    """Laisse tourner la boucle jusqu'à ce que `ready` soit vrai, dix secondes au plus : une
    machine chargée peut être lente."""
    limit = time.monotonic() + 10
    yield
    while not ready() and time.monotonic() < limit:
        yield


# Un scénario rend la main par `yield` pour laisser tourner la boucle un instant.


def before_application():
    check(len(nui.version()) >= 5)
    check(not nui.is_ui_thread())
    fails(nui.InvalidStateError, nui.Label, "x")
    calls = []
    f, held = handler(calls)
    check(nui.post(f) is False)
    del f
    check(held() is None and not calls and not _native.slots)


def windows(app):
    w, label = nui.Window("Fenêtre"), nui.Label("contenu")
    gone, child_gone = [], []
    f, held = handler(gone)
    w.on_destroyed(f)
    del f
    label.on_destroyed(lambda: child_gone.append(1))
    w.resize(480, 320)
    fails(nui.InvalidArgumentError, w.resize, 0, 320)
    w.set_child(label)
    w.show()
    yield
    check(w.is_alive)
    w.close()
    check(len(gone) == 1 and held() is None and child_gone == [1])
    fails(nui.DestroyedError, setattr, w, "title", "x")
    fails(nui.DestroyedError, setattr, label, "text", "x")
    check("détruit" in repr(label))


def closing(app):
    w, asked = nui.Window("Fermeture"), []
    w.on_close_requested(lambda: asked.append(1))
    w.confirm_close = True
    testing.close(w)
    check(len(asked) == 1 and w.is_alive)
    w.confirm_close = False
    testing.close(w)
    check(len(asked) == 2 and not w.is_alive)
    # Avec le système, c'est ainsi que finit le programme : voir `main`.
    if not NATIVE:
        closed = last_window(app)
        app.run()
        closed()


def last_window(app):
    """La dernière fenêtre fermée arrête la boucle. Rend ce qui le vérifie ensuite."""
    app.set_quit_on_last_window(True)
    w = nui.Window("Dernière")
    w.show()
    t = nui.Timer(20, lambda: w.is_alive and w.close())
    t.start()

    def closed():
        check(not w.is_alive)
        t.stop()
        app.set_quit_on_last_window(False)

    return closed


def widgets(app):
    items = ["un", "deux", "trois"]
    label = nui.Label("a", text_style=nui.TextStyle.TITLE, margins=(1, 2, 3, 4), tooltip="aide")
    label.text = "héhé 🎉"
    check(label.text == "héhé 🎉" and label.tooltip == "aide" and label.margins == (1, 2, 3, 4))
    fails(nui.InvalidArgumentError, setattr, label, "tone", 99)
    fails(nui.InvalidArgumentError, setattr, label, "text", "a\0b")
    fails(TypeError, setattr, label, "text", 3)
    fails(TypeError, nui.Label, "x", inconnue=1)

    button = nui.Button("Enregistrer", icon="save", button_style=nui.ButtonStyle.ACCENT)
    check(button.text == "Enregistrer" and button.icon == "save")
    fails(ValueError, setattr, button, "icon", "icône-inconnue")
    check(button.icon == "save")

    line, text = nui.LineEdit("abc", placeholder="?"), nui.TextEdit("a\nb")
    check(line.text == "abc" and text.text == "a\nb")
    box = nui.CheckBox("Option", True)
    check(box.checked is True)
    box.checked = False
    check(box.checked is False)
    slider = nui.Slider(0, 10, 1, value=4)
    check(slider.value == 4)
    fails(nui.InvalidArgumentError, nui.Slider, 10, 0, 1)

    choice = nui.Choice(items)
    check(choice.current is None)
    choice.current = 2
    check(choice.current == 2)
    fails(nui.InvalidArgumentError, setattr, choice, "current", 3)
    fails(nui.InvalidArgumentError, setattr, choice, "current", -2)

    rows = nui.List(items)
    rows.insert(1, nui.ListItem("un et demi", "sous-titre", "folder"))
    rows.append("quatre")
    rows.remove(0)
    check(len(rows) == 4)
    fails(nui.InvalidArgumentError, rows.remove, 2, 5)
    rows.current = 2
    check(rows.current == 2)
    rows.current = None
    check(rows.current is None)
    rows.clear()
    check(len(rows) == 0 and bool(rows))

    date = nui.DatePicker(datetime.date(2028, 2, 29))
    check(date.date == datetime.date(2028, 2, 29))
    date.date = None
    check(date.date is None)

    image = nui.Image()
    image.set_rgba(2, 1, bytes([255, 0, 0, 255, 0, 255, 0, 255]))
    fails(nui.InvalidArgumentError, image.set_rgba, 2, 2, b"abc")
    label.foreground = (200, 0, 0)
    label.foreground = None
    fails(ValueError, setattr, label, "background", (300, 0, 0))
    label.align = (nui.Align.CENTER, nui.Align.START)
    label.style = "margin: 4"
    fails(nui.InvalidArgumentError, setattr, label, "style", "margin 4 {")
    label.accessible_name = "Titre"
    app.set_style_sheet("essai", "label { margin: 2; }")
    app.remove_style_sheet("essai")

    # Oublié de Python et sans parent, un widget disparaît.
    handle = label.handle
    del label
    gc.collect()
    check(not _native.lib.nui_object_is_alive(handle))


def events(_):
    button, clicks = nui.Button("Clic"), []
    f, held = handler(clicks)
    button.on_clicked(f)
    del f
    testing.click(button)
    testing.click(button)
    check(clicks == [(), ()])
    line, typed, entered = nui.LineEdit(), [], []
    line.on_text_changed(typed.append)
    line.on_activated(lambda: entered.append(1))
    line.text = "programme"
    check(typed == [])
    testing.type_text(line, "été")
    testing.activate(line)
    check(typed == ["été"] and entered == [1] and line.text == "été")
    seen = []
    switch, field, choice = nui.Switch(), nui.NumberField(0, 5, 0.5), nui.Choice(["a", "b"], nui.ChoiceKind.SEGMENTED)
    switch.on_toggled(seen.append)
    field.on_value_changed(seen.append)
    choice.on_selection_changed(seen.append)
    testing.toggle(switch, True)
    testing.set_value(field, 2.5)
    testing.select(choice, 1)
    check(seen == [True, 2.5, 1] and seen[0] is True)
    card = nui.Card(nui.Label("carte"))
    card.on_clicked(lambda: seen.append("carte"))
    testing.click(card)
    check(seen[-1] == "carte")
    fails(TypeError, button.on_clicked, None)
    button.destroy()
    check(held() is None)


def actions(_):
    w, seen, pages = nui.Window("Commandes"), [], []
    w.on_action(seen.append)
    w.on_page_changed(pages.append)
    w.add_action("add", "Ajouter", "add")
    testing.action(w, "add")
    recent = nui.Menu("Récents").add_item("recent.1", "notes.txt")
    file = nui.Menu("Fichier").add_item("file.save", "Enregistrer", "save", "Primary+S").add_separator().add_submenu(recent)
    fails(nui.InvalidArgumentError, file.add_item, "x", "X", None, "Primary+Rien")
    file.set_enabled("recent.1", False)
    fails(nui.InvalidArgumentError, file.set_enabled, "absent", False)
    w.set_menu_bar(file)
    testing.action(w, "file.save")
    check(seen == ["add", "file.save"])
    one = nui.Label("1")
    w.add_page("one", "Première", one, "home")
    w.add_page("two", "Seconde", nui.Label("2"))
    check(w.current_page == "one")
    w.current_page = "two"
    check(pages == ["one", "two"])
    fails(nui.InvalidArgumentError, setattr, w, "current_page", "trois")
    fails(nui.InvalidStateError, w.set_child, one)
    fails(nui.InvalidStateError, one.destroy)
    label, picked = nui.Label("menu", context_menu=file), []
    label.on_action(picked.append)
    testing.action(label, "file.save")
    check(picked == ["file.save"])
    w.close()
    check(not one.is_alive)


def errors(app):
    label = nui.Label("x")
    fails(UnicodeError, setattr, label, "text", "\ud800")
    check(label.text == "x")
    try:
        label.style = "}"
    except nui.NativeUIError as e:
        check(e.code == 2 and len(str(e)) > 5)
    fails(nui.InvalidArgumentError, _native.lib.nui_button_set_text, label.handle, b"x")
    fails(nui.InvalidStateError, testing.HeadlessApplication)
    fails(nui.NativeUIError, testing.panic)
    label.text = "encore là"
    check((app.platform == nui.Platform.HEADLESS) != NATIVE)
    if not NATIVE:
        check(app.support(nui.Capability.NOTIFICATIONS) == nui.Support.UNSUPPORTED)
        fails(nui.UnsupportedError, app.notify, "a", "b")


def ownership(app):
    alive = _native.lib.nui_object_is_alive
    a, b = nui.Label("a"), nui.Label("b")
    row = nui.Row()
    column = nui.Column(a, row, spacing=4)
    column.insert(0, b)
    row.add(a)
    check(len(column) == 2 and len(row) == 1)
    fails(nui.InvalidArgumentError, row.add, column)
    w = nui.Window("Parent")
    fails(nui.InvalidArgumentError, row.add, w)
    # Oublié de Python mais placé, un widget reste ; retiré, il disparaît.
    handle = a.handle
    del a
    gc.collect()
    check(alive(handle))
    row.clear()
    check(not alive(handle))
    kept = nui.Label("gardé")
    w.set_child(kept)
    w.set_child(column)
    check(kept.is_alive)
    handle = w.handle
    w.show()
    del w
    gc.collect()
    check(alive(handle))
    _native.lib.nui_object_destroy(handle)
    check(not column.is_alive and not b.is_alive and kept.is_alive)

    tabs, page = nui.Tabs(), nui.Label("1")
    tabs.add(page, "Un")
    tabs.add(nui.Label("2"), "Deux", "document", closable=True)
    stack = nui.Stack(page)
    check(len(tabs) == 1 and stack.current == 0)
    tabs.remove(0)
    check(len(tabs) == 0 and tabs.current is None)


def callbacks(app):
    # Détruire l'objet, puis sa fenêtre, pendant le rappel.
    button, seen = nui.Button("x"), []

    def destroy():
        button.destroy()
        seen.append(button.is_alive)

    button.on_clicked(destroy)
    button.on_clicked(lambda: seen.append("jamais"))
    testing.click(button)
    check(seen == [False])
    w = nui.Window("x", nui.Button("Fermer"))
    closer = nui.Button("Fermer")
    w.set_child(closer)
    closer.on_clicked(w.close)
    testing.click(closer)
    check(not w.is_alive and not closer.is_alive)

    button, once = nui.Button("x"), []
    f, held = handler(once)

    def only():
        f()
        c.disconnect()

    c = button.on_clicked(only)
    testing.click(button)
    testing.click(button)
    check(len(once) == 1)
    c.disconnect()
    with button.on_clicked(f):
        testing.click(button)
    testing.click(button)
    check(len(once) == 2)
    del f, only
    gc.collect()
    check(held() is None)

    # Une exception ressort du geste, ou de la boucle.
    def broken():
        raise KeyError("dans un rappel")

    button.on_clicked(broken)
    errors = []
    app.on_error = errors.append
    testing.click(button)
    check(len(errors) == 1 and isinstance(errors[0], KeyError))
    app.on_error = None
    # Elle arrêterait la boucle du système, qui tourne déjà.
    if not NATIVE:
        fails(KeyError, testing.click, button)
        nui.post(broken)
        fails(KeyError, app.run)

    # Rendu, un minuteur en marche continue.
    beats = []
    nui.Timer(1, lambda: beats.append(1)).start()
    timer = nui.Timer(1, lambda: beats.append(2))
    timer.start()
    yield from until(lambda: beats.count(1) >= 2 and beats.count(2) >= 2)
    check(beats.count(1) >= 2 and beats.count(2) >= 2)
    timer.stop()


def threads(app):
    label, seen, wrong, order = nui.Label("fil"), [], [], []
    handle = label.handle

    def work(label):
        try:
            label.text = "x"
        except nui.WrongThreadError:
            wrong.append(1)
        for i in range(500):
            nui.post(order.append, i)
        nui.post(lambda: seen.append(nui.is_ui_thread()))

    # Le thread tient la dernière référence : elle disparaît hors de l'interface.
    t = threading.Thread(target=work, args=(label,))
    del label
    t.start()
    t.join()
    del t
    gc.collect()
    check(wrong == [1] and not order)
    yield from until(lambda: seen and not _native.lib.nui_object_is_alive(handle))
    check(order == list(range(500)) and seen == [True])
    check(not _native.lib.nui_object_is_alive(handle))

    if NATIVE:
        return

    # La boucle endormie laisse les autres threads travailler, et se réveille.
    def count():
        time.sleep(0.05)
        nui.post(app.quit)

    t = threading.Thread(target=count)
    t.start()
    app.run()
    t.join()

    if hasattr(signal, "raise_signal") and sys.platform != "win32":
        t = threading.Timer(0.05, os.kill, (os.getpid(), signal.SIGINT))
        t.start()
        try:
            app.run()
            check(False, "Ctrl+C ignoré")
        except KeyboardInterrupt:
            pass
        t.join()


def services(app):
    if not NATIVE:
        got = []
        nui.show_message("Supprimer ?", "", [("Supprimer", nui.ButtonRole.DESTRUCTIVE), "Annuler"], got.append, kind=nui.DialogKind.WARNING)
        check(got == [])
        testing.answer_dialog(0)
        nui.show_text_prompt("Nom", got.append, initial_text="a.txt")
        testing.answer_dialog(0, "b.txt")
        nui.show_text_prompt("Nom", got.append)
        testing.answer_dialog(1)
        check(got == [0, "b.txt", None], got)
        before = len(_native.slots)
        fails(nui.InvalidArgumentError, nui.show_message, "x", "", [])
        check(len(_native.slots) == before)
        files = [Path("/tmp/a.png"), Path("/tmp/é.jpg")]
        nui.show_file_dialog(nui.FileDialogMode.OPEN_MANY, got.append, "Ouvrir", "/tmp", filters=[("Images", "png;jpg")])
        testing.answer_files(files)
        check(got[-1] == files)
        app.set_clipboard_text("copié")
        app.request_clipboard_text(got.append)
        settle(app)
        check(got[-1] == "copié")
        with app.on_appearance_changed(got.append):
            app.set_color_scheme(nui.ColorScheme.DARK)
            settle(app)
            check(got[-1] is True and app.is_dark)
            app.set_color_scheme(nui.ColorScheme.SYSTEM)

    # asyncio : dans le thread de l'interface, sans la figer.
    button, label = nui.Button("x"), nui.Label("")

    async def slow():
        await asyncio.sleep(0.02)
        label.text = "fait"

    async def main():
        button.on_clicked(slow)
        testing.click(button)
        await asyncio.gather(*(asyncio.sleep(0.05) for _ in range(20)))
        check(label.text == "fait" and nui.is_ui_thread())
        server = await asyncio.start_server(lambda _, w: (w.write(b"salut"), w.close()), "127.0.0.1", 0)
        reader, writer = await asyncio.open_connection(*server.sockets[0].getsockname())
        check(await reader.read() == b"salut")
        writer.close()
        server.close()
        check(await asyncio.get_running_loop().run_in_executor(None, nui.is_ui_thread) is False)
        if not NATIVE:
            answer = asyncio.ensure_future(aio.show_message("?", buttons=["Oui", "Non"]))
            await asyncio.sleep(0)
            testing.answer_dialog(1)
            check(await answer == 1)
            check(await aio.clipboard_text(app) == "copié")
        return "fini"

    # Le programme natif tourne déjà dans `aio.run`.
    if NATIVE:
        yield main()
        return
    start = time.monotonic()
    check(aio.run(app, main()) == "fini")
    check(time.monotonic() - start < 5)

    async def broken():
        raise KeyError("dans une coroutine")

    nui.post(broken)
    fails(KeyError, aio.run, app)
    nui.post(broken)
    fails(RuntimeError, app.run)


def dialogs(app):
    w = nui.Window("Dialogues")
    w.show()
    d, chosen, closed = nui.Dialog(w, "Réglages", nui.Label("contenu")), [], []
    d.on_action(chosen.append)
    d.on_closed(lambda: closed.append(1))
    d.add_button("ok", "Valider", nui.ButtonRole.DEFAULT)
    d.show()
    yield
    testing.action(d, "ok")
    testing.close(d)
    check(chosen == ["ok"] and closed == [1] and d.is_alive)
    d.show()
    handle = d.handle
    del d
    gc.collect()
    check(_native.lib.nui_object_is_alive(handle))
    _native.lib.nui_test_close(handle)
    yield
    check(len(closed) == 2 and not _native.lib.nui_object_is_alive(handle))
    w.close()


class Gauge(nui.Canvas):
    """Un widget écrit par le programme, dessiné."""

    def __init__(self, value):
        super().__init__()
        self.value = value
        self.on_key_pressed(lambda key: self.set({"Left": self.value - 1, "Right": self.value + 1}.get(key, self.value)))
        self.on_pointer_down(lambda e: self.set(int(e.x * 10 / self.size[0])))
        self.update()

    def set(self, value):
        self.value = value
        self.update()

    def measure(self, width):
        return 100, 20

    def paint(self, drawing, width, height):
        drawing.rect(0, 0, width, height).paint((224, 224, 224))
        drawing.rect(0, 0, width * self.value / 10, height).paint((53, 132, 228))
        drawing.text(width / 2, height / 2, f"{self.value * 10} %", 12, (0, 0, 0), bold=True, horizontal=nui.Align.CENTER)


class Setting(nui.Row):
    """Un composant fait d'autres widgets."""

    def __init__(self, title, on_changed):
        self.toggle = nui.Switch()
        super().__init__(nui.Label(title), self.toggle)
        self.toggle.on_toggled(on_changed)


def components(app):
    gauge = Gauge(4)
    testing.resize(gauge, 100, 20)
    check(testing.drawing(gauge) == (
        "path M 0 0 L 100 0 L 100 20 L 0 20 Z fill #e0e0e0ff\n"
        "path M 0 0 L 40 0 L 40 20 L 0 20 Z fill #3584e4ff\n"
        'text 50 10 "40 %" 12 Bold #000000ff Center Middle\n'
    ))
    testing.key(gauge, "Right")
    check(gauge.value == 5)
    seen = []
    gauge.on_pointer_moved(seen.append)
    gauge.on_pointer_up(seen.append)
    testing.pointer_down(gauge, 75, 10)
    testing.pointer_move(gauge, 80, 11)
    testing.pointer_up(gauge, 80, 11)
    check(gauge.value == 7 and seen == [(80, 11, nui.PointerButton.NONE, 0), (80, 11, nui.PointerButton.PRIMARY, 1)])

    d = nui.Drawing()
    fails(nui.InvalidStateError, lambda: d.line_to(1, 1))
    fails(nui.InvalidStateError, d.pop_clip)
    fails(nui.InvalidArgumentError, lambda: d.circle(0, 0, -1))
    fails(nui.InvalidArgumentError, lambda: d.move_to(float("nan"), 0))

    changes = []
    setting = Setting("Son", changes.append)
    testing.toggle(setting.toggle, True)
    check(changes == [True])
    w = nui.Window("Jauge", nui.Column(gauge, setting))
    w.show()
    # Placés : Python peut les oublier, ils continuent.
    handle = gauge.handle
    kept = weakref.ref(gauge)
    del gauge, setting
    gc.collect()
    check(kept() is not None)
    yield
    check('"70 %"' in testing.drawing(kept()) and (not NATIVE or kept().size[0] >= 100))
    w.close()
    gc.collect()
    check(kept() is None and not _native.lib.nui_object_is_alive(handle))


SCENARIOS = {
    "fenetres": windows, "fermeture": closing, "widgets": widgets, "evenements": events, "commandes": actions, "erreurs": errors,
    "propriete": ownership, "rappels": callbacks, "threads": threads, "services": services, "dialogues": dialogs, "composants": components,
}


def steps(app):
    """Tous les scénarios, étape par étape."""
    global scenario
    for scenario, function in SCENARIOS.items():
        with reported():
            # Certains n'ont rien à attendre.
            yield from function(app) or ()
        yield


@contextlib.contextmanager
def reported():
    global failures
    before = failures
    try:
        yield
    except Exception:
        failures += 1
        traceback.print_exc()
    print(("ok " if failures == before else "ÉCHEC ") + scenario, flush=True)


def native(app):
    """Tout dans la seule boucle du système."""
    closed = []

    async def drive():
        for waited in steps(app):
            if waited is not None:
                await waited
            await asyncio.sleep(0.1)
        closed.append(last_window(app))

    nui.post(drive)
    aio.run(app)
    check(len(closed) == 1)
    closed[0]()
    fails(nui.InvalidStateError, app.run)


def ending(app, survivor):
    calls = []
    nui.post(lambda: calls.append(2))
    # Après la boucle du système, on ne crée plus rien.
    if not NATIVE:
        button = nui.Button("se tient lui-même")
        button.on_clicked(lambda: calls.append(button))
        nui.Timer(1, lambda: calls.append(1)).start()
        nui.show_message("x", on_response=calls.append)
    app.close()
    app.close()
    check(not calls and not _native.slots, _native.slots)
    check(not survivor.is_alive and not nui.is_ui_thread())
    fails(nui.InvalidStateError, setattr, survivor, "text", "x")


def main():
    global scenario
    faulthandler.dump_traceback_later(60, exit=True)
    if sys.platform == "win32":
        sys.stdout.reconfigure(encoding="utf-8")
    scenario = "sans-application"
    with reported():
        before_application()
    for _ in range(1 if NATIVE else 2):
        app = nui.Application("ax.ibr.nativeui.conformite") if NATIVE else testing.HeadlessApplication()
        app.set_quit_on_last_window(False)
        survivor = nui.Label("survivant")
        if NATIVE:
            native(app)
        else:
            for _ in steps(app):
                settle(app)
        scenario = "arret"
        with reported():
            ending(app, survivor)
    print(f"{failures} vérification(s) en échec" if failures else "Conforme.")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())

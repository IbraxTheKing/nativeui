"""Pour les tests : application sans affichage, gestes simulés.

Les gestes lèvent l'exception sortie d'un rappel. Sans garantie de version.
"""

import ctypes
from typing import Optional, Sequence

from ._application import Application
from ._native import index, lib, optional, path, rethrow, text
from ._objects import PathLike, Widget


__all__ = ["HeadlessApplication", "activate", "action", "answer_dialog", "answer_files", "click", "close", "panic", "select", "set_value", "toggle", "type_text"]


class HeadlessApplication(Application):
    """Application sans affichage, avec une vraie boucle. Se recrée après `close`."""

    def __init__(self, id: str = "ax.ibr.nativeui.essais") -> None:
        self._start(lib.nui_test_application_create(text(id)))


def _done(function: str, *arguments: object) -> None:
    try:
        getattr(lib, function)(*arguments)
    finally:
        rethrow()


def click(widget: Widget) -> None:
    _done("nui_test_click", widget._h)


def type_text(widget: Widget, value: str) -> None:
    _done("nui_test_type", widget._h, text(value))


def activate(widget: Widget) -> None:
    """Touche Entrée."""
    _done("nui_test_activate", widget._h)


def toggle(widget: Widget, checked: bool) -> None:
    _done("nui_test_toggle", widget._h, checked)


def set_value(widget: Widget, value: float) -> None:
    _done("nui_test_set_value", widget._h, value)


def select(widget: Widget, position: Optional[int]) -> None:
    _done("nui_test_select", widget._h, index(position))


def action(widget: Widget, id: str) -> None:
    _done("nui_test_action", widget._h, text(id))


def close(widget: Widget) -> None:
    """Ferme une fenêtre ou un dialogue, comme l'utilisateur."""
    _done("nui_test_close", widget._h)


def answer_dialog(button: Optional[int], value: str = "") -> None:
    """Répond au plus ancien message ; `value` pour une demande de texte."""
    _done("nui_test_answer_dialog", index(button), optional(value))


def answer_files(files: Sequence[PathLike]) -> None:
    data = [path(f) for f in files]
    _done("nui_test_answer_files", (ctypes.c_char_p * len(data))(*data), len(data))


def panic() -> None:
    """Provoque un défaut interne."""
    _done("nui_test_panic")

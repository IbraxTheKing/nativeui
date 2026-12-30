"""Pour les tests : application sans affichage, gestes simulés.

Les gestes lèvent l'exception sortie d'un rappel. Sans garantie de version.
"""

import ctypes
from typing import Optional, Sequence

from . import _abi
from ._application import Application
from ._native import index, lib, optional, path, rethrow, text
from ._objects import Canvas, PathLike, Widget


__all__ = [
    "HeadlessApplication", "activate", "action", "answer_dialog", "answer_files", "click", "close", "drawing", "key", "panic", "pointer_down",
    "pointer_move", "pointer_up", "resize", "select", "set_value", "toggle", "type_text",
]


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


def resize(canvas: Canvas, width: int, height: int) -> None:
    """Donne cette taille à une surface."""
    _done("nui_test_canvas_resize", canvas._h, width, height)


def pointer_down(canvas: Canvas, x: float, y: float) -> None:
    _done("nui_test_canvas_pointer", canvas._h, _abi.EVENT_POINTER_DOWN, x, y)


def pointer_move(canvas: Canvas, x: float, y: float) -> None:
    _done("nui_test_canvas_pointer", canvas._h, _abi.EVENT_POINTER_MOVED, x, y)


def pointer_up(canvas: Canvas, x: float, y: float) -> None:
    _done("nui_test_canvas_pointer", canvas._h, _abi.EVENT_POINTER_UP, x, y)


def key(canvas: Canvas, name: str) -> None:
    """Touche, écrite comme un raccourci : « Left », « Primary+S »."""
    _done("nui_test_canvas_key", canvas._h, text(name))


def drawing(canvas: Canvas) -> str:
    """Ce que montre une surface, une opération par ligne."""
    result: str = lib.nui_test_canvas_drawing(canvas._h)
    return result


def panic() -> None:
    """Provoque un défaut interne."""
    _done("nui_test_panic")

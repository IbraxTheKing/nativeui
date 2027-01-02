"""Application, travail dans l'interface, questions à l'utilisateur."""

import atexit
import contextlib
import ctypes
import signal
import socket
import threading
from pathlib import Path
from typing import Any, Callable, Iterator, List, Optional, Sequence, Tuple, Union

from . import _abi, _events, _native
from ._enums import ButtonRole, Capability, ColorScheme, DialogKind, FileDialogMode, Platform, Politeness, Support
from ._native import InvalidStateError, NativeUIError, give, lib, optional, path, rethrow, text, texts
from ._objects import Connection, PathLike, Widget, _color, _read, connect
from ._structs import NuiFileFilter


def version() -> str:
    """Version de la bibliothèque NativeUI."""
    return lib.nui_version().decode()


def is_ui_thread() -> bool:
    return bool(lib.nui_is_ui_thread())


def post(function: Callable[..., Any], *arguments: Any) -> bool:
    """Exécute `function(*arguments)` dans le thread de l'interface. **S'appelle de
    n'importe quel thread**, et rend la main tout de suite. False si l'application
    n'existe pas ou plus : la fonction est alors oubliée."""
    try:
        lib.nui_application_post(*give(function, lambda _: arguments))
    except InvalidStateError:
        return False
    return True


@contextlib.contextmanager
def _interruptible() -> Iterator[None]:
    """Ctrl+C pendant que la boucle attend.

    Python ne traite un signal qu'entre deux instructions, et la boucle native n'en
    exécute aucune : à l'arrivée d'un signal, un thread réveille donc l'interface.
    Là, KeyboardInterrupt surgirait n'importe où dans un rappel ; on arrête plutôt
    la boucle, et `run` la lève.
    """
    if threading.current_thread() is not threading.main_thread():
        yield
        return
    inside, outside = socket.socketpair()
    with inside, outside:
        outside.setblocking(False)
        previous = signal.set_wakeup_fd(outside.fileno(), warn_on_full_buffer=False)
        if previous != -1:
            # Un autre s'en sert déjà : ne rien lui prendre.
            signal.set_wakeup_fd(previous)
            yield
            return

        def wait() -> None:
            while inside.recv(64) != b"":
                post(lambda: None)

        # Un gestionnaire choisi par le programme garde la main.
        ours = signal.getsignal(signal.SIGINT) is signal.default_int_handler
        if ours:
            signal.signal(signal.SIGINT, lambda *_: _native.fail(KeyboardInterrupt()))
        waiter = threading.Thread(target=wait, name="nativeui-signaux", daemon=True)
        waiter.start()
        try:
            yield
        finally:
            if ours:
                signal.signal(signal.SIGINT, signal.default_int_handler)
            signal.set_wakeup_fd(-1)
            outside.shutdown(socket.SHUT_RDWR)
            waiter.join()


class Application:
    """L'application, une par processus. La créer d'abord, sur le thread principal.

    `close` la détruit avec tout ce qui reste ; c'est fait à la fin du programme, ou
    à la sortie d'un bloc `with`.
    """

    def __init__(self, id: str = "ax.ibr.nativeui.application") -> None:
        self._start(lib.nui_application_create(text(id)))

    def _start(self, handle: int) -> None:
        self._h = handle
        _native.running = handle
        atexit.register(self.close)

    def __enter__(self) -> "Application":
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def close(self) -> None:
        """Détruit l'application. Sans effet la seconde fois."""
        if _native.running != self._h or not is_ui_thread():
            return
        lib.nui_object_destroy(self._h)
        _native.running = None
        _native.on_error = None
        atexit.unregister(self.close)

    def run(self) -> None:
        """Fait tourner la boucle jusqu'à `quit` ou à la fermeture de la dernière
        fenêtre, une seule fois. Lève l'exception sortie d'un rappel, Ctrl+C compris."""
        rethrow()
        with _interruptible():
            lib.nui_application_run(self._h)
        rethrow()

    @property
    def is_running(self) -> bool:
        """Vrai pendant `run`."""
        return _native.running == self._h and _is_running(self._h)

    def quit(self) -> None:
        lib.nui_application_quit(self._h)

    @property
    def on_error(self) -> Optional[Callable[[BaseException], Any]]:
        """Fonction qui reçoit les exceptions sorties des rappels, au lieu d'arrêter la
        boucle. None : `run` les lève."""
        return _native.on_error

    @on_error.setter
    def on_error(self, function: Optional[Callable[[BaseException], Any]]) -> None:
        _native.on_error = function

    def set_quit_on_last_window(self, quit: bool) -> None:
        lib.nui_application_set_quit_on_last_window(self._h, quit)

    @property
    def handle(self) -> int:
        return self._h

    def set_color_scheme(self, scheme: ColorScheme) -> None:
        lib.nui_application_set_color_scheme(self._h, scheme)

    def set_accent_color(self, color: Optional[Tuple[int, ...]]) -> None:
        """None : celle de l'utilisateur."""
        lib.nui_application_set_accent_color(self._h, _color(color))

    @property
    def is_dark(self) -> bool:
        return _is_dark(self._h)

    @property
    def locale(self) -> str:
        """Langue du système, « fr-FR »."""
        return lib.nui_application_locale(self._h)

    def set_style_sheet(self, name: str, source: str) -> None:
        lib.nui_application_set_style_sheet(self._h, text(name), text(source))

    def remove_style_sheet(self, name: str) -> None:
        lib.nui_application_remove_style_sheet(self._h, text(name))

    def announce(self, message: str, when: Politeness = Politeness.POLITE) -> None:
        """Fait dire un message aux lecteurs d'écran."""
        lib.nui_application_announce(self._h, text(message), when)

    @property
    def platform(self) -> Platform:
        return Platform(_platform(self._h))

    @property
    def toolkit(self) -> str:
        """« GTK 4.14 / libadwaita 1.5 »."""
        return lib.nui_application_toolkit(self._h)

    def support(self, feature: Capability) -> Support:
        """Ce système sait-il le faire ?"""
        result = ctypes.c_int32()
        lib.nui_application_support(self._h, feature, ctypes.byref(result))
        return Support(result.value)

    def set_clipboard_text(self, value: str) -> None:
        lib.nui_application_set_clipboard_text(self._h, text(value))

    def request_clipboard_text(self, function: Callable[[Optional[str]], Any]) -> None:
        lib.nui_application_request_clipboard_text(self._h, *give(function, _events.optional_text))

    def open_uri(self, uri: str) -> None:
        lib.nui_application_open_uri(self._h, text(uri))

    def notify(self, title: str, body: str = "") -> None:
        lib.nui_application_notify(self._h, text(title), text(body))

    def move_to_trash(self, file: PathLike) -> None:
        lib.nui_application_move_to_trash(self._h, path(file))

    def reveal_file(self, file: PathLike) -> None:
        lib.nui_application_reveal_file(self._h, path(file))

    def on_started(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_STARTED, function, _events.nothing)

    def on_suspended(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_SUSPENDED, function, _events.nothing)

    def on_resumed(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_RESUMED, function, _events.nothing)

    def on_closing(self, function: Callable[[], Any]) -> Connection:
        """La boucle est arrêtée, les widgets existent encore."""
        return connect(self._h, _abi.EVENT_CLOSING, function, _events.nothing)

    def on_appearance_changed(self, function: Callable[[bool], Any]) -> Connection:
        """`function(sombre)`."""
        return connect(self._h, _abi.EVENT_APPEARANCE_CHANGED, function, _events.checked)


_is_dark = _read("nui_application_is_dark", ctypes.c_int32, bool)
_is_running = _read("nui_application_is_running", ctypes.c_int32, bool)
_platform = _read("nui_application_platform", ctypes.c_int32)


# ── Questions ───────────────────────────────────────────────────────────


def show_message(
    title: str,
    message: str = "",
    buttons: Sequence[Union[str, Tuple[str, ButtonRole]]] = ("OK",),
    on_response: Callable[[Optional[int]], Any] = lambda _: None,
    *,
    kind: DialogKind = DialogKind.INFO,
    owner: Optional[Widget] = None,
) -> None:
    """Message du système. `on_response` reçoit la position du bouton choisi, ou None
    si le message est refermé. Rend la main tout de suite."""
    pairs = [(b, ButtonRole.NORMAL) if isinstance(b, str) else b for b in buttons]
    labels, count = texts([b[0] for b in pairs])
    roles = (ctypes.c_int32 * count)(*(b[1] for b in pairs))
    lib.nui_show_message(owner and owner._h, kind, text(title), optional(message), labels, roles, count, *give(on_response, _events.index))


def show_text_prompt(
    title: str,
    on_answer: Callable[[Optional[str]], Any],
    message: str = "",
    initial_text: str = "",
    accept: str = "OK",
    cancel: str = "Annuler",
    *,
    owner: Optional[Widget] = None,
) -> None:
    """Demande un texte. `on_answer` reçoit la réponse, ou None."""
    fields = text(title), optional(message), optional(initial_text), text(accept), text(cancel)
    lib.nui_show_text_prompt(owner and owner._h, *fields, *give(on_answer, _events.answer))


def show_file_dialog(
    mode: FileDialogMode,
    on_chosen: Callable[[List[Path]], Any],
    title: str = "",
    directory: Optional[PathLike] = None,
    file_name: Optional[str] = None,
    filters: Sequence[Tuple[str, str]] = (),
    *,
    owner: Optional[Widget] = None,
) -> None:
    """Sélecteur de fichiers. `on_chosen` reçoit les chemins, aucun si l'utilisateur
    renonce. `filters` : [("Images", "png;jpg")]."""
    c_filters = (NuiFileFilter * len(filters))(*(NuiFileFilter(text(n), text(e)) for n, e in filters))
    fields = text(title), None if directory is None else path(directory), optional(file_name)
    lib.nui_show_file_dialog(owner and owner._h, mode, *fields, c_filters, len(filters), *give(on_chosen, _events.paths))

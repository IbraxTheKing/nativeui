"""Bibliothèque native : chargement, erreurs et rappels.

Le verrou de Python (GIL) est relâché pendant chaque appel, boucle d'événements
comprise, et repris pour chaque rappel : les autres threads avancent pendant que
l'interface attend.
"""

import ctypes
import ctypes.util
import inspect
import itertools
import os
import sys
from pathlib import Path
from typing import Any, Callable, Dict, Optional, Tuple

from . import _abi
from ._structs import NuiCallback, NuiDestroy


class NativeUIError(Exception):
    """Appel refusé, ou impossible sur ce système. `code` : le NuiStatus."""

    code = 0

    def __init__(self, message: str, code: int = 0) -> None:
        super().__init__(message)
        self.code = code or self.code


class InvalidArgumentError(NativeUIError, ValueError):
    """Valeur refusée ; rien n'a changé."""

    code = _abi.ERROR_INVALID_ARGUMENT


class DestroyedError(NativeUIError, ReferenceError):
    """L'objet n'existe plus."""

    code = _abi.ERROR_INVALID_HANDLE


class WrongThreadError(NativeUIError, RuntimeError):
    """Pas le thread de l'interface : passer par `nativeui.post`."""

    code = _abi.ERROR_WRONG_THREAD


class InvalidStateError(NativeUIError, RuntimeError):
    """Pas maintenant : application absente, page déjà placée…"""

    code = _abi.ERROR_INVALID_STATE


class UnsupportedError(NativeUIError):
    """Ce système ne sait pas le faire ; `Application.support` le dit d'avance."""

    code = _abi.ERROR_UNSUPPORTED


class PlatformError(NativeUIError):
    """Le système a refusé."""

    code = _abi.ERROR_PLATFORM


_ERRORS = {
    _abi.ERROR_NULL_ARGUMENT: InvalidArgumentError,
    _abi.ERROR_INVALID_ARGUMENT: InvalidArgumentError,
    _abi.ERROR_INVALID_UTF8: InvalidArgumentError,
    _abi.ERROR_WRONG_TYPE: InvalidArgumentError,
    _abi.ERROR_INVALID_HANDLE: DestroyedError,
    _abi.ERROR_WRONG_THREAD: WrongThreadError,
    _abi.ERROR_NOT_INITIALIZED: InvalidStateError,
    _abi.ERROR_ALREADY_INITIALIZED: InvalidStateError,
    _abi.ERROR_INVALID_STATE: InvalidStateError,
    _abi.ERROR_UNSUPPORTED: UnsupportedError,
    _abi.ERROR_PLATFORM: PlatformError,
}


def _load() -> ctypes.CDLL:
    names = {"win32": ["nativeui_c.dll"], "darwin": [f"libnativeui_c.{_abi.ABI_VERSION_MAJOR}.dylib"]}.get(
        sys.platform, [f"libnativeui_c.so.{_abi.ABI_VERSION_MAJOR}"]
    )
    chosen = os.environ.get("NATIVEUI_LIBRARY")
    beside = Path(__file__).parent / names[0]
    # Le nom seul : la bibliothèque installée dans le système.
    path = chosen or (str(beside) if beside.exists() else names[0])
    try:
        library = ctypes.CDLL(path)
    except OSError as e:
        help = "NATIVEUI_LIBRARY indique où trouver la bibliothèque."
        if sys.platform.startswith("linux") and beside.exists():
            help = "Il faut GTK 4.14 et libadwaita 1.5 (Ubuntu 24.04 : apt install libgtk-4-1 libadwaita-1-0)."
        raise ImportError(f"bibliothèque native de NativeUI introuvable ou incomplète : {e}. {help}") from e
    library.nui_abi_version.restype = ctypes.c_uint32
    abi = library.nui_abi_version()
    major, minor = abi >> 16, abi & 0xFFFF
    wanted = (_abi.ABI_VERSION_MAJOR, _abi.ABI_VERSION_MINOR)
    # Une version 0.x peut tout changer d'une mineure à l'autre.
    if major != wanted[0] or (minor != wanted[1] if major == 0 else minor < wanted[1]):
        raise ImportError(f"ABI de NativeUI {major}.{minor} dans {path}, attendue : {wanted[0]}.{wanted[1]}")
    return library


def _raise() -> None:
    code = lib.nui_last_error()
    message = lib.nui_last_error_message().decode("utf-8", "replace")
    raise _ERRORS.get(code, NativeUIError)(message, code)


def _status(result: int, *_: Any) -> None:
    if result:
        _raise()


def _handle(result: Optional[int], *_: Any) -> int:
    if not result:
        _raise()
    assert result
    return result


def _string(result: Optional[int], *_: Any) -> str:
    owned = _handle(result)
    try:
        return ctypes.string_at(owned).decode("utf-8")
    finally:
        lib.nui_string_free(owned)


lib: Any = _load()
for _name, (_result, _arguments, _kind) in _abi.FUNCTIONS.items():
    _function = getattr(lib, _name)
    _function.restype = _result
    _function.argtypes = _arguments
    if _kind:
        _function.errcheck = {"status": _status, "handle": _handle, "string": _string}[_kind]


# ── Conversions ─────────────────────────────────────────────────────────


def text(value: str) -> bytes:
    """UTF-8. Une chaîne C s'arrêterait au premier octet nul : le refuser."""
    if not isinstance(value, str):
        raise TypeError(f"une chaîne est attendue, pas {type(value).__name__}")
    data = value.encode("utf-8")
    if b"\0" in data:
        raise InvalidArgumentError("le texte contient un caractère nul")
    return data


def optional(value: Optional[str]) -> Optional[bytes]:
    return text(value) if value else None


def path(value: "os.PathLike[str] | str") -> bytes:
    data = os.fsencode(value)
    if b"\0" in data:
        raise InvalidArgumentError("le chemin contient un caractère nul")
    return data


def texts(values: Any) -> Tuple[Any, int]:
    data = [text(v) for v in values]
    return (ctypes.c_char_p * len(data))(*data), len(data)


def index(value: Optional[int]) -> int:
    if value is None:
        return _abi.NO_INDEX
    if value < 0:
        raise InvalidArgumentError(f"position négative : {value}")
    return value


# ── Rappels ─────────────────────────────────────────────────────────────

# Fonctions confiées à NativeUI, tenues en vie jusqu'à ce qu'elle les rende.
slots: Dict[int, Tuple[Callable[..., Any], Callable[[Any], Tuple[Any, ...]]]] = {}
_next = itertools.count(1)
_failure: Optional[BaseException] = None
# L'application en cours, pour l'arrêter.
running: Optional[int] = None
# Donnée par le programme : reçoit les exceptions des rappels.
on_error: Optional[Callable[[BaseException], Any]] = None
# Donné par nativeui.aio : lance une coroutine rendue par un rappel.
start_coroutine: Optional[Callable[[Any], Any]] = None


def fail(error: BaseException) -> None:
    """Une exception ne traverse pas le C : `Application.run` la relèvera, si le
    programme ne la traite pas avant."""
    global _failure
    if on_error is not None and isinstance(error, Exception):
        try:
            on_error(error)
            return
        except BaseException as e:
            error = e
    if _failure is None:
        _failure = error
    if running:
        try:
            lib.nui_application_quit(running)
        except NativeUIError:
            pass


def rethrow() -> None:
    global _failure
    error, _failure = _failure, None
    if error is not None:
        raise error


@NuiCallback
def _run(event: Any, data: int) -> None:
    try:
        slot = slots.get(data)
        if slot is None:
            return
        function, decode = slot
        result = function(*decode(event.contents))
        if inspect.iscoroutine(result):
            if start_coroutine is None:
                result.close()
                raise RuntimeError("un rappel `async` demande nativeui.aio.run")
            start_coroutine(result)
    except BaseException as e:
        fail(e)


@NuiDestroy
def _drop(data: int) -> None:
    slots.pop(data, None)


def give(function: Callable[..., Any], decode: Callable[[Any], Tuple[Any, ...]]) -> Tuple[Any, int, Any]:
    """Rappel, données et destructeur, à donner tels quels à une fonction C : elle
    rend la fonction dans tous les cas, même si elle échoue."""
    if not callable(function):
        raise TypeError(f"une fonction est attendue, pas {type(function).__name__}")
    key = next(_next)
    slots[key] = (function, decode)
    return _run, key, _drop

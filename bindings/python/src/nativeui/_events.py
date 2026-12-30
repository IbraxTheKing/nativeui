"""Ce que chaque sorte d'événement donne à sa fonction."""

import datetime
import os
from pathlib import Path
from typing import Any, List, Optional, Tuple

from . import _abi
from ._enums import PointerButton


def nothing(_: Any) -> Tuple[()]:
    return ()


def _text(e: Any) -> str:
    return (e.text or b"").decode("utf-8")


def text(e: Any) -> Tuple[str]:
    return (_text(e),)


def checked(e: Any) -> Tuple[bool]:
    return (bool(e.checked),)


def value(e: Any) -> Tuple[float]:
    return (e.value,)


def number(e: Any) -> Tuple[int]:
    return (e.index,)


def index(e: Any) -> Tuple[Optional[int]]:
    return (None if e.index == _abi.NO_INDEX else e.index,)


def size(e: Any) -> Tuple[int, int]:
    return e.width, e.height


def pointer(e: Any) -> Tuple[Any]:
    from ._objects import PointerEvent

    return (PointerEvent(e.x, e.y, PointerButton(e.button), e.clicks),)


def scroll(e: Any) -> Tuple[float, float]:
    return e.x, e.y


def date(e: Any) -> Tuple[Optional[datetime.date]]:
    return (datetime.date(e.year, e.month, e.day) if e.year else None,)


def paths(e: Any) -> Tuple[List[Path]]:
    return ([Path(os.fsdecode(e.paths[i])) for i in range(e.path_count)],)


def answer(e: Any) -> Tuple[Optional[str]]:
    return (_text(e) if e.index == 0 else None,)


def optional_text(e: Any) -> Tuple[Optional[str]]:
    return (None if e.text is None else _text(e),)

"""asyncio dans le thread de l'interface.

    async def load():
        button.enabled = False
        label.text = await fetch()      # l'interface reste vive
        button.enabled = True

    button.on_clicked(load)
    aio.run(app)

`run` remplace `Application.run`. La boucle d'événements reste celle de NativeUI :
un thread attend les sockets et les échéances d'asyncio, puis lui demande un tour.
Les coroutines s'exécutent donc dans le thread de l'interface et touchent aux
widgets directement. Sous Windows, asyncio n'y lance pas de sous-processus.
"""

import asyncio
import queue
import selectors
import threading
from pathlib import Path
from typing import Any, Callable, Coroutine, List, Optional, Sequence, Set, TypeVar

from . import _native
from ._application import Application, post, show_file_dialog as _file, show_message as _message, show_text_prompt as _prompt

__all__ = ["clipboard_text", "run", "show_file_dialog", "show_message", "show_text_prompt"]

T = TypeVar("T")


class _Loop(asyncio.SelectorEventLoop):
    """Boucle asyncio qui avance d'un tour à la fois, à la demande."""

    def __init__(self) -> None:
        self._nui_selector = selectors.DefaultSelector()
        self._nui_turning = False
        self._nui_more = False
        self._nui_dates: List[float] = []
        super().__init__(self._nui_selector)

    def call_soon(self, callback: Any, *args: Any, context: Any = None) -> Any:  # type: ignore[override]
        handle = super().call_soon(callback, *args, context=context)
        self._nui_more = True
        if not self._nui_turning:
            # Demandé par un rappel de l'interface : interrompre l'attente.
            self._nui_turning = True
            self.call_soon_threadsafe(lambda: None)
            self._nui_turning = False
        return handle

    def call_at(self, when: float, callback: Any, *args: Any, context: Any = None) -> Any:  # type: ignore[override]
        self._nui_dates.append(when)
        if not self._nui_turning:
            self.call_soon(lambda: None)
        return super().call_at(when, callback, *args, context=context)

    def nui_turn(self) -> Optional[float]:
        """Un tour ; rend combien attendre avant le suivant (None : un événement)."""
        self._nui_turning = True
        try:
            self.call_soon(self.stop)
            self._nui_more = False
            self.run_forever()
        finally:
            self._nui_turning = False
        if self._nui_more:
            # Demandé pendant ce tour : à faire au suivant, sans attendre.
            return 0.0
        now = self.time()
        self._nui_dates = [d for d in self._nui_dates if d > now - 0.001]
        return max(0.0, min(self._nui_dates) - now) if self._nui_dates else None

    def nui_wait(self, timeout: Optional[float]) -> None:
        """Dans le thread qui attend."""
        self._nui_selector.select(timeout)


def run(app: Application, main: Optional[Coroutine[Any, Any, T]] = None) -> Optional[T]:
    """Fait tourner l'interface et asyncio ensemble. Avec `main`, s'arrête aussi à la
    fin de cette coroutine et rend son résultat. À la fin, ce qui reste est annulé.

    Une exception sortie d'une coroutine lancée par un rappel ressort d'ici.
    """
    if _native.start_coroutine is not None:
        raise RuntimeError("nativeui.aio.run tourne déjà")
    loop = _Loop()
    waits: "queue.SimpleQueue[Any]" = queue.SimpleQueue()
    tasks: Set["asyncio.Task[Any]"] = set()
    running = True

    def finished(task: "asyncio.Task[Any]") -> None:
        tasks.discard(task)
        if not task.cancelled() and task.exception() is not None:
            _native.fail(task.exception())  # type: ignore[arg-type]

    def start(coroutine: Coroutine[Any, Any, Any]) -> "asyncio.Task[Any]":
        task = loop.create_task(coroutine)
        # asyncio ne tient une tâche que par une référence faible.
        tasks.add(task)
        task.add_done_callback(finished)
        return task

    def turn() -> None:
        if running:
            waits.put((loop.nui_turn(),))

    def wait() -> None:
        while True:
            asked = waits.get()
            if asked is None:
                return
            loop.nui_wait(asked[0])
            post(turn)

    waiter = threading.Thread(target=wait, name="nativeui-asyncio", daemon=True)
    first = None
    _native.start_coroutine = start
    waiter.start()
    try:
        if main is not None:
            first = start(main)
            first.add_done_callback(lambda _: app.quit())
        post(turn)
        app.run()
    finally:
        running = False
        _native.start_coroutine = None
        waits.put(None)
        loop.call_soon_threadsafe(lambda: None)
        waiter.join()
        loop._nui_turning = True
        for task in list(tasks):
            task.remove_done_callback(finished)
            task.cancel()
        if tasks:
            loop.run_until_complete(asyncio.gather(*tasks, return_exceptions=True))
        loop.run_until_complete(loop.shutdown_asyncgens())
        loop.run_until_complete(loop.shutdown_default_executor())
        loop.close()
    return first.result() if first is not None and first.done() and not first.cancelled() else None


def _future(ask: Callable[[Callable[[Any], None]], None]) -> "asyncio.Future[Any]":
    future = asyncio.get_running_loop().create_future()
    ask(lambda answer: None if future.done() else future.set_result(answer))
    return future


async def show_message(title: str, message: str = "", buttons: Sequence[Any] = ("OK",), **options: Any) -> Optional[int]:
    """`nativeui.show_message`, dont on attend la réponse."""
    return await _future(lambda done: _message(title, message, buttons, done, **options))


async def show_text_prompt(title: str, *arguments: Any, **options: Any) -> Optional[str]:
    """`nativeui.show_text_prompt`, dont on attend la réponse."""
    return await _future(lambda done: _prompt(title, done, *arguments, **options))


async def show_file_dialog(mode: Any, *arguments: Any, **options: Any) -> List[Path]:
    """`nativeui.show_file_dialog`, dont on attend la réponse."""
    return await _future(lambda done: _file(mode, done, *arguments, **options))


async def clipboard_text(app: Application) -> Optional[str]:
    """Le texte du presse-papiers, ou None."""
    return await _future(app.request_clipboard_text)

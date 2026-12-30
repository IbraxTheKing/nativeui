"""Un widget écrit en Python : une jauge en arc, réglée à la souris ou au clavier."""

import math
from typing import Any, Callable, Optional, Tuple

import nativeui as nui

START, SWEEP = 0.75 * math.pi, 1.5 * math.pi


class Gauge(nui.Canvas):
    def __init__(self, name: str, value: int, changed: Optional[Callable[[int], Any]] = None) -> None:
        super().__init__()
        self._name, self._value, self._changed = name, value, changed
        self._dark = app.is_dark
        self.accessible_role = nui.AccessibleRole.IMAGE
        self.on_pointer_down(lambda e: self._point(e.x, e.y))
        self.on_pointer_moved(lambda e: self._point(e.x, e.y) if e.button == nui.PointerButton.PRIMARY else None)
        self.on_key_pressed(lambda key: self._choose(self._value + {"Left": -5, "Right": 5}.get(key, 0)))
        self.on_appearance_changed(self._appearance)
        self.value = value

    @property
    def value(self) -> int:
        return self._value

    @value.setter
    def value(self, value: int) -> None:
        self._value = max(0, min(100, value))
        self.accessible_name = f"{self._name}, {self._value} %"
        self.update()

    def _choose(self, value: int) -> None:
        """Seul l'utilisateur produit un événement, comme dans tout widget."""
        before, self.value = self._value, value
        if self._changed and self._value != before:
            self._changed(self._value)

    def _point(self, x: float, y: float) -> None:
        width, height = self.size
        angle = (math.atan2(y - height / 2, x - width / 2) - START) % math.tau
        # Dans l'ouverture du bas : le bout le plus proche.
        self._choose(round(angle / SWEEP * 100) if angle <= SWEEP else 100 if angle < (SWEEP + math.tau) / 2 else 0)

    def _appearance(self, dark: bool) -> None:
        self._dark = dark
        self.update()

    def measure(self, width: int) -> Tuple[int, int]:
        return 160, 160

    def paint(self, drawing: nui.Drawing, width: int, height: int) -> None:
        x, y, radius = width / 2, height / 2, min(width, height) / 2 - 12
        ink = (255, 255, 255) if self._dark else (30, 30, 30)
        drawing.arc(x, y, radius, START, SWEEP).paint(stroke=(*ink, 40), stroke_width=12)
        if self._value:
            drawing.arc(x, y, radius, START, SWEEP * self._value / 100).paint(stroke=(53, 132, 228), stroke_width=12)
        drawing.text(x, y, f"{self._value} %", 28, ink, bold=True, horizontal=nui.Align.CENTER)
        drawing.text(x, height - 14, self._name, 13, ink, horizontal=nui.Align.CENTER)


app = nui.Application("org.exemple.jauge")
label = nui.Label("Cliquer dans une jauge, ou utiliser les flèches.")
gauges = nui.Row(
    Gauge("Volume", 65, lambda v: setattr(label, "text", f"Volume : {v} %")),
    Gauge("Lumière", 30, lambda v: setattr(label, "text", f"Lumière : {v} %")),
    spacing=24,
)
nui.Window("Jauges", nui.Column(gauges, label, spacing=16, margins=24), size=(420, 280)).show()
app.run()

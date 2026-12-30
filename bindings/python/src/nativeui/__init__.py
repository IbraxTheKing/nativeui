"""NativeUI : des interfaces natives sous Windows, Linux et macOS.

    from nativeui import Application, Button, Window

    app = Application("org.exemple.bonjour")
    button = Button("Appuyer")
    button.on_clicked(lambda: print("Merci !"))
    Window("Bonjour", button).show()
    app.run()

Tout s'appelle depuis le thread qui a créé l'application, sauf `post`.
"""

from . import _enums
from ._application import Application, is_ui_thread, post, show_file_dialog, show_message, show_text_prompt, version
from ._enums import *  # noqa: F403
from ._native import (
    DestroyedError, InvalidArgumentError, InvalidStateError, NativeUIError, PlatformError, UnsupportedError, WrongThreadError,
)
from ._objects import (
    Badge, Button, Canvas, Card, CheckBox, Choice, Color, Column, Connection, DatePicker, Dialog, Drawing, Expander, Flow, Grid, Icon, Image, InfoBar, Label, Layout,
    LineEdit, List, ListItem, Menu, NumberField, Object, Overlay, PointerEvent, Popover, ProgressBar, Rect, Row, ScrollArea, Separator, Slider, Spinner, Splitter,
    Stack, Switch, Tabs, TextEdit, Timer, Widget, Window,
)

__all__ = [
    "Application", "is_ui_thread", "post", "show_file_dialog", "show_message", "show_text_prompt", "version",
    "DestroyedError", "InvalidArgumentError", "InvalidStateError", "NativeUIError", "PlatformError", "UnsupportedError", "WrongThreadError",
    "Badge", "Button", "Canvas", "Card", "CheckBox", "Choice", "Color", "Column", "Connection", "DatePicker", "Dialog", "Drawing", "Expander", "Flow",
    "Grid", "Icon", "PointerEvent",
    "Image", "InfoBar", "Label", "Layout", "LineEdit", "List", "ListItem", "Menu", "NumberField", "Object", "Overlay", "Popover", "ProgressBar",
    "Rect", "Row", "ScrollArea", "Separator", "Slider", "Spinner", "Splitter", "Stack", "Switch", "Tabs", "TextEdit", "Timer", "Widget", "Window",
]
__all__ += _enums.__all__

"""Objets : fenêtres, widgets, menus, minuteurs."""

import ctypes
import datetime
from pathlib import Path
from typing import Any, Callable, Generic, Iterable, List as ListOf, NamedTuple, Optional, Sequence, Tuple, TypeVar, Union, overload

from . import _abi, _events
from ._enums import (
    AccessibleRole, Align, ButtonRole, ButtonStyle, ChoiceKind, LineEditKind, Material, Orientation, PointerButton, TextStyle, Tone,
)
from ._native import DestroyedError, give, index, lib, optional, path, text, texts
from ._structs import NuiColor, NuiRect

T = TypeVar("T")
S = TypeVar("S")
PathLike = Union[str, "Path"]


class Color(NamedTuple):
    """Couleur, chaque valeur de 0 à 255."""

    red: int
    green: int
    blue: int
    alpha: int = 255


class Rect(NamedTuple):
    """Place d'un widget dans sa fenêtre, en pixels logiques."""

    x: float
    y: float
    width: float
    height: float


class PointerEvent(NamedTuple):
    """Souris, doigt ou stylet dans une `Canvas`, en pixels logiques."""

    x: float
    y: float
    button: PointerButton
    clicks: int


class ListItem(NamedTuple):
    """Ligne de liste. `icon` : nom commun, comme « folder »."""

    title: str
    subtitle: Optional[str] = None
    icon: Optional[str] = None


# ── Propriétés ──────────────────────────────────────────────────────────


class _Property(Generic[T]):
    """Valeur réglée par une fonction C. `get` la relit ; sinon, c'est la dernière
    que le programme a donnée."""

    def __init__(self, function: str, convert: Callable[[Any], Tuple[Any, ...]], doc: str = "", get: Optional[Callable[[Any], Any]] = None) -> None:
        self._set = getattr(lib, function)
        self._convert = convert
        self._get = get
        self.__doc__ = doc

    def __set_name__(self, owner: type, name: str) -> None:
        self._name = "_" + name

    @overload
    def __get__(self, instance: None, owner: type) -> "_Property[T]": ...
    @overload
    def __get__(self, instance: object, owner: type) -> T: ...
    def __get__(self, instance: Any, owner: type) -> Any:
        if instance is None:
            return self
        return self._get(instance._h) if self._get else instance.__dict__.get(self._name)

    def __set__(self, instance: Any, value: T) -> None:
        self._set(instance._h, *self._convert(value))
        if not self._get:
            instance.__dict__[self._name] = value


def _one(convert: Callable[[Any], Any]) -> Callable[[Any], Tuple[Any, ...]]:
    return lambda v: (convert(v),)


def _read(function: str, kind: Any, convert: Callable[[Any], Any] = lambda v: v) -> Callable[[int], Any]:
    f = getattr(lib, function)

    def get(handle: int) -> Any:
        result = kind()
        f(handle, ctypes.byref(result))
        return convert(result.value)

    return get


def _position(value: int) -> Optional[int]:
    return None if value == _abi.NO_INDEX else value


def _color(value: Optional[Tuple[int, ...]]) -> Any:
    if value is None:
        return None
    if not all(0 <= v <= 255 for v in value):
        raise ValueError(f"couleur hors de 0 à 255 : {value}")
    return ctypes.byref(NuiColor(*Color(*value)))


def _sides(value: Union[int, Tuple[int, int, int, int]]) -> Tuple[int, ...]:
    return (value,) * 4 if isinstance(value, int) else tuple(value)


_bool = _one(bool)
_int = _one(int)
_float = _one(float)
_text = _one(text)
_index = _one(index)


# ── Objets ──────────────────────────────────────────────────────────────


class Connection:
    """Abonnement à un événement. Peut être ignoré : il dure autant que l'objet
    écouté. Sert aussi de gestionnaire de contexte."""

    def __init__(self, handle: int) -> None:
        self._h: Optional[int] = handle

    def disconnect(self) -> None:
        """Sans effet s'il est déjà terminé."""
        handle, self._h = self._h, None
        if handle:
            try:
                lib.nui_connection_disconnect(handle)
            except DestroyedError:
                pass

    def __enter__(self) -> "Connection":
        return self

    def __exit__(self, *_: object) -> None:
        self.disconnect()


def connect(handle: int, kind: int, function: Callable[..., Any], decode: Callable[[Any], Tuple[Any, ...]]) -> Connection:
    return Connection(lib.nui_object_connect(handle, kind, *give(function, decode)))


class Object:
    """Tout objet de NativeUI, sauf l'application.

    Quand Python n'en a plus besoin, l'objet vit tant qu'un parent ou l'écran le
    tient : un widget placé n'a pas à être gardé.
    """

    _h: int

    def __init__(self, handle: int) -> None:
        self._h = handle

    # `_release` : le module peut déjà être démonté.
    def __del__(self, _release: Callable[[int], None] = lib.nui_object_release) -> None:
        handle = self.__dict__.get("_h")
        if handle:
            _release(handle)

    @property
    def is_alive(self) -> bool:
        """Vrai tant que l'objet existe."""
        return bool(lib.nui_object_is_alive(self._h))

    def destroy(self) -> None:
        """Détruit l'objet et son contenu maintenant. D'ordinaire, inutile."""
        lib.nui_object_destroy(self._h)

    @property
    def handle(self) -> int:
        """Handle C, pour ce que cette interface ne couvre pas."""
        return self._h

    def on_destroyed(self, function: Callable[[], Any]) -> Connection:
        """L'objet n'existe plus."""
        return connect(self._h, _abi.EVENT_DESTROYED, function, _events.nothing)

    def __repr__(self) -> str:
        return f"<nativeui.{type(self).__name__} {self._h}{'' if self.is_alive else ' détruit'}>"


class Menu(Object):
    """Menu, à donner à une fenêtre, à un bouton ou à un widget, qui en prennent une
    copie. Le choix d'une commande arrive à leur `on_action`."""

    def __init__(self, title: str = "") -> None:
        super().__init__(lib.nui_menu_create(text(title)))

    def add_item(self, id: str, title: str, icon: Optional[str] = None, shortcut: Optional[str] = None) -> "Menu":
        """`shortcut` : « Primary+S »."""
        lib.nui_menu_add_item(self._h, text(id), text(title), optional(icon), optional(shortcut))
        return self

    def add_separator(self) -> "Menu":
        lib.nui_menu_add_separator(self._h)
        return self

    def add_submenu(self, submenu: "Menu") -> "Menu":
        lib.nui_menu_add_submenu(self._h, submenu._h)
        return self

    def set_enabled(self, id: str, enabled: bool) -> None:
        lib.nui_menu_set_enabled(self._h, text(id), enabled)

    def set_checked(self, id: str, checked: bool) -> None:
        lib.nui_menu_set_checked(self._h, text(id), checked)

    def set_destructive(self, id: str, destructive: bool) -> None:
        lib.nui_menu_set_destructive(self._h, text(id), destructive)


class Timer(Object):
    """Minuteur. En marche, il bat jusqu'à `stop`, même si Python l'oublie."""

    def __init__(self, interval_ms: int, function: Optional[Callable[[], Any]] = None) -> None:
        super().__init__(lib.nui_timer_create(interval_ms))
        self.__dict__["_interval_ms"] = interval_ms
        if function is not None:
            self.on_timeout(function)

    interval_ms: _Property[int] = _Property("nui_timer_set_interval", _int, "Délai entre deux battements.")

    def start(self) -> None:
        lib.nui_timer_start(self._h)

    def stop(self) -> None:
        lib.nui_timer_stop(self._h)

    def on_timeout(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_TIMEOUT, function, _events.nothing)


# ── Widgets ─────────────────────────────────────────────────────────────


class Widget(Object):
    """Ce que tous les widgets savent faire. Chaque propriété se donne aussi à la
    création : `Label("Bonjour", margins=12, tooltip="…")`."""

    def __init__(self, handle: int, properties: Any = None) -> None:
        super().__init__(handle)
        for name, value in (properties or {}).items():
            if not isinstance(getattr(type(self), name, None), _Property):
                raise TypeError(f"{type(self).__name__} n'a pas de propriété « {name} »")
            setattr(self, name, value)

    visible: _Property[bool] = _Property("nui_widget_set_visible", _bool, "Affiché.")
    enabled: _Property[bool] = _Property("nui_widget_set_enabled", _bool, "Utilisable.")
    tooltip: _Property[str] = _Property("nui_widget_set_tooltip", _text, "Bulle d'aide.")
    margins: _Property[Union[int, Tuple[int, int, int, int]]] = _Property(
        "nui_widget_set_margins", _sides, "Marges : une valeur, ou (haut, droite, bas, gauche)."
    )
    expand: _Property[Tuple[bool, bool]] = _Property("nui_widget_set_expand", tuple, "Prend la place disponible : (en largeur, en hauteur).")
    align: _Property[Tuple[Align, Align]] = _Property("nui_widget_set_align", tuple, "Placement : (en largeur, en hauteur).")
    minimum_size: _Property[Tuple[int, int]] = _Property("nui_widget_set_minimum_size", tuple, "(largeur, hauteur).")
    maximum_width: _Property[int] = _Property("nui_widget_set_maximum_width", _int)
    opacity: _Property[float] = _Property("nui_widget_set_opacity", _float, "De 0 à 1.")
    foreground: _Property[Optional[Tuple[int, ...]]] = _Property("nui_widget_set_foreground", _one(_color), "Couleur du texte ; None : celle du système.")
    background: _Property[Optional[Tuple[int, ...]]] = _Property("nui_widget_set_background", _one(_color), "Couleur du fond ; None : celle du système.")
    corner_radius: _Property[int] = _Property("nui_widget_set_corner_radius", _int)
    material: _Property[Material] = _Property("nui_widget_set_material", _int, "Matériau voulu.")
    name: _Property[str] = _Property("nui_widget_set_name", _text, "Nom pour les feuilles de style (`#nom`).")
    style: _Property[str] = _Property("nui_widget_set_style", _text, "Style propre à ce widget : « margin: 4; tone: dim ».")
    accessible_name: _Property[str] = _Property("nui_widget_set_accessible_name", _text, "Nom lu par les lecteurs d'écran.")
    accessible_description: _Property[str] = _Property("nui_widget_set_accessible_description", _text, "Description lue après le nom.")
    accessible_role: _Property[AccessibleRole] = _Property("nui_widget_set_accessible_role", _int)
    accessible_label: _Property["Widget"] = _Property("nui_widget_set_accessible_label", lambda w: (w._h,), "Widget qui nomme celui-ci.")
    context_menu: _Property[Optional[Menu]] = _Property("nui_widget_set_context_menu", lambda m: (m and m._h,), "Menu du clic droit ; None l'enlève.")

    def set_class(self, name: str, on: bool = True) -> None:
        """Ajoute ou retire une classe de style (`.classe`)."""
        lib.nui_widget_set_class(self._h, text(name), on)

    def remove_from_parent(self) -> None:
        lib.nui_widget_remove_from_parent(self._h)

    def focus(self) -> None:
        lib.nui_widget_focus(self._h)

    @property
    def has_focus(self) -> bool:
        return _has_focus(self._h)

    @property
    def bounds(self) -> Rect:
        """Place dans la fenêtre ; une erreur si le widget n'est pas affiché."""
        r = NuiRect()
        lib.nui_widget_bounds(self._h, ctypes.byref(r))
        return Rect(r.x, r.y, r.width, r.height)

    def on_focus_changed(self, function: Callable[[bool], Any]) -> Connection:
        """Le focus clavier entre dans le widget (True) ou en sort."""
        return connect(self._h, _abi.EVENT_FOCUS_CHANGED, function, _events.checked)

    def on_action(self, function: Callable[[str], Any]) -> Connection:
        """Commande choisie dans son menu : `function(id)`."""
        return connect(self._h, _abi.EVENT_ACTION, function, _events.text)


_has_focus = _read("nui_widget_has_focus", ctypes.c_int32, bool)


class _Clickable(Widget):
    def on_clicked(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_CLICKED, function, _events.nothing)


class Label(_Clickable):
    """Texte."""

    def __init__(self, text_: str = "", **properties: Any) -> None:
        super().__init__(lib.nui_label_create(text(text_)), properties)

    text: _Property[str] = _Property("nui_label_set_text", _text, "Le texte.", lib.nui_label_text)
    text_style: _Property[TextStyle] = _Property("nui_label_set_style", _int, "Rôle typographique.")
    tone: _Property[Tone] = _Property("nui_label_set_tone", _int)
    wrap: _Property[bool] = _Property("nui_label_set_wrap", _bool, "Passe à la ligne.")
    elided: _Property[bool] = _Property("nui_label_set_elided", _bool, "Coupe un texte trop long par des points de suspension.")


class Button(_Clickable):
    """Bouton. Sans texte, l'icône seule ; donner alors `accessible_name`."""

    def __init__(self, text_: str = "", **properties: Any) -> None:
        super().__init__(lib.nui_button_create(text(text_)), properties)
        self.__dict__["_text"] = text_

    text: _Property[str] = _Property("nui_button_set_text", _text)
    icon: _Property[str] = _Property("nui_button_set_icon", _text, "Nom commun : « save », « folder-open »…")
    button_style: _Property[ButtonStyle] = _Property("nui_button_set_style", _int)
    checked: _Property[bool] = _Property("nui_button_set_checked", _bool, "Enfoncé.")
    menu: _Property[Optional[Menu]] = _Property("nui_button_set_menu", lambda m: (m and m._h,), "Menu ouvert par le bouton ; None l'enlève.")


class LineEdit(Widget):
    """Champ de saisie d'une ligne."""

    def __init__(self, text_: str = "", kind: LineEditKind = LineEditKind.TEXT, **properties: Any) -> None:
        super().__init__(lib.nui_line_edit_create(kind), properties)
        if text_:
            self.text = text_

    text: _Property[str] = _Property("nui_line_edit_set_text", _text, "Le texte saisi.", lib.nui_line_edit_text)
    placeholder: _Property[str] = _Property("nui_line_edit_set_placeholder", _text)

    def on_text_changed(self, function: Callable[[str], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_TEXT_CHANGED, function, _events.text)

    def on_activated(self, function: Callable[[], Any]) -> Connection:
        """Touche Entrée."""
        return connect(self._h, _abi.EVENT_ACTIVATED, function, _events.nothing)


class TextEdit(Widget):
    """Zone de texte ; `code` : police à chasse fixe."""

    def __init__(self, text_: str = "", code: bool = False, **properties: Any) -> None:
        super().__init__(lib.nui_text_edit_create(code), properties)
        if text_:
            self.text = text_

    text: _Property[str] = _Property("nui_text_edit_set_text", _text, "Le texte saisi.", lib.nui_text_edit_text)
    wrap: _Property[bool] = _Property("nui_text_edit_set_wrap", _bool)

    def on_text_changed(self, function: Callable[[str], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_TEXT_CHANGED, function, _events.text)


class CheckBox(Widget):
    """Case à cocher."""

    def __init__(self, text_: str = "", checked: bool = False, **properties: Any) -> None:
        super().__init__(lib.nui_check_box_create(text(text_), checked), properties)
        self.__dict__["_text"] = text_

    text: _Property[str] = _Property("nui_check_box_set_text", _text)
    checked: _Property[bool] = _Property("nui_check_box_set_checked", _bool, "Cochée.", _read("nui_check_box_is_checked", ctypes.c_int32, bool))

    def on_toggled(self, function: Callable[[bool], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_TOGGLED, function, _events.checked)


class Switch(Widget):
    """Interrupteur."""

    def __init__(self, checked: bool = False, **properties: Any) -> None:
        super().__init__(lib.nui_switch_create(checked), properties)

    checked: _Property[bool] = _Property("nui_switch_set_checked", _bool, "Allumé.", _read("nui_switch_is_checked", ctypes.c_int32, bool))

    def on_toggled(self, function: Callable[[bool], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_TOGGLED, function, _events.checked)


class Slider(Widget):
    """Curseur."""

    def __init__(self, minimum: float = 0, maximum: float = 1, step: float = 0.01, **properties: Any) -> None:
        super().__init__(lib.nui_slider_create(minimum, maximum, step), properties)

    range: _Property[Tuple[float, float, float]] = _Property("nui_slider_set_range", tuple, "(minimum, maximum, pas).")
    value: _Property[float] = _Property("nui_slider_set_value", _float, "La valeur.", _read("nui_slider_value", ctypes.c_double))

    def on_value_changed(self, function: Callable[[float], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_VALUE_CHANGED, function, _events.value)


class NumberField(Widget):
    """Champ numérique."""

    def __init__(self, minimum: float = 0, maximum: float = 100, step: float = 1, **properties: Any) -> None:
        super().__init__(lib.nui_number_field_create(minimum, maximum, step), properties)

    range: _Property[Tuple[float, float, float]] = _Property("nui_number_field_set_range", tuple, "(minimum, maximum, pas).")
    value: _Property[float] = _Property("nui_number_field_set_value", _float, "La valeur.", _read("nui_number_field_value", ctypes.c_double))
    digits: _Property[int] = _Property("nui_number_field_set_digits", _int, "Chiffres après la virgule.")

    def on_value_changed(self, function: Callable[[float], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_VALUE_CHANGED, function, _events.value)


class Choice(Widget):
    """Liste déroulante, ou segments."""

    def __init__(self, items: Sequence[str] = (), kind: ChoiceKind = ChoiceKind.COMBO, **properties: Any) -> None:
        super().__init__(lib.nui_choice_create(kind, *texts(items)), properties)
        self.__dict__["_items"] = items

    items: _Property[Sequence[str]] = _Property("nui_choice_set_items", texts, "Les textes. Les changer annule le choix.")
    current: _Property[Optional[int]] = _Property(
        "nui_choice_set_current", _index, "Position choisie, ou None.", _read("nui_choice_current", ctypes.c_int64, _position)
    )

    def on_selection_changed(self, function: Callable[[Optional[int]], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_SELECTION_CHANGED, function, _events.index)


def _item(value: Union[str, ListItem, Tuple[str, ...]]) -> Tuple[Any, ...]:
    item = ListItem(value) if isinstance(value, str) else ListItem(*value)
    return text(item.title), optional(item.subtitle), optional(item.icon)


class List(Widget):
    """Liste de lignes : des titres, ou des `ListItem`."""

    def __init__(self, items: Iterable[Union[str, ListItem]] = (), **properties: Any) -> None:
        super().__init__(lib.nui_list_create(), properties)
        for item in items:
            self.append(item)

    def __len__(self) -> int:
        return _list_count(self._h)

    # Une liste vide reste un widget : `if liste:` ne doit pas surprendre.
    def __bool__(self) -> bool:
        return True

    def append(self, item: Union[str, ListItem]) -> None:
        """Ajoute une ligne à la fin."""
        self.insert(len(self), item)

    def insert(self, position: int, item: Union[str, ListItem]) -> None:
        lib.nui_list_insert(self._h, index(position), *_item(item))

    def set(self, position: int, item: Union[str, ListItem]) -> None:
        """Remplace une ligne."""
        lib.nui_list_set(self._h, index(position), *_item(item))

    def set_titles(self, titles: Sequence[str]) -> None:
        """Remplace toutes les lignes ; celles qui ne changent pas gardent leur affichage."""
        lib.nui_list_set_titles(self._h, *texts(titles))

    def remove(self, position: int, count: int = 1) -> None:
        lib.nui_list_remove(self._h, index(position), index(count))

    def clear(self) -> None:
        """Retire toutes les lignes."""
        self.set_titles([])

    current: _Property[Optional[int]] = _Property(
        "nui_list_set_current", _index, "Ligne choisie, ou None.", _read("nui_list_current", ctypes.c_int64, _position)
    )

    def on_selection_changed(self, function: Callable[[Optional[int]], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_SELECTION_CHANGED, function, _events.index)


_list_count = _read("nui_list_count", ctypes.c_size_t)


def _date(value: Optional[datetime.date]) -> Tuple[int, int, int]:
    return (value.year, value.month, value.day) if value else (0, 0, 0)


def _read_date(handle: int) -> Optional[datetime.date]:
    y, m, d = ctypes.c_int32(), ctypes.c_int32(), ctypes.c_int32()
    lib.nui_date_picker_date(handle, ctypes.byref(y), ctypes.byref(m), ctypes.byref(d))
    return datetime.date(y.value, m.value, d.value) if y.value else None


class DatePicker(Widget):
    """Date."""

    def __init__(self, date: Optional[datetime.date] = None, **properties: Any) -> None:
        super().__init__(lib.nui_date_picker_create(), properties)
        if date:
            self.date = date

    date: _Property[Optional[datetime.date]] = _Property("nui_date_picker_set_date", _date, "La date, ou None.", _read_date)

    def on_date_changed(self, function: Callable[[Optional[datetime.date]], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_DATE_CHANGED, function, _events.date)


class ProgressBar(Widget):
    """Barre de progression, de 0 à 1."""

    def __init__(self, value: float = 0, **properties: Any) -> None:
        super().__init__(lib.nui_progress_bar_create(), properties)
        self.value = value

    value: _Property[float] = _Property("nui_progress_bar_set_value", _float, "De 0 à 1.")


class Spinner(Widget):
    """Indicateur d'activité."""

    def __init__(self, active: bool = True, **properties: Any) -> None:
        super().__init__(lib.nui_spinner_create(), properties)
        self.active = active

    active: _Property[bool] = _Property("nui_spinner_set_active", _bool)


class Icon(_Clickable):
    """Icône du système, par son nom commun."""

    def __init__(self, name: str, size: int = 16, **properties: Any) -> None:
        super().__init__(lib.nui_icon_create(text(name), size), properties)

    tone: _Property[Tone] = _Property("nui_icon_set_tone", _int)


class Badge(_Clickable):
    """Pastille."""

    def __init__(self, text_: str, tone: Tone = Tone.NEUTRAL, **properties: Any) -> None:
        super().__init__(lib.nui_badge_create(text(text_), tone), properties)

    def set(self, text_: str, tone: Tone = Tone.NEUTRAL) -> None:
        lib.nui_badge_set(self._h, text(text_), tone)


class Image(_Clickable):
    """Image."""

    def __init__(self, **properties: Any) -> None:
        super().__init__(lib.nui_image_create(), properties)

    def set_rgba(self, width: int, height: int, pixels: Union[bytes, bytearray, memoryview]) -> None:
        """Quatre octets par pixel, ligne par ligne, sans marge. Copiés."""
        data = bytes(pixels)
        lib.nui_image_set_rgba(self._h, width, height, data, len(data))


class InfoBar(Widget):
    """Bandeau d'information."""

    def __init__(self, title: str, message: str = "", tone: Tone = Tone.NEUTRAL, **properties: Any) -> None:
        super().__init__(lib.nui_info_bar_create(text(title), text(message), tone), properties)
        self.__dict__["_message"] = message

    message: _Property[str] = _Property("nui_info_bar_set_text", _text)
    closable: _Property[bool] = _Property("nui_info_bar_set_closable", _bool)

    def set_action(self, id: str, title: str) -> None:
        """Son bouton, qui arrive à `on_action`."""
        lib.nui_info_bar_set_action(self._h, text(id), text(title))

    def on_closed(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_CLOSED, function, _events.nothing)


class Separator(Widget):
    """Trait de séparation."""

    def __init__(self, **properties: Any) -> None:
        super().__init__(lib.nui_separator_create(), properties)


# ── Dispositions et conteneurs ──────────────────────────────────────────


class Layout(_Clickable):
    """Plusieurs widgets. Voir `Column`, `Row`, `Flow` et `Overlay`."""

    def __init__(self, orientation: Orientation, *children: Widget, **properties: Any) -> None:
        self._start(lib.nui_layout_create(orientation), children, properties)

    def _start(self, handle: int, children: Iterable[Widget], properties: Any) -> None:
        Widget.__init__(self, handle, properties)
        for child in children:
            self.add(child)

    spacing: _Property[int] = _Property("nui_layout_set_spacing", _int, "Espace entre les widgets.")
    homogeneous: _Property[bool] = _Property("nui_layout_set_homogeneous", _bool, "Même taille pour tous.")

    def add(self, child: Widget) -> None:
        """Un widget placé ailleurs est déplacé."""
        lib.nui_layout_add(self._h, child._h)

    def insert(self, position: int, child: Widget) -> None:
        lib.nui_layout_insert(self._h, index(position), child._h)

    def add_stretch(self) -> None:
        """Un espace qui prend toute la place libre."""
        lib.nui_layout_add_stretch(self._h)

    def add_spacing(self, pixels: int) -> None:
        lib.nui_layout_add_spacing(self._h, pixels)

    def clear(self) -> None:
        """Détruit tout son contenu, même ce que Python tient encore."""
        lib.nui_layout_clear(self._h)

    def __len__(self) -> int:
        return _layout_count(self._h)

    def __bool__(self) -> bool:
        return True


_layout_count = _read("nui_layout_count", ctypes.c_size_t)


class Column(Layout):
    """Les uns sous les autres : `Column(titre, champ, spacing=12)`."""

    def __init__(self, *children: Widget, **properties: Any) -> None:
        super().__init__(Orientation.VERTICAL, *children, **properties)


class Row(Layout):
    """Côte à côte."""

    def __init__(self, *children: Widget, **properties: Any) -> None:
        super().__init__(Orientation.HORIZONTAL, *children, **properties)


class Flow(Layout):
    """Passe à la ligne quand la largeur manque."""

    def __init__(self, item_width: int, *children: Widget, **properties: Any) -> None:
        self._start(lib.nui_layout_create_flow(item_width), children, properties)


class Overlay(Layout):
    """Les uns sur les autres."""

    def __init__(self, *children: Widget, **properties: Any) -> None:
        self._start(lib.nui_layout_create_overlay(), children, properties)


class Grid(_Clickable):
    """Grille."""

    def __init__(self, **properties: Any) -> None:
        super().__init__(lib.nui_grid_create(), properties)

    spacing: _Property[Tuple[int, int]] = _Property("nui_grid_set_spacing", tuple, "(entre les lignes, entre les colonnes).")

    def set(self, child: Widget, row: int, column: int, row_span: int = 1, column_span: int = 1) -> None:
        lib.nui_grid_set(self._h, child._h, row, column, row_span, column_span)

    def clear(self) -> None:
        """Détruit tout son contenu, même ce que Python tient encore."""
        lib.nui_grid_clear(self._h)


class Card(_Clickable):
    """Carte."""

    def __init__(self, child: Optional[Widget] = None, **properties: Any) -> None:
        super().__init__(lib.nui_card_create(), properties)
        if child is not None:
            self.set_child(child)

    padding: _Property[int] = _Property("nui_card_set_padding", _int)

    def set_child(self, child: Widget) -> None:
        lib.nui_card_set_child(self._h, child._h)


class ScrollArea(Widget):
    """Zone défilante."""

    def __init__(self, child: Optional[Widget] = None, **properties: Any) -> None:
        super().__init__(lib.nui_scroll_area_create(), properties)
        if child is not None:
            self.set_child(child)

    follow_end: _Property[bool] = _Property("nui_scroll_area_set_follow_end", _bool, "Reste en bas quand le contenu grandit.")

    def set_child(self, child: Widget) -> None:
        lib.nui_scroll_area_set_child(self._h, child._h)

    def scroll_to(self, offset: float) -> None:
        lib.nui_scroll_area_scroll_to(self._h, offset)


class Expander(Widget):
    """Section repliable."""

    def __init__(self, title: str, child: Optional[Widget] = None, **properties: Any) -> None:
        super().__init__(lib.nui_expander_create(text(title)), properties)
        if child is not None:
            self.set_child(child)

    expanded: _Property[bool] = _Property("nui_expander_set_expanded", _bool, "Dépliée.", _read("nui_expander_is_expanded", ctypes.c_int32, bool))

    def set_child(self, child: Widget) -> None:
        lib.nui_expander_set_child(self._h, child._h)

    def on_toggled(self, function: Callable[[bool], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_TOGGLED, function, _events.checked)


class Stack(Widget):
    """Des pages, une seule visible."""

    def __init__(self, *pages: Widget, **properties: Any) -> None:
        super().__init__(lib.nui_stack_create(), properties)
        for page in pages:
            self.add(page)

    current: _Property[Optional[int]] = _Property("nui_stack_set_current", _index, "Page visible.", _read("nui_stack_current", ctypes.c_int64, _position))

    def add(self, page: Widget) -> None:
        lib.nui_stack_add(self._h, page._h)


class Tabs(Widget):
    """Onglets."""

    def __init__(self, **properties: Any) -> None:
        super().__init__(lib.nui_tabs_create(), properties)

    current: _Property[Optional[int]] = _Property("nui_tabs_set_current", _index, "Onglet visible.", _read("nui_tabs_current", ctypes.c_int64, _position))

    def add(self, page: Widget, title: str, icon: Optional[str] = None, closable: bool = False) -> None:
        lib.nui_tabs_add(self._h, page._h, text(title), optional(icon), closable)

    def remove(self, position: int) -> None:
        lib.nui_tabs_remove(self._h, index(position))

    def set_title(self, position: int, title: str) -> None:
        lib.nui_tabs_set_title(self._h, index(position), text(title))

    def set_modified(self, position: int, modified: bool) -> None:
        lib.nui_tabs_set_modified(self._h, index(position), modified)

    def __len__(self) -> int:
        return _tabs_count(self._h)

    def __bool__(self) -> bool:
        return True

    def on_selection_changed(self, function: Callable[[Optional[int]], Any]) -> Connection:
        """Arrive aussi quand le programme change d'onglet."""
        return connect(self._h, _abi.EVENT_SELECTION_CHANGED, function, _events.index)

    def on_tab_close_requested(self, function: Callable[[int], Any]) -> Connection:
        """L'utilisateur veut fermer cet onglet : au programme de le retirer."""
        return connect(self._h, _abi.EVENT_TAB_CLOSE_REQUESTED, function, _events.number)


_tabs_count = _read("nui_tabs_count", ctypes.c_size_t)


class Splitter(Widget):
    """Deux volets séparés par une poignée."""

    def __init__(self, orientation: Orientation, start: Widget, end: Widget, **properties: Any) -> None:
        super().__init__(lib.nui_splitter_create(orientation, start._h, end._h), properties)

    @property
    def position(self) -> int:
        """Taille du volet gardé, en pixels."""
        return _splitter_position(self._h)

    def set_position(self, pixels: int, keep_end: bool = False) -> None:
        """`keep_end` : c'est le second volet qui garde sa taille."""
        lib.nui_splitter_set_position(self._h, pixels, keep_end)

    def on_split_moved(self, function: Callable[[int], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_SPLIT_MOVED, function, _events.number)


_splitter_position = _read("nui_splitter_position", ctypes.c_int32)


# ── Fenêtres ────────────────────────────────────────────────────────────


class Window(Widget):
    """Fenêtre. Affichée, elle vit jusqu'à sa fermeture, même si Python l'oublie."""

    def __init__(self, title: str = "", child: Optional[Widget] = None, size: Optional[Tuple[int, int]] = None, **properties: Any) -> None:
        super().__init__(lib.nui_window_create(text(title)), properties)
        self.__dict__["_title"] = title
        if size is not None:
            self.resize(*size)
        if child is not None:
            self.set_child(child)

    title: _Property[str] = _Property("nui_window_set_title", _text)
    subtitle: _Property[str] = _Property("nui_window_set_subtitle", _text)
    minimum_size: _Property[Tuple[int, int]] = _Property("nui_window_set_minimum_size", tuple, "(largeur, hauteur).")
    current_page: _Property[str] = _Property("nui_window_set_current_page", _text, "Identifiant de la page affichée.", lib.nui_window_current_page)
    search: _Property[str] = _Property("nui_window_set_search", _text, "Champ de recherche : son texte d'invite.")
    accept_files: _Property[bool] = _Property("nui_window_set_accept_files", _bool, "Accepte les fichiers déposés.")
    confirm_close: _Property[bool] = _Property(
        "nui_window_set_confirm_close", _bool, "Fermer n'appelle alors que `on_close_requested` : au programme de fermer."
    )

    def resize(self, width: int, height: int) -> None:
        lib.nui_window_resize(self._h, width, height)

    def set_child(self, child: Widget) -> None:
        lib.nui_window_set_child(self._h, child._h)

    def add_page(self, id: str, title: str, page: Widget, icon: Optional[str] = None) -> None:
        """Une page de la barre latérale. Elle reste jusqu'à la fermeture."""
        lib.nui_window_add_page(self._h, text(id), text(title), optional(icon), page._h)

    def set_page_badge(self, id: str, badge: Optional[str]) -> None:
        lib.nui_window_set_page_badge(self._h, text(id), optional(badge))

    def set_sidebar_visible(self, visible: bool) -> None:
        lib.nui_window_set_sidebar_visible(self._h, visible)

    def add_action(self, id: str, title: str, icon: Optional[str] = None, secondary: bool = False) -> None:
        """Un bouton de la barre de la fenêtre, qui arrive à `on_action`."""
        lib.nui_window_add_action(self._h, text(id), text(title), optional(icon), secondary)

    def set_action_enabled(self, id: str, enabled: bool) -> None:
        lib.nui_window_set_action_enabled(self._h, text(id), enabled)

    def set_menu_bar(self, *menus: Menu) -> None:
        lib.nui_window_set_menu_bar(self._h, (ctypes.c_void_p * len(menus))(*(m._h for m in menus)), len(menus))

    def toast(self, message: str, tone: Tone = Tone.NEUTRAL) -> None:
        """Message bref en bas de la fenêtre."""
        lib.nui_window_toast(self._h, text(message), tone)

    def show(self) -> None:
        lib.nui_window_show(self._h)

    def close(self) -> None:
        """Ferme et détruit la fenêtre, avec son contenu."""
        lib.nui_window_close(self._h)

    def save_png(self, file: PathLike) -> None:
        lib.nui_window_save_png(self._h, path(file))

    def on_close_requested(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_CLOSE_REQUESTED, function, _events.nothing)

    def on_resized(self, function: Callable[[int, int], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_RESIZED, function, _events.size)

    def on_active_changed(self, function: Callable[[bool], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_ACTIVE_CHANGED, function, _events.checked)

    def on_page_changed(self, function: Callable[[str], Any]) -> Connection:
        """Arrive aussi quand le programme change de page."""
        return connect(self._h, _abi.EVENT_PAGE_CHANGED, function, _events.text)

    def on_search_changed(self, function: Callable[[str], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_SEARCH_CHANGED, function, _events.text)

    def on_files_dropped(self, function: Callable[[ListOf[Path]], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_FILES_DROPPED, function, _events.paths)


class Dialog(Widget):
    """Dialogue dont le contenu est un widget. Pour un simple message, voir
    `show_message`."""

    def __init__(self, owner: Widget, title: str = "", child: Optional[Widget] = None, **properties: Any) -> None:
        super().__init__(lib.nui_dialog_create(owner._h, text(title)), properties)
        if child is not None:
            self.set_child(child)

    def set_child(self, child: Widget) -> None:
        lib.nui_dialog_set_child(self._h, child._h)

    def add_button(self, id: str, title: str, role: ButtonRole = ButtonRole.NORMAL) -> None:
        """Choisi, il arrive à `on_action` ; le dialogue reste ouvert jusqu'à `close`."""
        lib.nui_dialog_add_button(self._h, text(id), text(title), role)

    def set_button_enabled(self, id: str, enabled: bool) -> None:
        lib.nui_dialog_set_button_enabled(self._h, text(id), enabled)

    def show(self) -> None:
        lib.nui_dialog_show(self._h)

    def close(self) -> None:
        lib.nui_dialog_close(self._h)

    def on_closed(self, function: Callable[[], Any]) -> Connection:
        """Refermé par l'utilisateur."""
        return connect(self._h, _abi.EVENT_CLOSED, function, _events.nothing)


class Popover(Widget):
    """Bulle attachée à un widget."""

    def __init__(self, anchor: Widget, child: Optional[Widget] = None, **properties: Any) -> None:
        super().__init__(lib.nui_popover_create(anchor._h), properties)
        if child is not None:
            self.set_child(child)

    def set_child(self, child: Widget) -> None:
        lib.nui_popover_set_child(self._h, child._h)

    def show(self) -> None:
        lib.nui_popover_show(self._h)

    def hide(self) -> None:
        lib.nui_popover_hide(self._h)

    def on_closed(self, function: Callable[[], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_CLOSED, function, _events.nothing)


# ── Composants dessinés ─────────────────────────────────────────────────


class Drawing(Object):
    """Dessin d'une `Canvas`. Un tracé se compose (`rect`, `move_to`…), puis `paint`
    le peint et en commence un autre. En pixels logiques, depuis le coin haut gauche."""

    def __init__(self) -> None:
        super().__init__(lib.nui_drawing_create())

    def clear(self) -> "Drawing":
        lib.nui_drawing_clear(self._h)
        return self

    def move_to(self, x: float, y: float) -> "Drawing":
        """Commence une ligne."""
        lib.nui_drawing_move_to(self._h, x, y)
        return self

    def line_to(self, x: float, y: float) -> "Drawing":
        lib.nui_drawing_line_to(self._h, x, y)
        return self

    def cubic_to(self, x1: float, y1: float, x2: float, y2: float, x: float, y: float) -> "Drawing":
        """Courbe de Bézier jusqu'à (x, y), par deux points de contrôle."""
        lib.nui_drawing_cubic_to(self._h, x1, y1, x2, y2, x, y)
        return self

    def arc(self, center_x: float, center_y: float, radius: float, start: float, sweep: float) -> "Drawing":
        """Arc de cercle, relié à ce qui précède. En radians : 0 à droite, dans le sens
        des aiguilles d'une montre."""
        lib.nui_drawing_arc(self._h, center_x, center_y, radius, start, sweep)
        return self

    def close_path(self) -> "Drawing":
        """Relie le dernier point au premier."""
        lib.nui_drawing_close_path(self._h)
        return self

    def rect(self, x: float, y: float, width: float, height: float, radius: float = 0) -> "Drawing":
        """`radius` : rayon des coins."""
        lib.nui_drawing_rect(self._h, x, y, width, height, radius)
        return self

    def circle(self, center_x: float, center_y: float, radius: float) -> "Drawing":
        lib.nui_drawing_circle(self._h, center_x, center_y, radius)
        return self

    def paint(self, fill: Optional[Tuple[int, ...]] = None, stroke: Optional[Tuple[int, ...]] = None, stroke_width: float = 1) -> "Drawing":
        """Peint l'intérieur et le trait du tracé ; None : sans."""
        lib.nui_drawing_paint(self._h, _color(fill), _color(stroke), stroke_width)
        return self

    def text(
        self, x: float, y: float, content: str, size: float, color: Tuple[int, ...], bold: bool = False,
        horizontal: Align = Align.START, vertical: Align = Align.CENTER,
    ) -> "Drawing":
        """Écrit une ligne dans la police de l'interface. `horizontal` et `vertical` : ce
        que (x, y) désigne dans le texte, son début, son milieu ou sa fin."""
        lib.nui_drawing_text(self._h, x, y, text(content), size, bold, _color(color), horizontal, vertical)
        return self

    def push_clip(self, x: float, y: float, width: float, height: float) -> "Drawing":
        """Limite la suite du dessin à un rectangle, jusqu'à `pop_clip`."""
        lib.nui_drawing_push_clip(self._h, x, y, width, height)
        return self

    def pop_clip(self) -> "Drawing":
        lib.nui_drawing_pop_clip(self._h)
        return self


class Canvas(Widget):
    """Surface dessinée par le programme : la classe à étendre pour écrire son
    propre widget.

        class Gauge(Canvas):
            def __init__(self, value):
                super().__init__()
                self.value = value
                self.update()

            def measure(self, width):
                return 120, 24

            def paint(self, drawing, width, height):
                drawing.rect(0, 0, width * self.value, height, 4).paint((53, 132, 228))

    `__init__` finit par `update`, qui donne la première taille. La surface se tient
    en vie elle-même jusqu'à sa destruction : une qui n'est jamais placée se détruit
    par `destroy`. Provisoire, comme toute l'interface 0.x."""

    def __init__(self) -> None:
        super().__init__(lib.nui_canvas_create())
        self._drawing: Optional[Drawing] = None
        self._measured: Optional[Tuple[int, int]] = None
        connect(self._h, _abi.EVENT_RESIZED, self.update, _events.nothing)

    def paint(self, drawing: Drawing, width: int, height: int) -> None:
        """Dessine le contenu. Appelée quand la taille change et par `update`."""

    def measure(self, width: int) -> Optional[Tuple[int, int]]:
        """Taille dont le contenu a besoin, pour la largeur actuelle (0 au départ) ;
        None : celle de `minimum_size`. La largeur rendue ne doit pas dépendre de celle
        reçue."""
        return None

    def update(self) -> None:
        """Mesure et dessine à nouveau : à appeler quand le contenu change."""
        width, height = self.size
        need = self.measure(width)
        if need is not None and need != self._measured:
            self._measured = need
            lib.nui_widget_set_minimum_size(self._h, *need)
        if not width or not height:
            return
        if self._drawing is None:
            self._drawing = Drawing()
        self._drawing.clear()
        self.paint(self._drawing, width, height)
        lib.nui_canvas_set_drawing(self._h, self._drawing._h)

    @property
    def size(self) -> Tuple[int, int]:
        """Taille actuelle ; 0 tant que la surface n'est pas à l'écran."""
        width, height = ctypes.c_int32(), ctypes.c_int32()
        lib.nui_canvas_size(self._h, ctypes.byref(width), ctypes.byref(height))
        return width.value, height.value

    def on_pointer_down(self, function: Callable[[PointerEvent], Any]) -> Connection:
        """Bouton enfoncé, ou doigt posé."""
        return connect(self._h, _abi.EVENT_POINTER_DOWN, function, _events.pointer)

    def on_pointer_moved(self, function: Callable[[PointerEvent], Any]) -> Connection:
        """Déplacement, bouton enfoncé ou non."""
        return connect(self._h, _abi.EVENT_POINTER_MOVED, function, _events.pointer)

    def on_pointer_up(self, function: Callable[[PointerEvent], Any]) -> Connection:
        return connect(self._h, _abi.EVENT_POINTER_UP, function, _events.pointer)

    def on_pointer_entered(self, function: Callable[[PointerEvent], Any]) -> Connection:
        """Le pointeur entre dans la surface."""
        return connect(self._h, _abi.EVENT_POINTER_ENTERED, function, _events.pointer)

    def on_pointer_left(self, function: Callable[[], Any]) -> Connection:
        """Le pointeur sort de la surface."""
        return connect(self._h, _abi.EVENT_POINTER_LEFT, function, _events.nothing)

    def on_pointer_cancelled(self, function: Callable[[], Any]) -> Connection:
        """Geste interrompu : `on_pointer_up` ne viendra pas."""
        return connect(self._h, _abi.EVENT_POINTER_CANCELLED, function, _events.nothing)

    def on_scrolled(self, function: Callable[[float, float], Any]) -> Connection:
        """Molette ou défilement, en pixels."""
        return connect(self._h, _abi.EVENT_SCROLLED, function, _events.scroll)

    def on_key_pressed(self, function: Callable[[str], Any]) -> Connection:
        """Touche qui n'écrit rien, ou raccourci : « Left », « Primary+C »."""
        return connect(self._h, _abi.EVENT_KEY_PRESSED, function, _events.text)

    def on_text_input(self, function: Callable[[str], Any]) -> Connection:
        """Texte tapé, déjà composé."""
        return connect(self._h, _abi.EVENT_TEXT_INPUT, function, _events.text)

    def on_appearance_changed(self, function: Callable[[bool], Any]) -> Connection:
        """Autre thème du système ; vrai s'il est sombre."""
        return connect(self._h, _abi.EVENT_APPEARANCE_CHANGED, function, _events.checked)

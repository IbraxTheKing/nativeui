"""Structures et rappels de l'interface C."""

from ctypes import CFUNCTYPE, POINTER, Structure, c_char_p, c_double, c_int32, c_int64, c_size_t, c_uint8, c_uint32, c_void_p


class NuiColor(Structure):
    _fields_ = [("red", c_uint8), ("green", c_uint8), ("blue", c_uint8), ("alpha", c_uint8)]


class NuiRect(Structure):
    _fields_ = [("x", c_double), ("y", c_double), ("width", c_double), ("height", c_double)]


class NuiFileFilter(Structure):
    _fields_ = [("name", c_char_p), ("extensions", c_char_p)]


class NuiEvent(Structure):
    _fields_ = [
        ("struct_size", c_uint32),
        ("kind", c_int32),
        ("source", c_void_p),
        ("text", c_char_p),
        ("index", c_int64),
        ("value", c_double),
        ("checked", c_int32),
        ("width", c_int32),
        ("height", c_int32),
        ("year", c_int32),
        ("month", c_int32),
        ("day", c_int32),
        ("paths", POINTER(c_char_p)),
        ("path_count", c_size_t),
        ("x", c_double),
        ("y", c_double),
        ("button", c_int32),
        ("clicks", c_int32),
    ]


NuiCallback = CFUNCTYPE(None, POINTER(NuiEvent), c_void_p)
NuiDestroy = CFUNCTYPE(None, c_void_p)

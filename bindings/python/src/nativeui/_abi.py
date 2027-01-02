"""Signatures de l'interface C. Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier."""

from ctypes import POINTER, c_char_p, c_double, c_int32, c_int64, c_size_t, c_uint32, c_void_p

from ._structs import NuiCallback, NuiColor, NuiDestroy, NuiFileFilter, NuiRect

ABI_VERSION_MAJOR = 0
ABI_VERSION_MINOR = 3
NO_INDEX = -1
EVENT_CLICKED = 1
EVENT_TEXT_CHANGED = 2
EVENT_ACTIVATED = 3
EVENT_TOGGLED = 4
EVENT_VALUE_CHANGED = 5
EVENT_SELECTION_CHANGED = 6
EVENT_DATE_CHANGED = 7
EVENT_ACTION = 8
EVENT_CLOSE_REQUESTED = 9
EVENT_CLOSED = 10
EVENT_RESIZED = 11
EVENT_ACTIVE_CHANGED = 12
EVENT_PAGE_CHANGED = 13
EVENT_SEARCH_CHANGED = 14
EVENT_FILES_DROPPED = 15
EVENT_TAB_CLOSE_REQUESTED = 16
EVENT_SPLIT_MOVED = 17
EVENT_FOCUS_CHANGED = 18
EVENT_DESTROYED = 19
EVENT_TIMEOUT = 20
EVENT_POINTER_DOWN = 21
EVENT_POINTER_MOVED = 22
EVENT_POINTER_UP = 23
EVENT_POINTER_ENTERED = 24
EVENT_POINTER_LEFT = 25
EVENT_POINTER_CANCELLED = 26
EVENT_SCROLLED = 27
EVENT_KEY_PRESSED = 28
EVENT_TEXT_INPUT = 29
EVENT_STARTED = 40
EVENT_SUSPENDED = 41
EVENT_RESUMED = 42
EVENT_CLOSING = 43
EVENT_APPEARANCE_CHANGED = 44
EVENT_POSTED = 60
EVENT_RESPONSE = 61
EVENT_FILES_CHOSEN = 62
EVENT_CLIPBOARD_TEXT = 63
OK = 0
ERROR_NULL_ARGUMENT = 1
ERROR_INVALID_ARGUMENT = 2
ERROR_INVALID_UTF8 = 3
ERROR_INVALID_HANDLE = 4
ERROR_WRONG_TYPE = 5
ERROR_WRONG_THREAD = 6
ERROR_NOT_INITIALIZED = 7
ERROR_ALREADY_INITIALIZED = 8
ERROR_INVALID_STATE = 9
ERROR_UNSUPPORTED = 10
ERROR_PLATFORM = 11
ERROR_INTERNAL = 12

# Retour, arguments, et ce que vérifie l'appel.
FUNCTIONS = {
    "nui_abi_version": (c_uint32, (), ""),
    "nui_version": (c_char_p, (), ""),
    "nui_application_create": (c_void_p, (c_char_p,), "handle"),
    "nui_application_run": (c_int32, (c_void_p,), "status"),
    "nui_application_is_running": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_application_quit": (c_int32, (c_void_p,), "status"),
    "nui_application_set_quit_on_last_window": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_application_set_color_scheme": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_application_set_accent_color": (c_int32, (c_void_p, POINTER(NuiColor),), "status"),
    "nui_application_is_dark": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_application_locale": (c_void_p, (c_void_p,), "string"),
    "nui_application_set_style_sheet": (c_int32, (c_void_p, c_char_p, c_char_p,), "status"),
    "nui_application_remove_style_sheet": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_application_announce": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_is_ui_thread": (c_int32, (), ""),
    "nui_application_platform": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_application_toolkit": (c_void_p, (c_void_p,), "string"),
    "nui_application_support": (c_int32, (c_void_p, c_int32, POINTER(c_int32),), "status"),
    "nui_timer_create": (c_void_p, (c_uint32,), "handle"),
    "nui_timer_start": (c_int32, (c_void_p,), "status"),
    "nui_timer_stop": (c_int32, (c_void_p,), "status"),
    "nui_timer_set_interval": (c_int32, (c_void_p, c_uint32,), "status"),
    "nui_canvas_create": (c_void_p, (), "handle"),
    "nui_canvas_set_drawing": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_canvas_size": (c_int32, (c_void_p, POINTER(c_int32), POINTER(c_int32),), "status"),
    "nui_drawing_create": (c_void_p, (), "handle"),
    "nui_drawing_clear": (c_int32, (c_void_p,), "status"),
    "nui_drawing_move_to": (c_int32, (c_void_p, c_double, c_double,), "status"),
    "nui_drawing_line_to": (c_int32, (c_void_p, c_double, c_double,), "status"),
    "nui_drawing_cubic_to": (c_int32, (c_void_p, c_double, c_double, c_double, c_double, c_double, c_double,), "status"),
    "nui_drawing_arc": (c_int32, (c_void_p, c_double, c_double, c_double, c_double, c_double,), "status"),
    "nui_drawing_close_path": (c_int32, (c_void_p,), "status"),
    "nui_drawing_rect": (c_int32, (c_void_p, c_double, c_double, c_double, c_double, c_double,), "status"),
    "nui_drawing_circle": (c_int32, (c_void_p, c_double, c_double, c_double,), "status"),
    "nui_drawing_paint": (c_int32, (c_void_p, POINTER(NuiColor), POINTER(NuiColor), c_double,), "status"),
    "nui_drawing_text": (c_int32, (c_void_p, c_double, c_double, c_char_p, c_double, c_int32, POINTER(NuiColor), c_int32, c_int32,), "status"),
    "nui_drawing_push_clip": (c_int32, (c_void_p, c_double, c_double, c_double, c_double,), "status"),
    "nui_drawing_pop_clip": (c_int32, (c_void_p,), "status"),
    "nui_test_canvas_resize": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_test_canvas_pointer": (c_int32, (c_void_p, c_int32, c_double, c_double,), "status"),
    "nui_test_canvas_key": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_test_canvas_drawing": (c_void_p, (c_void_p,), "string"),
    "nui_object_connect": (c_void_p, (c_void_p, c_int32, NuiCallback, c_void_p, NuiDestroy,), "handle"),
    "nui_connection_disconnect": (c_int32, (c_void_p,), "status"),
    "nui_application_post": (c_int32, (NuiCallback, c_void_p, NuiDestroy,), "status"),
    "nui_widget_remove_from_parent": (c_int32, (c_void_p,), "status"),
    "nui_layout_create": (c_void_p, (c_int32,), "handle"),
    "nui_layout_create_flow": (c_void_p, (c_int32,), "handle"),
    "nui_layout_create_overlay": (c_void_p, (), "handle"),
    "nui_layout_add": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_layout_insert": (c_int32, (c_void_p, c_size_t, c_void_p,), "status"),
    "nui_layout_add_stretch": (c_int32, (c_void_p,), "status"),
    "nui_layout_add_spacing": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_layout_set_spacing": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_layout_set_homogeneous": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_layout_count": (c_int32, (c_void_p, POINTER(c_size_t),), "status"),
    "nui_layout_clear": (c_int32, (c_void_p,), "status"),
    "nui_grid_create": (c_void_p, (), "handle"),
    "nui_grid_set": (c_int32, (c_void_p, c_void_p, c_int32, c_int32, c_int32, c_int32,), "status"),
    "nui_grid_set_spacing": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_grid_clear": (c_int32, (c_void_p,), "status"),
    "nui_card_create": (c_void_p, (), "handle"),
    "nui_card_set_child": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_card_set_padding": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_scroll_area_create": (c_void_p, (), "handle"),
    "nui_scroll_area_set_child": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_scroll_area_scroll_to": (c_int32, (c_void_p, c_double,), "status"),
    "nui_scroll_area_set_follow_end": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_expander_create": (c_void_p, (c_char_p,), "handle"),
    "nui_expander_set_child": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_expander_set_expanded": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_expander_is_expanded": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_stack_create": (c_void_p, (), "handle"),
    "nui_stack_add": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_stack_set_current": (c_int32, (c_void_p, c_size_t,), "status"),
    "nui_stack_current": (c_int32, (c_void_p, POINTER(c_int64),), "status"),
    "nui_tabs_create": (c_void_p, (), "handle"),
    "nui_tabs_add": (c_int32, (c_void_p, c_void_p, c_char_p, c_char_p, c_int32,), "status"),
    "nui_tabs_remove": (c_int32, (c_void_p, c_size_t,), "status"),
    "nui_tabs_set_title": (c_int32, (c_void_p, c_size_t, c_char_p,), "status"),
    "nui_tabs_set_modified": (c_int32, (c_void_p, c_size_t, c_int32,), "status"),
    "nui_tabs_set_current": (c_int32, (c_void_p, c_size_t,), "status"),
    "nui_tabs_current": (c_int32, (c_void_p, POINTER(c_int64),), "status"),
    "nui_tabs_count": (c_int32, (c_void_p, POINTER(c_size_t),), "status"),
    "nui_splitter_create": (c_void_p, (c_int32, c_void_p, c_void_p,), "handle"),
    "nui_splitter_set_position": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_splitter_position": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_menu_create": (c_void_p, (c_char_p,), "handle"),
    "nui_menu_add_item": (c_int32, (c_void_p, c_char_p, c_char_p, c_char_p, c_char_p,), "status"),
    "nui_menu_add_separator": (c_int32, (c_void_p,), "status"),
    "nui_menu_add_submenu": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_menu_set_enabled": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_menu_set_checked": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_menu_set_destructive": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_object_destroy": (c_int32, (c_void_p,), "status"),
    "nui_object_release": (c_int32, (c_void_p,), "status"),
    "nui_object_is_alive": (c_int32, (c_void_p,), ""),
    "nui_show_message": (c_int32, (c_void_p, c_int32, c_char_p, c_char_p, POINTER(c_char_p), POINTER(c_int32), c_size_t, NuiCallback, c_void_p, NuiDestroy,), "status"),
    "nui_show_text_prompt": (c_int32, (c_void_p, c_char_p, c_char_p, c_char_p, c_char_p, c_char_p, NuiCallback, c_void_p, NuiDestroy,), "status"),
    "nui_show_file_dialog": (c_int32, (c_void_p, c_int32, c_char_p, c_char_p, c_char_p, POINTER(NuiFileFilter), c_size_t, NuiCallback, c_void_p, NuiDestroy,), "status"),
    "nui_application_set_clipboard_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_application_request_clipboard_text": (c_int32, (c_void_p, NuiCallback, c_void_p, NuiDestroy,), "status"),
    "nui_application_open_uri": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_application_notify": (c_int32, (c_void_p, c_char_p, c_char_p,), "status"),
    "nui_application_move_to_trash": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_application_reveal_file": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_last_error": (c_int32, (), ""),
    "nui_last_error_message": (c_char_p, (), ""),
    "nui_test_application_create": (c_void_p, (c_char_p,), "handle"),
    "nui_test_click": (c_int32, (c_void_p,), "status"),
    "nui_test_type": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_test_activate": (c_int32, (c_void_p,), "status"),
    "nui_test_toggle": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_test_set_value": (c_int32, (c_void_p, c_double,), "status"),
    "nui_test_select": (c_int32, (c_void_p, c_int64,), "status"),
    "nui_test_action": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_test_close": (c_int32, (c_void_p,), "status"),
    "nui_test_answer_dialog": (c_int32, (c_int64, c_char_p,), "status"),
    "nui_test_answer_files": (c_int32, (POINTER(c_char_p), c_size_t,), "status"),
    "nui_test_panic": (c_int32, (), "status"),
    "nui_string_free": (None, (c_void_p,), ""),
    "nui_widget_set_visible": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_widget_set_enabled": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_widget_set_tooltip": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_widget_set_margins": (c_int32, (c_void_p, c_int32, c_int32, c_int32, c_int32,), "status"),
    "nui_widget_set_expand": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_widget_set_align": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_widget_set_minimum_size": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_widget_set_maximum_width": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_widget_set_opacity": (c_int32, (c_void_p, c_double,), "status"),
    "nui_widget_set_foreground": (c_int32, (c_void_p, POINTER(NuiColor),), "status"),
    "nui_widget_set_background": (c_int32, (c_void_p, POINTER(NuiColor),), "status"),
    "nui_widget_set_corner_radius": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_widget_set_material": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_widget_set_name": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_widget_set_class": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_widget_set_style": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_widget_focus": (c_int32, (c_void_p,), "status"),
    "nui_widget_has_focus": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_widget_bounds": (c_int32, (c_void_p, POINTER(NuiRect),), "status"),
    "nui_widget_set_accessible_name": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_widget_set_accessible_description": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_widget_set_accessible_role": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_widget_set_accessible_label": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_widget_set_context_menu": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_label_create": (c_void_p, (c_char_p,), "handle"),
    "nui_label_set_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_label_text": (c_void_p, (c_void_p,), "string"),
    "nui_label_set_style": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_label_set_tone": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_label_set_wrap": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_label_set_elided": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_button_create": (c_void_p, (c_char_p,), "handle"),
    "nui_button_set_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_button_set_icon": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_button_set_style": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_button_set_checked": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_button_set_menu": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_line_edit_create": (c_void_p, (c_int32,), "handle"),
    "nui_line_edit_set_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_line_edit_text": (c_void_p, (c_void_p,), "string"),
    "nui_line_edit_set_placeholder": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_text_edit_create": (c_void_p, (c_int32,), "handle"),
    "nui_text_edit_set_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_text_edit_text": (c_void_p, (c_void_p,), "string"),
    "nui_text_edit_set_wrap": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_check_box_create": (c_void_p, (c_char_p, c_int32,), "handle"),
    "nui_check_box_set_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_check_box_set_checked": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_check_box_is_checked": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_switch_create": (c_void_p, (c_int32,), "handle"),
    "nui_switch_set_checked": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_switch_is_checked": (c_int32, (c_void_p, POINTER(c_int32),), "status"),
    "nui_slider_create": (c_void_p, (c_double, c_double, c_double,), "handle"),
    "nui_slider_set_range": (c_int32, (c_void_p, c_double, c_double, c_double,), "status"),
    "nui_slider_set_value": (c_int32, (c_void_p, c_double,), "status"),
    "nui_slider_value": (c_int32, (c_void_p, POINTER(c_double),), "status"),
    "nui_number_field_create": (c_void_p, (c_double, c_double, c_double,), "handle"),
    "nui_number_field_set_range": (c_int32, (c_void_p, c_double, c_double, c_double,), "status"),
    "nui_number_field_set_value": (c_int32, (c_void_p, c_double,), "status"),
    "nui_number_field_value": (c_int32, (c_void_p, POINTER(c_double),), "status"),
    "nui_number_field_set_digits": (c_int32, (c_void_p, c_uint32,), "status"),
    "nui_choice_create": (c_void_p, (c_int32, POINTER(c_char_p), c_size_t,), "handle"),
    "nui_choice_set_items": (c_int32, (c_void_p, POINTER(c_char_p), c_size_t,), "status"),
    "nui_choice_set_current": (c_int32, (c_void_p, c_int64,), "status"),
    "nui_choice_current": (c_int32, (c_void_p, POINTER(c_int64),), "status"),
    "nui_list_create": (c_void_p, (), "handle"),
    "nui_list_insert": (c_int32, (c_void_p, c_size_t, c_char_p, c_char_p, c_char_p,), "status"),
    "nui_list_set": (c_int32, (c_void_p, c_size_t, c_char_p, c_char_p, c_char_p,), "status"),
    "nui_list_set_titles": (c_int32, (c_void_p, POINTER(c_char_p), c_size_t,), "status"),
    "nui_list_remove": (c_int32, (c_void_p, c_size_t, c_size_t,), "status"),
    "nui_list_count": (c_int32, (c_void_p, POINTER(c_size_t),), "status"),
    "nui_list_set_current": (c_int32, (c_void_p, c_int64,), "status"),
    "nui_list_current": (c_int32, (c_void_p, POINTER(c_int64),), "status"),
    "nui_date_picker_create": (c_void_p, (), "handle"),
    "nui_date_picker_set_date": (c_int32, (c_void_p, c_int32, c_int32, c_int32,), "status"),
    "nui_date_picker_date": (c_int32, (c_void_p, POINTER(c_int32), POINTER(c_int32), POINTER(c_int32),), "status"),
    "nui_progress_bar_create": (c_void_p, (), "handle"),
    "nui_progress_bar_set_value": (c_int32, (c_void_p, c_double,), "status"),
    "nui_spinner_create": (c_void_p, (), "handle"),
    "nui_spinner_set_active": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_icon_create": (c_void_p, (c_char_p, c_int32,), "handle"),
    "nui_icon_set_tone": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_badge_create": (c_void_p, (c_char_p, c_int32,), "handle"),
    "nui_badge_set": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_image_create": (c_void_p, (), "handle"),
    "nui_image_set_rgba": (c_int32, (c_void_p, c_uint32, c_uint32, c_char_p, c_size_t,), "status"),
    "nui_info_bar_create": (c_void_p, (c_char_p, c_char_p, c_int32,), "handle"),
    "nui_info_bar_set_text": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_info_bar_set_action": (c_int32, (c_void_p, c_char_p, c_char_p,), "status"),
    "nui_info_bar_set_closable": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_separator_create": (c_void_p, (), "handle"),
    "nui_window_create": (c_void_p, (c_char_p,), "handle"),
    "nui_window_set_title": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_window_set_subtitle": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_window_resize": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_window_set_minimum_size": (c_int32, (c_void_p, c_int32, c_int32,), "status"),
    "nui_window_set_child": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_window_add_page": (c_int32, (c_void_p, c_char_p, c_char_p, c_char_p, c_void_p,), "status"),
    "nui_window_set_current_page": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_window_current_page": (c_void_p, (c_void_p,), "string"),
    "nui_window_set_page_badge": (c_int32, (c_void_p, c_char_p, c_char_p,), "status"),
    "nui_window_set_sidebar_visible": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_window_add_action": (c_int32, (c_void_p, c_char_p, c_char_p, c_char_p, c_int32,), "status"),
    "nui_window_set_action_enabled": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_window_set_menu_bar": (c_int32, (c_void_p, POINTER(c_void_p), c_size_t,), "status"),
    "nui_window_set_search": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_window_set_accept_files": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_window_toast": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_window_set_confirm_close": (c_int32, (c_void_p, c_int32,), "status"),
    "nui_window_show": (c_int32, (c_void_p,), "status"),
    "nui_window_close": (c_int32, (c_void_p,), "status"),
    "nui_window_save_png": (c_int32, (c_void_p, c_char_p,), "status"),
    "nui_dialog_create": (c_void_p, (c_void_p, c_char_p,), "handle"),
    "nui_dialog_set_child": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_dialog_add_button": (c_int32, (c_void_p, c_char_p, c_char_p, c_int32,), "status"),
    "nui_dialog_set_button_enabled": (c_int32, (c_void_p, c_char_p, c_int32,), "status"),
    "nui_dialog_show": (c_int32, (c_void_p,), "status"),
    "nui_dialog_close": (c_int32, (c_void_p,), "status"),
    "nui_popover_create": (c_void_p, (c_void_p,), "handle"),
    "nui_popover_set_child": (c_int32, (c_void_p, c_void_p,), "status"),
    "nui_popover_show": (c_int32, (c_void_p,), "status"),
    "nui_popover_hide": (c_int32, (c_void_p,), "status"),
}

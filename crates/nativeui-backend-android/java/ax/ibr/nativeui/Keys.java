package ax.ibr.nativeui;

import android.view.KeyEvent;

/** Noms de touches et modificateurs, comme {@code protocol::shortcut}. */
final class Keys {
    private Keys() {}

    static int modifiers(int meta) {
        return ((meta & KeyEvent.META_CTRL_ON) != 0 ? 1 : 0) | ((meta & KeyEvent.META_SHIFT_ON) != 0 ? 2 : 0) | ((meta & KeyEvent.META_ALT_ON) != 0 ? 4 : 0);
    }

    static String name(KeyEvent e) {
        int code = e.getKeyCode();
        switch (code) {
            case KeyEvent.KEYCODE_ENTER:
            case KeyEvent.KEYCODE_NUMPAD_ENTER: return "Enter";
            case KeyEvent.KEYCODE_ESCAPE: return "Escape";
            case KeyEvent.KEYCODE_TAB: return "Tab";
            case KeyEvent.KEYCODE_FORWARD_DEL: return "Delete";
            case KeyEvent.KEYCODE_DEL: return "Backspace";
            case KeyEvent.KEYCODE_SPACE: return "Space";
            case KeyEvent.KEYCODE_DPAD_LEFT: return "Left";
            case KeyEvent.KEYCODE_DPAD_RIGHT: return "Right";
            case KeyEvent.KEYCODE_DPAD_UP: return "Up";
            case KeyEvent.KEYCODE_DPAD_DOWN: return "Down";
            case KeyEvent.KEYCODE_MOVE_HOME: return "Home";
            case KeyEvent.KEYCODE_MOVE_END: return "End";
            case KeyEvent.KEYCODE_PAGE_UP: return "PageUp";
            case KeyEvent.KEYCODE_PAGE_DOWN: return "PageDown";
            case KeyEvent.KEYCODE_INSERT: return "Insert";
            default:
        }
        if (code >= KeyEvent.KEYCODE_F1 && code <= KeyEvent.KEYCODE_F12) {
            return "F" + (code - KeyEvent.KEYCODE_F1 + 1);
        }
        int c = e.getUnicodeChar(0);
        return c > 32 ? new String(Character.toChars(Character.toLowerCase(c))) : null;
    }

    static String shortcut(KeyEvent e) {
        String name = name(e);
        int m = modifiers(e.getMetaState());
        return name == null ? null : ((m & 1) != 0 ? "C+" : "") + ((m & 2) != 0 ? "S+" : "") + ((m & 4) != 0 ? "A+" : "") + name;
    }
}

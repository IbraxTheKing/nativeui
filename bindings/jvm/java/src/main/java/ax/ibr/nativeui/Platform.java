// Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier.
package ax.ibr.nativeui;

/** Système. */
public enum Platform {
    /** Système que cette version de l'interface C ne connaît pas. */
    UNKNOWN(0),
    /** Linux, GTK 4 et libadwaita. */
    LINUX(1),
    /** Windows, WinUI 3. */
    WINDOWS(2),
    /** macOS, AppKit. */
    MACOS(3),
    /** Android. */
    ANDROID(4),
    /** iOS et iPadOS. */
    IOS(5),
    /** Sans affichage : `nui_test_application_create`. */
    HEADLESS(6);

    final int value;

    Platform(int value) {
        this.value = value;
    }

    static Platform of(int value) {
        for (Platform v : values()) {
            if (v.value == value) return v;
        }
        throw new IllegalArgumentException("Platform inconnue : " + value);
    }
}

package ax.ibr.nativeui;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Locale;

/**
 * Trouve et charge la bibliothèque native : la propriété `nativeui.library` si elle est donnée,
 * sinon celle du paquet, sinon celle du système.
 */
final class Library {
    private static final String BOOTSTRAP = "Microsoft.WindowsAppRuntime.Bootstrap.dll";

    private Library() {}

    static void load() {
        String chosen = System.getProperty("nativeui.library");
        String file = System.mapLibraryName("nativeui_jni");
        String folder = "/ax/ibr/nativeui/native/" + platform() + "/";
        try {
            if (chosen != null) {
                System.load(new File(chosen).getAbsolutePath());
            } else if (Library.class.getResource(folder + file) != null) {
                System.load(extract(folder, file).toString());
            } else {
                System.loadLibrary("nativeui_jni");
            }
        } catch (UnsatisfiedLinkError e) {
            String help = platform().startsWith("linux") && !android()
                ? " Il faut GTK 4.14 et libadwaita 1.5 (Ubuntu 24.04 : apt install libgtk-4-1 libadwaita-1-0)."
                : "";
            throw link("bibliothèque native de NativeUI introuvable ou incomplète pour " + platform() + " : " + e.getMessage() + "." + help, e);
        }
        int abi = Abi.abiVersion();
        if (abi >> 16 != Abi.ABI_VERSION_MAJOR || (abi & 0xFFFF) != Abi.ABI_VERSION_MINOR) {
            throw link("les classes et la bibliothèque native de NativeUI n'ont pas la même version", null);
        }
    }

    private static UnsatisfiedLinkError link(String message, Throwable cause) {
        UnsatisfiedLinkError e = new UnsatisfiedLinkError(message);
        e.initCause(cause);
        return e;
    }

    private static boolean android() {
        return System.getProperty("java.vendor", "").contains("Android");
    }

    private static String platform() {
        String os = System.getProperty("os.name").toLowerCase(Locale.ROOT);
        String arch = System.getProperty("os.arch").toLowerCase(Locale.ROOT);
        return (os.startsWith("windows") ? "windows" : os.startsWith("mac") ? "macos" : os.replace(' ', '-'))
            + "-" + (arch.equals("amd64") || arch.equals("x64") ? "x86_64" : arch.equals("arm64") ? "aarch64" : arch);
    }

    /** Le système ne charge qu'un vrai fichier : on en écrit une copie, effacée à la fin. */
    private static Path extract(String folder, String file) {
        try {
            Path directory = Files.createTempDirectory("nativeui-");
            directory.toFile().deleteOnExit();
            // Sous Windows, la DLL d'amorçage va à côté. Le système la garde ouverte : elle reste.
            for (String name : new String[] {file, BOOTSTRAP}) {
                URL resource = Library.class.getResource(folder + name);
                if (resource == null) continue;
                Path copy = directory.resolve(name);
                try (InputStream in = resource.openStream()) {
                    Files.copy(in, copy, StandardCopyOption.REPLACE_EXISTING);
                }
                copy.toFile().deleteOnExit();
            }
            return directory.resolve(file);
        } catch (IOException e) {
            throw link("bibliothèque native de NativeUI impossible à copier : " + e.getMessage(), e);
        }
    }
}

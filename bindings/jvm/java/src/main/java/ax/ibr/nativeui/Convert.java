package ax.ibr.nativeui;

import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import org.jspecify.annotations.Nullable;

/** Ce qui passe à la bibliothèque : UTF-8, sans caractère nul, qui y finirait un texte. */
final class Convert {
    private Convert() {}

    static byte[] text(String s) {
        if (s.indexOf('\0') >= 0) throw new InvalidArgumentException(Abi.ERROR_INVALID_ARGUMENT, "le texte contient un caractère nul");
        return s.getBytes(StandardCharsets.UTF_8);
    }

    static byte @Nullable [] optional(@Nullable String s) {
        return s == null || s.isEmpty() ? null : text(s);
    }

    static byte[][] texts(String... texts) {
        byte[][] r = new byte[texts.length][];
        for (int i = 0; i < r.length; i++) r[i] = text(texts[i]);
        return r;
    }

    static byte[] path(Path p) {
        return text(p.toString());
    }

    /** Négatif : aucune. */
    static long color(@Nullable Color c) {
        return c == null ? -1 : (long) c.red << 24 | c.green << 16 | c.blue << 8 | c.alpha;
    }
}

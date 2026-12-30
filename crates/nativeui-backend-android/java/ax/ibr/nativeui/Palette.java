package ax.ibr.nativeui;

import android.content.Context;
import android.graphics.Color;

/**
 * Une famille de couleurs de Material 3 : la même teinte à toutes les
 * clartés, de 0 (noir) à 100 (blanc). Les rôles (« primaire », « surface »…)
 * sont des clartés de cinq familles : voir {@link Theme}.
 *
 * Android 12 et plus récent donne ses familles, tirées du fond d'écran, à
 * treize clartés ; les autres sont calculées en CIELAB à partir de la couleur
 * moyenne de la famille. Les bibliothèques de Google font ce calcul dans un
 * espace voisin (HCT) : l'écart ne se voit pas.
 */
final class Palette {
    private static final int[] TONES = {100, 99, 95, 90, 80, 70, 60, 50, 40, 30, 20, 10, 0};

    private final double chroma, hue;
    /** Couleurs du système, dans l'ordre de TONES ; null : tout est calculé. */
    private final int[] system;

    private Palette(double chroma, double hue, int[] system) {
        this.chroma = chroma;
        this.hue = hue;
        this.system = system;
    }

    /** Famille du système : {@code first} est sa ressource la plus claire. */
    static Palette system(Context c, int first) {
        int[] colors = new int[TONES.length];
        for (int i = 0; i < colors.length; i++) {
            colors[i] = c.getColor(first + i);
        }
        double[] lch = lch(colors[7]);
        return new Palette(lch[1], lch[2], colors);
    }

    /** Teinte de {@code seed}, avec cette intensité. */
    static Palette of(int seed, double chroma, double turn) {
        return new Palette(chroma, lch(seed)[2] + Math.toRadians(turn), null);
    }

    static double chroma(int color) {
        return lch(color)[1];
    }

    int tone(int tone) {
        if (system != null) {
            for (int i = 0; i < TONES.length; i++) {
                if (TONES[i] == tone) {
                    return system[i];
                }
            }
        }
        // Une teinte vive n'existe pas à toutes les clartés : la moins atténuée
        // que l'écran sache montrer.
        double low = 0, high = chroma;
        if (rgb(tone, high, hue, true) == null) {
            for (int i = 0; i < 12; i++) {
                double mid = (low + high) / 2;
                if (rgb(tone, mid, hue, true) != null) {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            high = low;
        }
        return rgb(tone, high, hue, false);
    }

    // ── CIELAB (blanc D65) ──────────────────────────────────────────────

    private static double linear(int v) {
        double x = v / 255.0;
        return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
    }

    private static double f(double t) {
        return t > 216.0 / 24389 ? Math.cbrt(t) : (24389.0 / 27 * t + 16) / 116;
    }

    private static double inverse(double t) {
        return t * t * t > 216.0 / 24389 ? t * t * t : (116 * t - 16) * 27 / 24389;
    }

    static double[] lch(int color) {
        double r = linear(Color.red(color)), g = linear(Color.green(color)), b = linear(Color.blue(color));
        double x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047);
        double y = f(0.2126729 * r + 0.7151522 * g + 0.0721750 * b);
        double z = f((0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883);
        double a = 500 * (x - y), bb = 200 * (y - z);
        return new double[] {116 * y - 16, Math.hypot(a, bb), Math.atan2(bb, a)};
    }

    /** Null si {@code strict} et si la couleur n'existe pas en sRGB. */
    private static Integer rgb(double l, double chroma, double hue, boolean strict) {
        double fy = (l + 16) / 116, fx = fy + chroma * Math.cos(hue) / 500, fz = fy - chroma * Math.sin(hue) / 200;
        double x = inverse(fx) * 0.95047, y = inverse(fy), z = inverse(fz) * 1.08883;
        double[] c = {
            3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
            -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
            0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
        };
        int out = 0xFF;
        for (double v : c) {
            if (strict && (v < -0.002 || v > 1.002)) {
                return null;
            }
            v = Math.max(0, Math.min(1, v));
            v = v <= 0.0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - 0.055;
            out = out << 8 | (int) Math.round(v * 255);
        }
        return out;
    }
}

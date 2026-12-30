package ax.ibr.nativeui;

import android.app.Activity;
import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.util.TypedValue;
import android.view.ContextThemeWrapper;
import android.widget.TextView;

/**
 * Rôles de couleur, échelle de texte et formes de Material 3.
 *
 * Android 12 et plus récent : couleurs de l'utilisateur (fond d'écran). Avant,
 * ou si l'application a son accent : palette calculée depuis cette couleur.
 */
final class Theme {
    /**
     * Material 3 Expressive, demandé par la fenêtre (classe native
     * « expressive ») : formes marquées, titres gras, barre flottante.
     */
    static boolean expressive;

    /** En mode expressif, le bas d'une zone qui défile s'efface au lieu d'être coupé. */
    static void fade(android.view.View v) {
        v.setVerticalFadingEdgeEnabled(expressive);
        v.setFadingEdgeLength(Math.round(24 * v.getResources().getDisplayMetrics().density));
    }

    /** Contexte des vues : clair ou sombre selon le choix de l'application. */
    final Context context;
    final boolean dark;
    /** « primary », et le texte posé dessus. */
    final int accent, onAccent;
    final int primaryContainer, onPrimaryContainer, secondaryContainer, onSecondaryContainer;
    /** « surface » ; cartes, barre du bas, dialogues, champs : de plus en plus marqués. */
    final int background, surface, container, high, field;
    /** « onSurface », « onSurfaceVariant » ; bords de contrôle, séparateurs. */
    final int text, dim, outline, divider;
    final int error, onError, errorContainer, onErrorContainer, success, warning;
    final int inverse, onInverse, inversePrimary;
    final float density;
    final boolean reducedMotion, highContrast;

    Theme(Activity activity, String scheme, Integer appAccent) {
        int system = activity.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        dark = scheme.equals("Dark") || scheme.equals("System") && system == Configuration.UI_MODE_NIGHT_YES;
        Configuration c = new Configuration();
        c.uiMode = Configuration.UI_MODE_TYPE_NORMAL | (dark ? Configuration.UI_MODE_NIGHT_YES : Configuration.UI_MODE_NIGHT_NO);
        ContextThemeWrapper w = new ContextThemeWrapper(activity, dark ? android.R.style.Theme_DeviceDefault_NoActionBar : android.R.style.Theme_DeviceDefault_Light_NoActionBar);
        w.applyOverrideConfiguration(c);
        context = w;
        reducedMotion = android.provider.Settings.Global.getFloat(activity.getContentResolver(), android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1) == 0;
        highContrast = android.provider.Settings.Secure.getInt(activity.getContentResolver(), "high_text_contrast_enabled", 0) == 1;
        density = context.getResources().getDisplayMetrics().density;
        Palette p, second, neutral, variant;
        if (appAccent == null && Build.VERSION.SDK_INT >= 31) {
            p = Palette.system(context, android.R.color.system_accent1_0);
            second = Palette.system(context, android.R.color.system_accent2_0);
            neutral = Palette.system(context, android.R.color.system_neutral1_0);
            variant = Palette.system(context, android.R.color.system_neutral2_0);
        } else {
            int seed = appAccent != null ? appAccent : systemAccent(context);
            // Une couleur grise reste grise ; les autres prennent l'intensité de Material.
            double c0 = Palette.chroma(seed);
            p = Palette.of(seed, Math.min(c0, 48), 0);
            second = Palette.of(seed, Math.min(c0, 16), 0);
            neutral = Palette.of(seed, Math.min(c0, 5), 0);
            variant = Palette.of(seed, Math.min(c0, 8), 0);
        }
        accent = p.tone(dark ? 80 : 40);
        onAccent = p.tone(dark ? 20 : 100);
        primaryContainer = p.tone(dark ? 30 : 90);
        onPrimaryContainer = p.tone(dark ? 90 : 10);
        secondaryContainer = second.tone(dark ? 30 : 90);
        onSecondaryContainer = second.tone(dark ? 90 : 10);
        background = neutral.tone(dark ? 6 : 98);
        surface = neutral.tone(dark ? 10 : 96);
        container = neutral.tone(dark ? 12 : 94);
        high = neutral.tone(dark ? 17 : 92);
        field = neutral.tone(dark ? 22 : 90);
        text = neutral.tone(dark ? 90 : 10);
        dim = highContrast ? text : variant.tone(dark ? 80 : 30);
        outline = highContrast ? text : variant.tone(dark ? 60 : 50);
        divider = highContrast ? outline : variant.tone(dark ? 30 : 80);
        inverse = neutral.tone(dark ? 90 : 20);
        onInverse = neutral.tone(dark ? 20 : 95);
        inversePrimary = p.tone(dark ? 40 : 80);
        error = dark ? 0xFFFFB4AB : 0xFFBA1A1A;
        onError = dark ? 0xFF690005 : Color.WHITE;
        errorContainer = dark ? 0xFF93000A : 0xFFFFDAD6;
        onErrorContainer = dark ? 0xFFFFDAD6 : 0xFF410002;
        success = dark ? 0xFF7DDC8F : 0xFF146C2E;
        warning = dark ? 0xFFF5C26B : 0xFF8A5100;
    }

    /** Avant Android 12 : l'accent du constructeur. */
    private static int systemAccent(Context c) {
        TypedValue v = new TypedValue();
        c.getTheme().resolveAttribute(android.R.attr.colorAccent, v, true);
        return v.resourceId != 0 ? c.getColor(v.resourceId) : v.data;
    }

    static int alpha(int c, int a) {
        return (c & 0xFFFFFF) | a << 24;
    }

    int px(double dp) {
        return (int) Math.round(dp * density);
    }

    double dp(double px) {
        return px / density;
    }

    int tone(String tone, int neutral) {
        switch (tone) {
            case "Accent": return accent;
            case "Success": return success;
            case "Warning": return warning;
            case "Error": return error;
            case "Dim": return dim;
            default: return neutral;
        }
    }

    GradientDrawable shape(int color, double radius) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius((float) (radius * density));
        return d;
    }

    /** Barre d'avancement : reste et partie faite, aux bouts arrondis. */
    Drawable bar(double height) {
        android.graphics.drawable.LayerDrawable l = new android.graphics.drawable.LayerDrawable(new Drawable[] {
            shape(secondaryContainer, height / 2),
            new android.graphics.drawable.ClipDrawable(shape(accent, height / 2), android.view.Gravity.START, android.graphics.drawable.ClipDrawable.HORIZONTAL),
        });
        l.setId(0, android.R.id.background);
        l.setId(1, android.R.id.progress);
        return l;
    }

    /** Onde au toucher, limitée à la forme donnée. */
    Drawable ripple(Drawable shape, double radius) {
        return new RippleDrawable(ColorStateList.valueOf(alpha(text, 26)), shape, shape(Color.WHITE, radius));
    }

    /** Onde d'une forme qui se resserre sous le doigt. */
    Drawable ripple(Drawable shape, float[] radii, float held, int ink) {
        return new RippleDrawable(ColorStateList.valueOf(alpha(ink, 26)), shape, new Shape(this, Color.WHITE, radii, held));
    }

    /** Les huit rayons d'une forme, en pixels, depuis ceux de ses coins en dp. */
    float[] radii(double topLeft, double topRight, double bottomRight, double bottomLeft) {
        float a = (float) topLeft * density, b = (float) topRight * density, c = (float) bottomRight * density, d = (float) bottomLeft * density;
        return new float[] {a, a, b, b, c, c, d, d};
    }

    float[] radii(double all) {
        return radii(all, all, all, all);
    }

    /** Élément d'une liste groupée : coins ronds aux bouts, serrés entre deux voisins. */
    float[] grouped(boolean first, boolean last) {
        return radii(first ? 24 : 6, first ? 24 : 6, last ? 24 : 6, last ? 24 : 6);
    }

    ColorStateList enabled(int color) {
        return new ColorStateList(new int[][] {{-android.R.attr.state_enabled}, {}}, new int[] {alpha(color, 97), color});
    }

    /** Couleur d'un contrôle à deux états. */
    ColorStateList checkable(int on, int off) {
        return new ColorStateList(
                new int[][] {{-android.R.attr.state_enabled}, {android.R.attr.state_checked}, {}}, new int[] {alpha(off, 97), on, off});
    }

    GradientDrawable outlined(int color, double radius, int stroke, double width) {
        GradientDrawable d = shape(color, radius);
        d.setStroke(px(width), stroke);
        return d;
    }

    /** Fond d'un contrôle : 12 % du texte quand il est désactivé. */
    ColorStateList filled(int color) {
        return new ColorStateList(new int[][] {{-android.R.attr.state_enabled}, {}}, new int[] {Color.alpha(color) == 0 ? color : alpha(text, 31), color});
    }

    /** Texte posé sur un contrôle : 38 % du texte quand il est désactivé. */
    ColorStateList label(int color) {
        return new ColorStateList(new int[][] {{-android.R.attr.state_enabled}, {}}, new int[] {alpha(text, 97), color});
    }

    /** Échelle de texte de Material 3 : taille, interligne, approche. */
    static void style(TextView v, String style) {
        float size, line, spacing = 0;
        Typeface face = Typeface.DEFAULT;
        Typeface medium = Typeface.create("sans-serif-medium", Typeface.NORMAL);
        String features = null;
        switch (style) {
            case "Display": size = 57; line = 64; features = "tnum"; break;
            case "LargeTitle": size = 32; line = 40; break;
            case "Numeric": size = 24; line = 32; features = "tnum"; break;
            case "Title": size = 22; line = 28; break;
            case "Heading": size = 16; line = 24; spacing = 0.15f; face = medium; break;
            case "Strong": size = 14; line = 20; spacing = 0.1f; face = medium; break;
            case "Caption": size = 12; line = 16; spacing = 0.4f; break;
            case "Monospace": size = 14; line = 20; face = Typeface.MONOSPACE; break;
            default: size = 14; line = 20; spacing = 0.25f; break;
        }
        if (expressive) {
            Typeface bold = Typeface.create("sans-serif", Typeface.BOLD);
            switch (style) {
                case "Display": size = 64; line = 68; spacing = -1.5f; face = bold; break;
                case "LargeTitle": size = 40; line = 44; spacing = -0.5f; face = bold; break;
                case "Numeric": size = 28; line = 34; face = bold; break;
                case "Title": size = 20; line = 26; face = bold; break;
                default:
            }
        }
        v.setTextSize(TypedValue.COMPLEX_UNIT_SP, size);
        v.setTypeface(face);
        v.setLetterSpacing(spacing / size);
        v.setLineHeight(Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, line, v.getResources().getDisplayMetrics())));
        v.setFontFeatureSettings(features);
    }
}

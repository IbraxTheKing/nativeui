package org.nativeui;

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

/** Couleurs, tailles et fonds, dérivés du thème de l'appareil. */
final class Theme {
    /** Contexte des vues : clair ou sombre selon le choix de l'application. */
    final Context context;
    final boolean dark;
    final int accent, onAccent, background, surface, field, text, dim, outline, error, success, warning;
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
        accent = appAccent != null ? appAccent : systemAccent(context, dark);
        onAccent = luminance(accent) > 0.45 ? 0xFF1B1B1F : Color.WHITE;
        background = dark ? 0xFF121316 : 0xFFFBFBFD;
        surface = dark ? 0xFF1F2024 : 0xFFF1F2F6;
        field = dark ? 0xFF2A2B30 : 0xFFE7E8EE;
        text = dark ? 0xFFE4E4E9 : 0xFF1B1B1F;
        dim = dark ? 0xFFB4B5BD : 0xFF5C5E66;
        outline = dark ? 0xFF3D3F46 : 0xFFD3D5DC;
        error = dark ? 0xFFFFB4AB : 0xFFBA1A1A;
        success = dark ? 0xFF7DDC8F : 0xFF146C2E;
        warning = dark ? 0xFFF5C26B : 0xFF8A5100;
    }

    static int systemAccent(Context c, boolean dark) {
        if (Build.VERSION.SDK_INT >= 31) {
            return c.getColor(dark ? android.R.color.system_accent1_200 : android.R.color.system_accent1_600);
        }
        TypedValue v = new TypedValue();
        c.getTheme().resolveAttribute(android.R.attr.colorAccent, v, true);
        return v.resourceId != 0 ? c.getColor(v.resourceId) : v.data;
    }

    static double luminance(int c) {
        return (0.299 * Color.red(c) + 0.587 * Color.green(c) + 0.114 * Color.blue(c)) / 255;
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

    /** Onde au toucher, limitée à la forme donnée. */
    Drawable ripple(Drawable shape, double radius) {
        return new RippleDrawable(ColorStateList.valueOf(alpha(text, 40)), shape, shape(Color.WHITE, radius));
    }

    ColorStateList enabled(int color) {
        return new ColorStateList(new int[][] {{-android.R.attr.state_enabled}, {}}, new int[] {alpha(color, 97), color});
    }

    /** Couleur d'un contrôle à deux états. */
    ColorStateList checkable(int on, int off) {
        return new ColorStateList(
                new int[][] {{-android.R.attr.state_enabled}, {android.R.attr.state_checked}, {}}, new int[] {alpha(off, 97), on, off});
    }

    static void style(TextView v, String style) {
        float size;
        Typeface face = Typeface.DEFAULT;
        Typeface medium = Typeface.create("sans-serif-medium", Typeface.NORMAL);
        String features = null;
        switch (style) {
            case "LargeTitle": size = 32; break;
            case "Title": size = 22; break;
            case "Heading": size = 16; face = medium; break;
            case "Strong": size = 14; face = medium; break;
            case "Caption": size = 12; break;
            case "Numeric": size = 24; features = "tnum"; break;
            case "Monospace": size = 14; face = Typeface.MONOSPACE; break;
            case "Display": size = 57; features = "tnum"; break;
            default: size = 14; break;
        }
        v.setTextSize(TypedValue.COMPLEX_UNIT_SP, size);
        v.setTypeface(face);
        v.setFontFeatureSettings(features);
    }
}

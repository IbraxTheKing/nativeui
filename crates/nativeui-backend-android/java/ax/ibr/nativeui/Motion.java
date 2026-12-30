package ax.ibr.nativeui;

import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.animation.TimeInterpolator;
import android.animation.ValueAnimator;
import android.graphics.Outline;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.view.View;
import android.view.ViewOutlineProvider;
import android.view.animation.LinearInterpolator;
import android.view.animation.PathInterpolator;

/**
 * Mouvements de Material 3 : courbes, ressorts et passages d'une page à
 * l'autre (carte qui devient page, axe partagé, fondu).
 */
final class Motion {
    /** « Emphasized » : départ vif, longue arrivée. */
    static final TimeInterpolator EMPHASIZED = new PathInterpolator(emphasized());
    static final TimeInterpolator ENTER = new PathInterpolator(0.05f, 0.7f, 0.1f, 1);
    static final TimeInterpolator STANDARD = new PathInterpolator(0.2f, 0, 0, 1);

    static final int FAST = 200, MEDIUM = 300;
    private static final int OPEN = 450, CLOSE = 350;

    private Motion() {}

    private static Path emphasized() {
        Path p = new Path();
        p.cubicTo(0.05f, 0, 0.133333f, 0.06f, 0.166666f, 0.4f);
        p.cubicTo(0.208333f, 0.82f, 0.25f, 1, 1, 1);
        return p;
    }

    /** Ressort de Material 3 Expressive, ramené à une durée fixe. */
    static final class Spring implements TimeInterpolator {
        private final double decay, wave;
        final long duration;

        Spring(double damping, double stiffness) {
            double w = Math.sqrt(stiffness);
            decay = damping * w;
            wave = w * Math.sqrt(1 - damping * damping);
            duration = Math.round(6000 / decay);
        }

        @Override
        public float getInterpolation(float f) {
            if (f >= 1) {
                return 1;
            }
            double t = f * duration / 1000;
            return (float) (1 - Math.exp(-decay * t) * (Math.cos(wave * t) + decay / wave * Math.sin(wave * t)));
        }
    }

    /** Petits éléments (coins, pastilles). */
    static final Spring SPRING = new Spring(0.6, 800);

    static float clamp(float v) {
        return Math.max(0, Math.min(1, v));
    }

    static float mix(float a, float b, float t) {
        return a + (b - a) * t;
    }

    /** D'où vient une page : l'élément touché pour l'ouvrir. */
    static final class Origin {
        final Node node;
        private final RectF at;
        final float radius;
        final int color;
        final long time;

        Origin(Node node, float radius, int color) {
            this.node = node;
            this.radius = radius;
            this.color = color;
            at = bounds(node.view);
            time = android.os.SystemClock.uptimeMillis();
        }

        private static RectF bounds(View v) {
            int[] p = new int[2];
            v.getLocationInWindow(p);
            return new RectF(p[0], p[1], p[0] + v.getWidth(), p[1] + v.getHeight());
        }

        /** Place actuelle dans {@code stack} : la page d'origine a pu défiler ou tourner. */
        RectF in(View stack) {
            RectF r = node.host.alive(node) && node.view.isAttachedToWindow() && node.view.getWidth() > 0 ? bounds(node.view) : new RectF(at);
            int[] p = new int[2];
            stack.getLocationInWindow(p);
            r.offset(-p[0], -p[1]);
            return r;
        }
    }

    /** Lancée de 0 à 1 en temps ; chaque passage applique ses propres courbes. */
    private static ValueAnimator run(long duration, ValueAnimator.AnimatorUpdateListener step, Runnable end) {
        ValueAnimator a = ValueAnimator.ofFloat(0, 1);
        a.setInterpolator(new LinearInterpolator());
        a.setDuration(duration);
        a.addUpdateListener(step);
        a.addListener(new AnimatorListenerAdapter() {
            @Override
            public void onAnimationEnd(Animator x) {
                end.run();
            }
        });
        a.start();
        // Dès maintenant : la première image ne montre pas la page à sa place finale.
        step.onAnimationUpdate(a);
        return a;
    }

    /** Remet une page dans son état normal. */
    static void reset(View v) {
        v.setTranslationX(0);
        v.setTranslationY(0);
        v.setScaleX(1);
        v.setScaleY(1);
    }

    /** Carte qui s'agrandit jusqu'à devenir la page, ou l'inverse. */
    static Animator container(Theme theme, View stack, View page, Origin origin, boolean open, Runnable end) {
        float w = Math.max(1, stack.getWidth()), h = Math.max(1, stack.getHeight());
        RectF from = origin.in(stack);
        Drawable background = page.getBackground(), foreground = page.getForeground();
        ViewOutlineProvider outline = page.getOutlineProvider();
        boolean clip = page.getClipToOutline();
        float[] shape = {h, 0};
        page.setPivotX(0);
        page.setPivotY(0);
        if (background == null) {
            page.setBackgroundColor(theme.background);
        }
        // La page part de la couleur de la carte, puis son contenu apparaît.
        ColorDrawable cover = new ColorDrawable(origin.color);
        page.setForeground(cover);
        page.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View v, Outline o) {
                o.setRoundRect(0, 0, (int) w, Math.round(shape[0]), shape[1]);
            }
        });
        page.setClipToOutline(true);
        return run(open ? OPEN : CLOSE, a -> {
            float f = a.getAnimatedFraction(), t = EMPHASIZED.getInterpolation(f);
            float p = open ? t : 1 - t;
            float left = mix(from.left, 0, p), top = mix(from.top, 0, p), width = mix(from.width(), w, p), height = mix(from.height(), h, p);
            float s = Math.max(0.01f, width / w);
            page.setScaleX(s);
            page.setScaleY(s);
            page.setTranslationX(left);
            page.setTranslationY(top);
            shape[0] = height / s;
            shape[1] = mix(origin.radius, 0, p) / s;
            page.invalidateOutline();
            cover.setAlpha(Math.round(255 * (open ? 1 - clamp((f - 0.05f) / 0.3f) : clamp(f / 0.3f))));
            page.setAlpha(open ? 1 : 1 - clamp((f - 0.7f) / 0.3f));
        }, () -> {
            reset(page);
            page.setAlpha(1);
            page.setForeground(foreground);
            page.setBackground(background);
            page.setOutlineProvider(outline);
            page.setClipToOutline(clip);
            end.run();
        });
    }

    /** Axe partagé : les deux pages glissent de 30 dp en se relayant. */
    static Animator sharedAxis(Theme theme, View old, View page, boolean forward, Runnable end) {
        float far = theme.px(30) * (forward ? 1 : -1) * (page.getLayoutDirection() == View.LAYOUT_DIRECTION_RTL ? -1 : 1);
        return run(MEDIUM, a -> {
            float f = a.getAnimatedFraction(), t = EMPHASIZED.getInterpolation(f);
            old.setTranslationX(-far * t);
            old.setAlpha(1 - clamp(f / 0.3f));
            page.setTranslationX(far * (1 - t));
            page.setAlpha(clamp((f - 0.3f) / 0.5f));
        }, end);
    }

    /** Fondu entre destinations sans lien : l'ancienne s'efface, la nouvelle grandit un peu. */
    static Animator fadeThrough(View old, View page, Runnable end) {
        page.setPivotX(page.getWidth() / 2f);
        page.setPivotY(page.getHeight() / 2f);
        return run(MEDIUM, a -> {
            float f = a.getAnimatedFraction(), t = ENTER.getInterpolation(clamp((f - 0.3f) / 0.7f));
            old.setAlpha(1 - clamp(f / 0.3f));
            page.setAlpha(clamp((f - 0.3f) / 0.5f));
            page.setScaleX(mix(0.92f, 1, t));
            page.setScaleY(mix(0.92f, 1, t));
        }, end);
    }
}

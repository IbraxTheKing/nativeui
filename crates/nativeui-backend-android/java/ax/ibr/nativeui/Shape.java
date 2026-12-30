package ax.ibr.nativeui;

import android.animation.ValueAnimator;
import android.graphics.drawable.GradientDrawable;

/**
 * Forme de Material 3 Expressive : ses coins se resserrent sous le doigt, et
 * changent en douceur quand son rôle change (choix d'un groupe de boutons).
 */
final class Shape extends GradientDrawable {
    private final boolean still;
    private final float[] now = new float[8];
    private float[] rest;
    /** Rayon pendant l'appui ; négatif : la forme ne bouge pas. */
    private final float held;
    private boolean pressed;
    private ValueAnimator motion;

    /** {@code radii} : deux par coin, en pixels, depuis le haut à gauche. */
    Shape(Theme theme, int color, float[] radii, float held) {
        still = theme.reducedMotion;
        rest = radii.clone();
        this.held = held;
        setColor(color);
        System.arraycopy(rest, 0, now, 0, 8);
        setCornerRadii(now);
    }

    void round(float[] radii) {
        rest = radii.clone();
        go();
    }

    @Override
    public boolean isStateful() {
        return true;
    }

    @Override
    protected boolean onStateChange(int[] state) {
        boolean changed = super.onStateChange(state), on = false;
        for (int s : state) {
            on |= s == android.R.attr.state_pressed;
        }
        if (on != pressed) {
            pressed = on;
            if (held >= 0) {
                go();
            }
        }
        return changed;
    }

    private void go() {
        if (motion != null) {
            motion.cancel();
            motion = null;
        }
        float[] from = now.clone(), to = rest.clone();
        for (int i = 0; pressed && held >= 0 && i < 8; i++) {
            to[i] = Math.min(rest[i], held);
        }
        if (still) {
            put(from, to, 1);
            return;
        }
        motion = ValueAnimator.ofFloat(0, 1);
        motion.setInterpolator(Motion.SPRING);
        motion.setDuration(Motion.SPRING.duration);
        motion.addUpdateListener(a -> put(from, to, (float) a.getAnimatedValue()));
        motion.start();
    }

    private void put(float[] from, float[] to, float t) {
        for (int i = 0; i < 8; i++) {
            now[i] = Math.max(0, Motion.mix(from[i], to[i], t));
        }
        setCornerRadii(now);
        invalidateSelf();
    }
}

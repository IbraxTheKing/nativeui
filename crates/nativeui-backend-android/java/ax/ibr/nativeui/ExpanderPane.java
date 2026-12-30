package ax.ibr.nativeui;

import android.content.Context;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.View;
import android.widget.ImageView;
import android.widget.TextView;

/** Section repliable. */
final class ExpanderPane extends BoxPane implements Node.NodeView {
    interface Toggle {
        void toggled(boolean open);
    }

    final LayerPane holder;
    private final Theme theme;
    private final TextView title, subtitle;
    private final ImageView arrow;
    private boolean open;

    ExpanderPane(Context c, Theme theme, Toggle toggle) {
        super(c, false);
        this.theme = theme;
        setBackground(theme.shape(theme.surface, 12));
        BoxPane header = new BoxPane(c, true);
        header.spacing = theme.px(12);
        header.setPadding(theme.px(16), theme.px(12), theme.px(12), theme.px(12));
        BoxPane texts = new BoxPane(c, false);
        title = new TextView(c);
        title.setTextColor(theme.enabled(theme.text));
        Theme.style(title, "Heading");
        subtitle = new TextView(c);
        subtitle.setTextColor(theme.enabled(theme.dim));
        Theme.style(subtitle, "Body");
        subtitle.setVisibility(GONE);
        texts.addView(title, new Lp());
        texts.addView(subtitle, new Lp());
        header.addView(texts, new Lp().expand(true, false).align("Fill", "Center"));
        arrow = new ImageView(c);
        header.addView(arrow, new Lp().align("Center", "Center"));
        header.setBackground(theme.ripple(null, 12));
        addView(header, new Lp());
        holder = new LayerPane(c);
        holder.setPadding(theme.px(16), 0, theme.px(16), theme.px(16));
        addView(holder, new Lp());
        header.setOnClickListener(v -> {
            show(!open);
            toggle.toggled(open);
        });
        header.setAccessibilityDelegate(new AccessibilityDelegate() {
            @Override
            public void onInitializeAccessibilityNodeInfo(View v, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(v, info);
                info.addAction(open ? AccessibilityNodeInfo.AccessibilityAction.ACTION_COLLAPSE : AccessibilityNodeInfo.AccessibilityAction.ACTION_EXPAND);
            }

            @Override
            public boolean performAccessibilityAction(View v, int action, android.os.Bundle args) {
                if (action == AccessibilityNodeInfo.ACTION_COLLAPSE || action == AccessibilityNodeInfo.ACTION_EXPAND) {
                    return v.performClick();
                }
                return super.performAccessibilityAction(v, action, args);
            }
        });
        show(false);
    }

    private void show(boolean open) {
        this.open = open;
        holder.setVisibility(open ? VISIBLE : GONE);
        arrow.setImageDrawable(IconDrawable.of(theme, open ? "chevron-up" : "chevron-down", 18, theme.dim));
    }

    @Override
    public boolean set(String prop, Object v) {
        switch (prop) {
            case "Title": title.setText((String) v); return true;
            case "Subtitle":
                subtitle.setText((String) v);
                subtitle.setVisibility(v.equals("") ? GONE : VISIBLE);
                return true;
            case "Expanded": show((Boolean) v); return true;
            default: return false;
        }
    }
}

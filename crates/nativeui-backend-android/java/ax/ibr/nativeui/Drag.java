package ax.ibr.nativeui;

import android.content.ClipData;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.view.DragEvent;
import android.view.View;
import android.view.ViewConfiguration;
import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;

/** Fichiers glissés vers une autre application, ou déposés par elle. */
final class Drag implements View.OnDragListener {
    private final Node node;
    private final View view;
    private final Theme theme;
    /** Fichiers à emporter ; vide : rien. */
    private List<File> files = new ArrayList<>();
    boolean accepts;
    private GradientDrawable ring;
    /** Départ du glissement en cours, parti de ce widget. */
    private float[] start;
    private Integer startRow;
    private boolean moved;

    Drag(Node node, View view, Theme theme) {
        this.node = node;
        this.view = view;
        this.theme = theme;
        view.setOnDragListener(this);
    }

    void setFiles(JSONArray paths) {
        files = new ArrayList<>();
        for (int i = 0; i < paths.length(); i++) {
            files.add(new File(paths.optString(i)));
        }
    }

    boolean carries() {
        return !files.isEmpty();
    }

    /** Après un appui long : vrai si le glissement commence. */
    boolean begin(float x, float y, Integer row, View shadow) {
        String authority = SharedFiles.authority(theme.context);
        if (files.isEmpty() || authority == null) {
            return false;
        }
        ClipData clip = null;
        try {
            clip = node.host.services.clip("", files, authority);
        } catch (IOException e) {
            android.util.Log.e("NativeUI", "glisser : " + e.getMessage());
            return false;
        }
        start = new float[] {x, y};
        startRow = row;
        moved = false;
        if (!view.startDragAndDrop(clip, new View.DragShadowBuilder(shadow), node, View.DRAG_FLAG_GLOBAL | View.DRAG_FLAG_GLOBAL_URI_READ)) {
            start = null;
            return false;
        }
        return true;
    }

    @Override
    public boolean onDrag(View v, DragEvent e) {
        boolean own = start != null;
        switch (e.getAction()) {
            case DragEvent.ACTION_DRAG_STARTED:
                return own || accepts;
            case DragEvent.ACTION_DRAG_ENTERED:
                highlight(!own);
                return true;
            case DragEvent.ACTION_DRAG_LOCATION:
                if (own) {
                    float slop = ViewConfiguration.get(v.getContext()).getScaledTouchSlop();
                    moved |= Math.hypot(e.getX() - start[0], e.getY() - start[1]) > slop;
                }
                return true;
            case DragEvent.ACTION_DRAG_EXITED:
                moved = true;
                highlight(false);
                return true;
            case DragEvent.ACTION_DROP:
                highlight(false);
                // Reposés d'où ils viennent : rien à recevoir.
                return !own && accepts && drop(e);
            case DragEvent.ACTION_DRAG_ENDED:
                highlight(false);
                if (own) {
                    float[] at = start;
                    start = null;
                    // Un appui long sans bouger demande le menu, comme sans fichiers.
                    if (!moved && !e.getResult() && node.hasContextMenu()) {
                        node.contextMenu(at[0], at[1], startRow);
                    }
                }
                return true;
            default:
                return false;
        }
    }

    private boolean drop(DragEvent e) {
        List<Uri> uris = new ArrayList<>();
        ClipData clip = e.getClipData();
        for (int i = 0; clip != null && i < clip.getItemCount(); i++) {
            Uri u = clip.getItemAt(i).getUri();
            if (u != null) {
                uris.add(u);
            }
        }
        if (uris.isEmpty()) {
            return false;
        }
        Integer row = null;
        if (view instanceof ListBox) {
            int at = ((ListBox) view).pointToPosition((int) e.getX(), (int) e.getY());
            row = at < 0 ? null : at;
        }
        Integer target = row;
        // Un glissement d'une autre application n'a pas d'état local.
        node.host.services.receive(e, uris, e.getLocalState() != null, paths -> {
            if (paths.length() > 0 && node.host.alive(node)) {
                node.emit("FilesDropped", target, paths);
            }
        });
        return true;
    }

    /** Contour d'accent tant qu'un dépôt est possible ici. */
    private void highlight(boolean on) {
        if (ring != null) {
            view.getOverlay().remove(ring);
            ring = null;
        }
        if (on && accepts) {
            ring = new GradientDrawable();
            ring.setStroke(theme.px(2), theme.accent);
            ring.setCornerRadius(theme.px(8));
            // L'habillage suit le défilement de la vue.
            ring.setBounds(view.getScrollX(), view.getScrollY(), view.getScrollX() + view.getWidth(), view.getScrollY() + view.getHeight());
            view.getOverlay().add(ring);
        }
    }
}

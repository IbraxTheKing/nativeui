/* La plus petite application : une fenêtre, un bouton, un compteur. */

#include <nativeui.h>
#include <stdio.h>

static int clicks;

static void clicked(const NuiEvent *event, void *label) {
    char text[64];
    (void)event;
    snprintf(text, sizeof text, "Bouton pressé %d fois", ++clicks);
    nui_label_set_text(label, text);
}

int main(void) {
    NuiApplication *app = nui_application_create("org.exemple.bonjour");
    if (!app) {
        fprintf(stderr, "NativeUI : %s\n", nui_last_error_message());
        return 1;
    }

    NuiLabel *title = nui_label_create("Bonjour depuis le C !");
    nui_label_set_style(title, NUI_TEXT_TITLE);
    NuiLabel *count = nui_label_create("Le bouton attend.");
    NuiButton *button = nui_button_create("Appuyer");
    nui_button_set_style(button, NUI_BUTTON_ACCENT);
    nui_object_connect(NUI_OBJECT(button), NUI_EVENT_CLICKED, clicked, count, NULL);

    NuiLayout *column = nui_layout_create(NUI_VERTICAL);
    nui_layout_set_spacing(column, 12);
    nui_widget_set_margins(NUI_WIDGET(column), 24, 24, 24, 24);
    nui_layout_add(column, NUI_WIDGET(title));
    nui_layout_add(column, NUI_WIDGET(count));
    nui_layout_add(column, NUI_WIDGET(button));

    NuiWindow *window = nui_window_create("Bonjour");
    nui_window_resize(window, 420, 240);
    nui_window_set_child(window, NUI_WIDGET(column));
    nui_window_show(window);

    /* Rend la main quand la fenêtre se ferme. */
    nui_application_run(app);
    nui_object_destroy(NUI_OBJECT(app));
    return 0;
}

/* Une application lancée par le système, sous Android et iOS : ce qui change
 * par rapport à un ordinateur, vérifié par elle-même. Le résultat s'affiche,
 * et « NATIVEUI_SORTIE=0 » part sur la sortie standard s'il est bon.
 *
 * Android : essais/lancer.sh ; iOS : la CI, dans le simulateur. */
#include <nativeui.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Rien de tout cela n'est sur la pile : la fonction finit avant l'application. */
static NuiApplication *app;
static NuiWindow *window;
static NuiLabel *label;
static NuiButton *button;
static int launches, posted, ticks, clicks, failures;
static pthread_t worker;

static void check(int ok, const char *what) {
    if (ok) return;
    failures++;
    printf("ÉCHEC : %s (%s)\n", what, nui_last_error_message());
}
#define CHECK(x) check((x), #x)
#define OK(x) check((x) == NUI_OK, #x)

static int running(void) {
    NuiBool on = 0;
    OK(nui_application_is_running(app, &on));
    return on;
}

static void on_post(const NuiEvent *e, void *data) {
    (void)e;
    CHECK(data == &posted && nui_is_ui_thread());
    posted++;
}

static void *work(void *data) {
    CHECK(!nui_is_ui_thread());
    OK(nui_application_post(on_post, data, NULL));
    return NULL;
}

static void on_click(const NuiEvent *e, void *data) {
    (void)e;
    (void)data;
    clicks++;
}

static void conclude(void) {
    char text[64];
    CHECK(posted == 1);
    CHECK(clicks == 1);
    CHECK(running());
    CHECK(nui_application_run(app) == NUI_ERROR_INVALID_STATE);
    NuiRect r = {0, 0, 0, 0};
    OK(nui_widget_bounds(NUI_WIDGET(label), &r));
    CHECK(r.height > 0);
    if (failures) snprintf(text, sizeof text, "%d défauts", failures);
    else snprintf(text, sizeof text, "Conforme, lancement %d", launches);
    OK(nui_label_set_text(label, text));
    printf("%s\nNATIVEUI_SORTIE=%d\n", text, failures != 0);
    fflush(stdout);
#ifdef __APPLE__
    /* Le simulateur attend la fin du programme. */
    exit(failures != 0);
#endif
}

static void on_tick(const NuiEvent *e, void *data) {
    (void)data;
    if (++ticks == 1) {
        pthread_create(&worker, NULL, work, &posted);
        pthread_detach(worker);
        OK(nui_test_click(NUI_WIDGET(button)));
    } else if (posted && ticks > 5) {
        OK(nui_timer_stop((NuiTimer *)e->source));
        conclude();
    } else if (ticks > 100) {
        OK(nui_timer_stop((NuiTimer *)e->source));
        conclude();
    }
}

static void on_closing(const NuiEvent *e, void *data) {
    (void)e;
    (void)data;
    /* Les widgets existent encore. */
    CHECK(nui_object_is_alive(NUI_OBJECT(label)));
}

static void start(void *data) {
    CHECK(data == NULL);
    launches++;
    posted = ticks = clicks = 0;
    CHECK(!nui_object_is_alive(NUI_OBJECT(label)));
    app = nui_application_create("ax.ibr.nativeui.mobile");
    CHECK(app != NULL);
    if (!app) return;
    CHECK(!running());
    CHECK(nui_object_connect(NUI_OBJECT(app), NUI_EVENT_CLOSING, on_closing, NULL, NULL) != NULL);

    window = nui_window_create("Interface C");
    label = nui_label_create("…");
    button = nui_button_create("Appuyer");
    CHECK(nui_object_connect(NUI_OBJECT(button), NUI_EVENT_CLICKED, on_click, NULL, NULL) != NULL);
    NuiLayout *column = nui_layout_create(NUI_VERTICAL);
    OK(nui_layout_add(column, NUI_WIDGET(label)));
    OK(nui_layout_add(column, NUI_WIDGET(button)));
    OK(nui_window_set_child(window, NUI_WIDGET(column)));
    OK(nui_window_show(window));

    NuiTimer *timer = nui_timer_create(50);
    CHECK(nui_object_connect(NUI_OBJECT(timer), NUI_EVENT_TIMEOUT, on_tick, NULL, NULL) != NULL);
    OK(nui_timer_start(timer));
    OK(nui_application_run(app));
    /* Le système tient la boucle : elle vient à peine de commencer, et la fin
     * habituelle d'un programme n'arrête rien. */
    CHECK(running());
    CHECK(ticks == 0);
    OK(nui_object_destroy(NUI_OBJECT(app)));
    CHECK(nui_object_is_alive(NUI_OBJECT(window)));
}

NUI_MAIN(start);

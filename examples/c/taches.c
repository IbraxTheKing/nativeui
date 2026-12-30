/*
 * Une application complète : des pages, une liste, un dialogue, une commande
 * au clavier, et un calcul dans un autre thread qui rend compte à l'interface.
 *
 * Lancer avec NATIVEUI_STRICT=1 pour voir toute erreur d'appel.
 */

#include <nativeui.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#define THREAD_FN static DWORD WINAPI
typedef HANDLE Thread;
static int thread_start(Thread *t, LPTHREAD_START_ROUTINE f, void *arg) { return (*t = CreateThread(NULL, 0, f, arg, 0, NULL)) != NULL; }
static void thread_join(Thread t) { WaitForSingleObject(t, INFINITE); CloseHandle(t); }
static void pause_ms(int ms) { Sleep(ms); }
#else
#include <pthread.h>
#include <sys/select.h>
#define THREAD_FN static void *
typedef pthread_t Thread;
static int thread_start(Thread *t, void *(*f)(void *), void *arg) { return pthread_create(t, NULL, f, arg) == 0; }
static void thread_join(Thread t) { pthread_join(t, NULL); }
static void pause_ms(int ms) { struct timeval t = {0, ms * 1000}; select(0, NULL, NULL, NULL, &t); }
#endif

typedef struct {
    NuiApplication *application;
    NuiWindow *window;
    NuiLineEdit *entry;
    NuiList *list;
    NuiProgressBar *progress;
    NuiButton *start;
    Thread worker;
    int working;
} App;

/* ── Liste ── */

static void add_task(const NuiEvent *event, void *data) {
    App *app = data;
    char *text = nui_line_edit_text(app->entry);
    size_t count = 0;
    (void)event;
    if (text && *text) {
        nui_list_count(app->list, &count);
        nui_list_insert(app->list, count, text, "Ajoutée à l'instant", "check");
        nui_line_edit_set_text(app->entry, "");
    }
    /* Une chaîne rendue par NativeUI se libère toujours ainsi. */
    nui_string_free(text);
    nui_widget_focus(NUI_WIDGET(app->entry));
}

static void clear_answered(const NuiEvent *event, void *data) {
    App *app = data;
    /* Le numéro du bouton, ou NUI_NO_INDEX si le dialogue est refermé. */
    if (event->index != 0) return;
    nui_list_set_titles(app->list, NULL, 0);
    nui_window_toast(app->window, "Liste vidée", NUI_TONE_SUCCESS);
}

static void action(const NuiEvent *event, void *data) {
    static const char *const labels[] = {"Vider", "Annuler"};
    static const NuiButtonRole roles[] = {NUI_ROLE_DESTRUCTIVE, NUI_ROLE_CANCEL};
    App *app = data;
    if (strcmp(event->text, "clear") == 0) {
        nui_show_message(NUI_WIDGET(app->window), NUI_DIALOG_QUESTION, "Vider la liste ?", "Toutes les tâches seront retirées.", labels, roles, 2,
                         clear_answered, app, NULL);
    }
}

/* ── Calcul dans un autre thread ── */

typedef struct {
    App *app;
    double value;
} Step;

/* Dans le thread de l'interface. */
static void stepped(const NuiEvent *event, void *data) {
    Step *step = data;
    App *app = step->app;
    (void)event;
    nui_progress_bar_set_value(app->progress, step->value);
    if (step->value >= 1) {
        thread_join(app->worker);
        app->working = 0;
        nui_widget_set_enabled(NUI_WIDGET(app->start), 1);
        nui_window_toast(app->window, "Calcul terminé", NUI_TONE_SUCCESS);
    }
}

THREAD_FN compute(void *data) {
    for (int i = 1; i <= 20; i++) {
        Step *step = malloc(sizeof *step);
        if (!step) abort();
        pause_ms(60);
        step->app = data;
        step->value = i / 20.0;
        /* Seul chemin vers l'interface. `free` est appelée dans tous les cas,
         * même si l'application s'est fermée entre-temps. */
        nui_application_post(stepped, step, free);
    }
    return 0;
}

static void start(const NuiEvent *event, void *data) {
    App *app = data;
    (void)event;
    nui_widget_set_enabled(NUI_WIDGET(app->start), 0);
    app->working = thread_start(&app->worker, compute, app);
}

/* ── Pages ── */

static NuiWidget *tasks_page(App *app) {
    static const char *const examples[] = {"Lire la documentation", "Écrire une application"};
    NuiLayout *page = nui_layout_create(NUI_VERTICAL), *row = nui_layout_create(NUI_HORIZONTAL);
    NuiButton *add = nui_button_create("Ajouter");

    app->entry = nui_line_edit_create(NUI_LINE_EDIT_TEXT);
    nui_line_edit_set_placeholder(app->entry, "Nouvelle tâche");
    nui_widget_set_expand(NUI_WIDGET(app->entry), 1, 0);
    nui_object_connect(NUI_OBJECT(app->entry), NUI_EVENT_ACTIVATED, add_task, app, NULL);
    nui_object_connect(NUI_OBJECT(add), NUI_EVENT_CLICKED, add_task, app, NULL);
    nui_layout_set_spacing(row, 8);
    nui_layout_add(row, NUI_WIDGET(app->entry));
    nui_layout_add(row, NUI_WIDGET(add));

    app->list = nui_list_create();
    nui_list_set_titles(app->list, examples, 2);
    nui_widget_set_accessible_name(NUI_WIDGET(app->list), "Tâches");
    nui_widget_set_expand(NUI_WIDGET(app->list), 1, 1);

    nui_layout_set_spacing(page, 12);
    nui_widget_set_margins(NUI_WIDGET(page), 18, 18, 18, 18);
    nui_layout_add(page, NUI_WIDGET(row));
    nui_layout_add(page, NUI_WIDGET(app->list));
    return NUI_WIDGET(page);
}

static NuiWidget *work_page(App *app) {
    NuiLayout *page = nui_layout_create(NUI_VERTICAL);
    NuiLabel *text = nui_label_create("Le calcul tourne dans un autre thread : la fenêtre reste vive.");
    nui_label_set_wrap(text, 1);
    app->progress = nui_progress_bar_create();
    app->start = nui_button_create("Lancer le calcul");
    nui_button_set_style(app->start, NUI_BUTTON_ACCENT);
    nui_object_connect(NUI_OBJECT(app->start), NUI_EVENT_CLICKED, start, app, NULL);
    nui_layout_set_spacing(page, 12);
    nui_widget_set_margins(NUI_WIDGET(page), 18, 18, 18, 18);
    nui_layout_add(page, NUI_WIDGET(text));
    nui_layout_add(page, NUI_WIDGET(app->progress));
    nui_layout_add(page, NUI_WIDGET(app->start));
    return NUI_WIDGET(page);
}

int main(void) {
    App app = {0};
    app.application = nui_application_create("org.exemple.taches");
    if (!app.application) {
        fprintf(stderr, "NativeUI : %s\n", nui_last_error_message());
        return 1;
    }
    app.window = nui_window_create("Tâches");
    nui_window_resize(app.window, 760, 480);
    nui_window_add_page(app.window, "tasks", "Tâches", "check", tasks_page(&app));
    nui_window_add_page(app.window, "work", "Calcul", "clock", work_page(&app));
    nui_window_add_action(app.window, "clear", "Vider", "delete", 0);
    nui_object_connect(NUI_OBJECT(app.window), NUI_EVENT_ACTION, action, &app, NULL);
    nui_window_show(app.window);

    nui_application_run(app.application);
    /* Après la fin de la boucle, plus aucun rappel n'arrive : on attend le
     * calcul en cours, puis on libère. */
    if (app.working) thread_join(app.worker);
    nui_object_destroy(NUI_OBJECT(app.application));
    return 0;
}

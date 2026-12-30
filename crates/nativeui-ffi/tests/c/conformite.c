/*
 * Conformité de l'interface C : les scénarios de docs/ffi/conformite.md.
 *
 *   conformite            application sans affichage
 *   conformite natif      interface réelle du système
 *
 * Chaque langage rejoue les mêmes scénarios, sous les mêmes noms. C99, sans
 * autre dépendance que nativeui.h et les threads du système.
 */

#include "nativeui.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
typedef HANDLE Thread;
#define THREAD_FN DWORD WINAPI
#define THREAD_END return 0
static Thread thread_start(LPTHREAD_START_ROUTINE f, void *arg) { return CreateThread(NULL, 0, f, arg, 0, NULL); }
static void thread_join(Thread t) { WaitForSingleObject(t, INFINITE); CloseHandle(t); }
#else
#include <pthread.h>
typedef pthread_t Thread;
#define THREAD_FN void *
#define THREAD_END return NULL
static Thread thread_start(void *(*f)(void *), void *arg) { pthread_t t; if (pthread_create(&t, NULL, f, arg)) abort(); return t; }
static void thread_join(Thread t) { pthread_join(t, NULL); }
#endif

static int failures;
static int native;
static const char *scenario = "";

#define CHECK(condition) verify((condition) != 0, #condition, __LINE__)
#define OK(call) verify_status((call), NUI_OK, #call, __LINE__)
#define FAILS(call, code) verify_status((call), (code), #call, __LINE__)

static void verify(int ok, const char *what, int line) {
    if (!ok) {
        failures++;
        printf("  ÉCHEC %s:%d : %s\n", scenario, line, what);
    }
}

static void verify_status(NuiStatus got, NuiStatus expected, const char *what, int line) {
    if (got != expected) {
        failures++;
        printf("  ÉCHEC %s:%d : %s : %d au lieu de %d (%s)\n", scenario, line, what, (int)got, (int)expected, nui_last_error_message());
    }
}

/* Compare puis libère une chaîne rendue par NativeUI. */
static int equals(char *owned, const char *expected) {
    int same = owned && strcmp(owned, expected) == 0;
    if (!same) printf("  reçu : \"%s\"\n", owned ? owned : "(NULL)");
    nui_string_free(owned);
    return same;
}

/* Ce qu'a reçu un rappel. */
typedef struct {
    int calls, destroyed;
    NuiEventType kind;
    NuiObject *source;
    char text[256];
    int64_t index;
    double value;
    int checked;
    int year, month, day;
    size_t path_count;
    char path[256];
    /* Ce que le rappel doit faire. */
    NuiObject *destroy;
    NuiConnection *disconnect;
    NuiApplication *quit;
} Log;

static void record(const NuiEvent *e, void *data) {
    Log *l = data;
    l->calls++;
    l->kind = e->kind;
    l->source = e->source;
    snprintf(l->text, sizeof l->text, "%s", e->text ? e->text : "(NULL)");
    l->index = e->index;
    l->value = e->value;
    l->checked = e->checked;
    l->year = e->year;
    l->month = e->month;
    l->day = e->day;
    l->path_count = e->path_count;
    if (e->path_count) snprintf(l->path, sizeof l->path, "%s", e->paths[e->path_count - 1]);
    CHECK(e->struct_size == sizeof(NuiEvent));
    CHECK(nui_is_ui_thread());
    if (l->disconnect) { NuiConnection *c = l->disconnect; l->disconnect = NULL; OK(nui_connection_disconnect(c)); }
    if (l->destroy) { NuiObject *o = l->destroy; l->destroy = NULL; OK(nui_object_destroy(o)); }
    if (l->quit) OK(nui_application_quit(l->quit));
}

static void forget(void *data) { ((Log *)data)->destroyed++; }

static NuiConnection *watch(void *object, NuiEventType kind, Log *log) {
    NuiConnection *c = nui_object_connect(NUI_OBJECT(object), kind, record, log, forget);
    if (!c) { failures++; printf("  ÉCHEC %s : abonnement à %d : %s\n", scenario, (int)kind, nui_last_error_message()); }
    return c;
}

static void quit_now(const NuiEvent *e, void *app) { (void)e; OK(nui_application_quit(app)); }

/* Laisse tourner la boucle un instant : tout ce qui est en file s'exécute. */
static void settle(NuiApplication *app) {
    NuiTimer *t = nui_timer_create(50);
    CHECK(nui_object_connect(NUI_OBJECT(t), NUI_EVENT_TIMEOUT, quit_now, app, NULL) != NULL);
    OK(nui_timer_start(t));
    OK(nui_application_run(app));
    OK(nui_object_destroy(NUI_OBJECT(t)));
}

/* ── Scénarios ── */

/* Versions et appels sans application : hors du tableau, avant toute création. */
static void before_application(void) {
    scenario = "sans-application";
    CHECK(nui_abi_version() == ((uint32_t)NUI_ABI_VERSION_MAJOR << 16 | NUI_ABI_VERSION_MINOR));
    CHECK(strlen(nui_version()) >= 5);
    CHECK(!nui_is_ui_thread());
    CHECK(nui_window_create("x") == NULL);
    CHECK(nui_last_error() == NUI_ERROR_NOT_INITIALIZED);
    CHECK(nui_label_create("x") == NULL);
    CHECK(nui_last_error() == NUI_ERROR_NOT_INITIALIZED);
    Log log = {0};
    FAILS(nui_application_post(record, &log, forget), NUI_ERROR_NOT_INITIALIZED);
    CHECK(log.calls == 0 && log.destroyed == 1);
    CHECK(!nui_object_is_alive((NuiObject *)(size_t)1234));
    nui_string_free(NULL);
}

static void windows(NuiApplication *app) {
    NuiWindow *w = nui_window_create("Fenêtre");
    CHECK(w != NULL);
    Log gone = {0}, child_gone = {0};
    NuiLabel *label = nui_label_create("contenu");
    watch(w, NUI_EVENT_DESTROYED, &gone);
    watch(label, NUI_EVENT_DESTROYED, &child_gone);
    OK(nui_window_resize(w, 480, 320));
    FAILS(nui_window_resize(w, 0, 320), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_window_set_child(w, NUI_WIDGET(label)));
    OK(nui_window_show(w));
    settle(app);
    CHECK(nui_object_is_alive(NUI_OBJECT(w)));
    /* Fermer détruit la fenêtre et son contenu. */
    OK(nui_window_close(w));
    CHECK(gone.calls == 1 && gone.destroyed == 1 && gone.source == NUI_OBJECT(w));
    CHECK(child_gone.calls == 1 && child_gone.destroyed == 1);
    FAILS(nui_window_set_title(w, "x"), NUI_ERROR_INVALID_HANDLE);
    FAILS(nui_label_set_text(label, "x"), NUI_ERROR_INVALID_HANDLE);
}

static void closing(NuiApplication *app) {
    NuiWindow *w = nui_window_create("Fermeture");
    Log ask = {0};
    watch(w, NUI_EVENT_CLOSE_REQUESTED, &ask);
    OK(nui_window_set_confirm_close(w, 1));
    OK(nui_test_close(NUI_WIDGET(w)));
    CHECK(ask.calls == 1 && nui_object_is_alive(NUI_OBJECT(w)));
    OK(nui_window_set_confirm_close(w, 0));
    OK(nui_test_close(NUI_WIDGET(w)));
    CHECK(ask.calls == 2 && ask.destroyed == 1 && !nui_object_is_alive(NUI_OBJECT(w)));
    /* La dernière fenêtre fermée arrête la boucle. */
    OK(nui_application_set_quit_on_last_window(app, 1));
    w = nui_window_create("Dernière");
    OK(nui_window_show(w));
    NuiTimer *t = nui_timer_create(20);
    Log beat = {0};
    beat.destroy = NUI_OBJECT(w);
    watch(t, NUI_EVENT_TIMEOUT, &beat);
    OK(nui_timer_start(t));
    OK(nui_application_run(app));
    CHECK(beat.calls >= 1);
    OK(nui_object_destroy(NUI_OBJECT(t)));
    CHECK(beat.destroyed == 1);
    OK(nui_application_set_quit_on_last_window(app, 0));
}

static void widgets(NuiApplication *app) {
    (void)app;
    const char *items[] = {"un", "deux", "trois"};
    NuiLabel *label = nui_label_create("a");
    OK(nui_label_set_text(label, "héhé 🎉"));
    CHECK(equals(nui_label_text(label), "héhé 🎉"));
    OK(nui_label_set_style(label, NUI_TEXT_TITLE));
    OK(nui_label_set_tone(label, NUI_TONE_DIM));
    FAILS(nui_label_set_tone(label, 99), NUI_ERROR_INVALID_ARGUMENT);

    NuiButton *button = nui_button_create("Enregistrer");
    OK(nui_button_set_icon(button, "save"));
    FAILS(nui_button_set_icon(button, "icône-inconnue"), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_button_set_style(button, NUI_BUTTON_ACCENT));

    NuiLineEdit *line = nui_line_edit_create(NUI_LINE_EDIT_TEXT);
    OK(nui_line_edit_set_text(line, "abc"));
    CHECK(equals(nui_line_edit_text(line), "abc"));
    CHECK(nui_line_edit_create(42) == NULL && nui_last_error() == NUI_ERROR_INVALID_ARGUMENT);

    NuiCheckBox *check = nui_check_box_create("Option", 1);
    NuiBool on = 0;
    OK(nui_check_box_is_checked(check, &on));
    CHECK(on == 1);
    OK(nui_check_box_set_checked(check, 0));
    OK(nui_check_box_is_checked(check, &on));
    CHECK(on == 0);

    double value = -1;
    NuiSlider *slider = nui_slider_create(0, 10, 1);
    OK(nui_slider_set_value(slider, 4));
    OK(nui_slider_value(slider, &value));
    CHECK(value == 4);
    CHECK(nui_slider_create(10, 0, 1) == NULL);

    int64_t index = 0;
    NuiChoice *choice = nui_choice_create(NUI_CHOICE_COMBO, items, 3);
    OK(nui_choice_current(choice, &index));
    CHECK(index == NUI_NO_INDEX);
    OK(nui_choice_set_current(choice, 2));
    FAILS(nui_choice_set_current(choice, 3), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(nui_choice_set_current(choice, -2), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_choice_current(choice, &index));
    CHECK(index == 2);

    size_t count = 0;
    NuiList *list = nui_list_create();
    OK(nui_list_set_titles(list, items, 3));
    OK(nui_list_insert(list, 1, "un et demi", "sous-titre", "folder"));
    OK(nui_list_remove(list, 0, 1));
    OK(nui_list_count(list, &count));
    CHECK(count == 3);
    FAILS(nui_list_remove(list, 2, 2), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(nui_list_remove(list, 1, (size_t)-1), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_list_set_current(list, 2));
    OK(nui_list_set_current(list, NUI_NO_INDEX));

    int y = 1, m = 1, d = 1;
    NuiDatePicker *date = nui_date_picker_create();
    OK(nui_date_picker_set_date(date, 2028, 2, 29));
    FAILS(nui_date_picker_set_date(date, 2027, 2, 29), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_date_picker_date(date, &y, &m, &d));
    CHECK(y == 2028 && m == 2 && d == 29);
    OK(nui_date_picker_set_date(date, 0, 0, 0));
    OK(nui_date_picker_date(date, &y, &m, &d));
    CHECK(y == 0 && m == 0 && d == 0);

    const uint8_t pixels[8] = {255, 0, 0, 255, 0, 255, 0, 255};
    NuiImage *image = nui_image_create();
    OK(nui_image_set_rgba(image, 2, 1, pixels, sizeof pixels));
    FAILS(nui_image_set_rgba(image, 2, 2, pixels, sizeof pixels), NUI_ERROR_INVALID_ARGUMENT);

    NuiWidget *w = NUI_WIDGET(label);
    const NuiColor red = {200, 0, 0, 255};
    OK(nui_widget_set_foreground(w, &red));
    OK(nui_widget_set_foreground(w, NULL));
    OK(nui_widget_set_margins(w, 1, 2, 3, 4));
    OK(nui_widget_set_expand(w, 1, 0));
    OK(nui_widget_set_align(w, NUI_ALIGN_CENTER, NUI_ALIGN_START));
    OK(nui_widget_set_style(w, "margin: 4"));
    FAILS(nui_widget_set_style(w, "margin 4 {"), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_widget_set_accessible_name(w, "Titre"));
    OK(nui_application_set_style_sheet(app, "essai", "label { margin: 2; }"));
    OK(nui_application_remove_style_sheet(app, "essai"));

    void *all[] = {label, button, line, check, slider, choice, list, date, image};
    for (size_t i = 0; i < sizeof all / sizeof *all; i++) {
        OK(nui_object_destroy(all[i]));
        CHECK(!nui_object_is_alive(all[i]));
    }
}

static void events(NuiApplication *app) {
    (void)app;
    const char *items[] = {"a", "b"};
    Log log = {0};
    NuiButton *button = nui_button_create("Clic");
    watch(button, NUI_EVENT_CLICKED, &log);
    OK(nui_test_click(NUI_WIDGET(button)));
    OK(nui_test_click(NUI_WIDGET(button)));
    CHECK(log.calls == 2 && log.kind == NUI_EVENT_CLICKED && log.source == NUI_OBJECT(button));
    CHECK(log.index == NUI_NO_INDEX && strcmp(log.text, "(NULL)") == 0);

    Log text = {0}, enter = {0}, toggle = {0}, value = {0}, select = {0}, card = {0};
    NuiLineEdit *line = nui_line_edit_create(NUI_LINE_EDIT_TEXT);
    watch(line, NUI_EVENT_TEXT_CHANGED, &text);
    watch(line, NUI_EVENT_ACTIVATED, &enter);
    OK(nui_line_edit_set_text(line, "programme"));
    CHECK(text.calls == 0);
    OK(nui_test_type(NUI_WIDGET(line), "été"));
    OK(nui_test_activate(NUI_WIDGET(line)));
    CHECK(text.calls == 1 && strcmp(text.text, "été") == 0 && enter.calls == 1);
    CHECK(equals(nui_line_edit_text(line), "été"));

    NuiSwitch *sw = nui_switch_create(0);
    watch(sw, NUI_EVENT_TOGGLED, &toggle);
    OK(nui_test_toggle(NUI_WIDGET(sw), 1));
    CHECK(toggle.calls == 1 && toggle.checked == 1);

    NuiNumberField *field = nui_number_field_create(0, 5, 0.5);
    watch(field, NUI_EVENT_VALUE_CHANGED, &value);
    OK(nui_test_set_value(NUI_WIDGET(field), 2.5));
    CHECK(value.calls == 1 && value.value == 2.5);

    NuiChoice *choice = nui_choice_create(NUI_CHOICE_SEGMENTED, items, 2);
    watch(choice, NUI_EVENT_SELECTION_CHANGED, &select);
    OK(nui_test_select(NUI_WIDGET(choice), 1));
    CHECK(select.calls == 1 && select.index == 1);

    NuiCard *clickable = nui_card_create();
    watch(clickable, NUI_EVENT_CLICKED, &card);
    OK(nui_test_click(NUI_WIDGET(clickable)));
    CHECK(card.calls == 1);

    /* Un objet n'émet pas n'importe quoi, et les données sont rendues. */
    Log bad = {0};
    CHECK(nui_object_connect(NUI_OBJECT(button), NUI_EVENT_RESIZED, record, &bad, forget) == NULL);
    CHECK(nui_last_error() == NUI_ERROR_INVALID_ARGUMENT && bad.destroyed == 1);
    CHECK(nui_object_connect(NUI_OBJECT(button), NUI_EVENT_CLICKED, NULL, &bad, forget) == NULL);
    CHECK(nui_last_error() == NUI_ERROR_NULL_ARGUMENT && bad.destroyed == 2 && bad.calls == 0);

    void *all[] = {button, line, sw, field, choice, clickable};
    for (size_t i = 0; i < sizeof all / sizeof *all; i++) OK(nui_object_destroy(all[i]));
    CHECK(log.destroyed == 1 && text.destroyed == 1 && enter.destroyed == 1 && toggle.destroyed == 1);
    CHECK(value.destroyed == 1 && select.destroyed == 1 && card.destroyed == 1);
}

static void actions(NuiApplication *app) {
    (void)app;
    NuiWindow *w = nui_window_create("Commandes");
    Log log = {0}, page = {0};
    watch(w, NUI_EVENT_ACTION, &log);
    watch(w, NUI_EVENT_PAGE_CHANGED, &page);
    OK(nui_window_add_action(w, "add", "Ajouter", "add", 0));
    OK(nui_test_action(NUI_WIDGET(w), "add"));
    CHECK(log.calls == 1 && strcmp(log.text, "add") == 0 && log.source == NUI_OBJECT(w));

    NuiMenu *file = nui_menu_create("Fichier"), *recent = nui_menu_create("Récents");
    OK(nui_menu_add_item(recent, "recent.1", "notes.txt", NULL, NULL));
    OK(nui_menu_add_item(file, "file.save", "Enregistrer", "save", "Primary+S"));
    FAILS(nui_menu_add_item(file, "x", "X", NULL, "Primary+Rien"), NUI_ERROR_INVALID_ARGUMENT);
    OK(nui_menu_add_separator(file));
    OK(nui_menu_add_submenu(file, recent));
    OK(nui_menu_set_enabled(file, "recent.1", 0));
    FAILS(nui_menu_set_enabled(file, "absent", 0), NUI_ERROR_INVALID_ARGUMENT);
    NuiMenu *bar[] = {file};
    OK(nui_window_set_menu_bar(w, bar, 1));
    OK(nui_test_action(NUI_WIDGET(w), "file.save"));
    CHECK(log.calls == 2 && strcmp(log.text, "file.save") == 0);
    /* Une case n'est pas admise dans une barre de menus : le dire. */
    OK(nui_menu_set_checked(file, "file.save", 1));
    FAILS(nui_window_set_menu_bar(w, bar, 1), NUI_ERROR_UNSUPPORTED);

    NuiLabel *one = nui_label_create("1"), *two = nui_label_create("2");
    OK(nui_window_add_page(w, "one", "Première", "home", NUI_WIDGET(one)));
    OK(nui_window_add_page(w, "two", "Seconde", NULL, NUI_WIDGET(two)));
    CHECK(page.calls == 1 && equals(nui_window_current_page(w), "one"));
    OK(nui_window_set_current_page(w, "two"));
    CHECK(page.calls == 2 && strcmp(page.text, "two") == 0);
    FAILS(nui_window_set_current_page(w, "trois"), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(nui_window_set_child(w, NUI_WIDGET(one)), NUI_ERROR_INVALID_STATE);
    /* Une page reste jusqu'à la fermeture. */
    FAILS(nui_object_destroy(NUI_OBJECT(one)), NUI_ERROR_INVALID_STATE);

    NuiLabel *label = nui_label_create("menu");
    Log menu = {0};
    watch(label, NUI_EVENT_ACTION, &menu);
    OK(nui_widget_set_context_menu(NUI_WIDGET(label), file));
    OK(nui_test_action(NUI_WIDGET(label), "file.save"));
    CHECK(menu.calls == 1 && strcmp(menu.text, "file.save") == 0);

    OK(nui_object_destroy(NUI_OBJECT(label)));
    OK(nui_object_destroy(NUI_OBJECT(file)));
    OK(nui_object_destroy(NUI_OBJECT(recent)));
    OK(nui_window_close(w));
    CHECK(!nui_object_is_alive(NUI_OBJECT(one)) && !nui_object_is_alive(NUI_OBJECT(two)));
    CHECK(log.destroyed == 1 && page.destroyed == 1);
}

static void errors(NuiApplication *app) {
    NuiLabel *label = nui_label_create("x");
    FAILS(nui_label_set_text(label, NULL), NUI_ERROR_NULL_ARGUMENT);
    FAILS(nui_label_set_text(NULL, "x"), NUI_ERROR_NULL_ARGUMENT);
    FAILS(nui_label_set_text(label, "\xff\xfe"), NUI_ERROR_INVALID_UTF8);
    CHECK(equals(nui_label_text(label), "x"));
    /* Mauvais type : reconnu, même après une conversion fautive. */
    FAILS(nui_button_set_text((NuiButton *)label, "x"), NUI_ERROR_WRONG_TYPE);
    CHECK(strstr(nui_last_error_message(), "NuiButton") && strstr(nui_last_error_message(), "NuiLabel"));
    FAILS(nui_widget_set_visible(NUI_WIDGET(app), 1), NUI_ERROR_WRONG_TYPE);
    /* Numéro jamais donné, adresse quelconque. */
    int local = 0;
    FAILS(nui_object_destroy((NuiObject *)&local), NUI_ERROR_INVALID_HANDLE);
    FAILS(nui_check_box_is_checked((NuiCheckBox *)label, NULL), NUI_ERROR_WRONG_TYPE);
    NuiCheckBox *check = nui_check_box_create("", 0);
    FAILS(nui_check_box_is_checked(check, NULL), NUI_ERROR_NULL_ARGUMENT);
    CHECK(nui_application_create("deux") == NULL && nui_last_error() == NUI_ERROR_ALREADY_INITIALIZED);
    /* Une panique ne traverse pas la frontière. */
    FAILS(nui_test_panic(), NUI_ERROR_INTERNAL);
    OK(nui_label_set_text(label, "encore là"));
    /* Capacités : jamais de fausse réussite. */
    NuiSupport support = -1;
    NuiPlatform platform = -1;
    OK(nui_application_platform(app, &platform));
    CHECK(native ? platform != NUI_PLATFORM_HEADLESS : platform == NUI_PLATFORM_HEADLESS);
    OK(nui_application_support(app, NUI_CAPABILITY_NOTIFICATIONS, &support));
    FAILS(nui_application_support(app, 9999, &support), NUI_ERROR_INVALID_ARGUMENT);
    if (!native) {
        CHECK(support == NUI_SUPPORT_NONE);
        FAILS(nui_application_notify(app, "a", "b"), NUI_ERROR_UNSUPPORTED);
    }
    OK(nui_object_destroy(NUI_OBJECT(label)));
    OK(nui_object_destroy(NUI_OBJECT(check)));
}

static void ownership(NuiApplication *app) {
    size_t count = 0;
    NuiLayout *column = nui_layout_create(NUI_VERTICAL), *row = nui_layout_create(NUI_HORIZONTAL);
    NuiLabel *a = nui_label_create("a"), *b = nui_label_create("b");
    OK(nui_layout_add(column, NUI_WIDGET(a)));
    OK(nui_layout_insert(column, 0, NUI_WIDGET(b)));
    OK(nui_layout_add(column, NUI_WIDGET(row)));
    /* Un widget n'a qu'un parent : l'ajouter ailleurs le déplace. */
    OK(nui_layout_add(row, NUI_WIDGET(a)));
    OK(nui_layout_count(column, &count));
    CHECK(count == 2);
    /* Ni cycle, ni fenêtre dans une disposition. */
    FAILS(nui_layout_add(row, NUI_WIDGET(column)), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(nui_layout_add(row, NUI_WIDGET(row)), NUI_ERROR_INVALID_ARGUMENT);
    NuiWindow *w = nui_window_create("Parent");
    FAILS(nui_layout_add(row, NUI_WIDGET(w)), NUI_ERROR_INVALID_ARGUMENT);

    /* Rendre un handle : l'objet vit tant qu'un parent le tient. */
    OK(nui_object_release(NUI_OBJECT(a)));
    CHECK(nui_object_is_alive(NUI_OBJECT(a)));
    OK(nui_widget_remove_from_parent(NUI_WIDGET(a)));
    CHECK(!nui_object_is_alive(NUI_OBJECT(a)));
    /* Gardé par le programme : retiré, il reste. */
    OK(nui_widget_remove_from_parent(NUI_WIDGET(b)));
    CHECK(nui_object_is_alive(NUI_OBJECT(b)));
    OK(nui_object_release(NUI_OBJECT(b)));
    CHECK(!nui_object_is_alive(NUI_OBJECT(b)));
    /* Rendre deux fois, ou après la destruction, n'est pas une erreur. */
    OK(nui_object_release(NUI_OBJECT(b)));
    FAILS(nui_object_destroy(NUI_OBJECT(b)), NUI_ERROR_INVALID_HANDLE);

    /* Contenu remplacé : détruit s'il n'est plus gardé, sinon seulement retiré. */
    NuiLabel *kept = nui_label_create("gardé"), *lost = nui_label_create("rendu");
    OK(nui_window_set_child(w, NUI_WIDGET(kept)));
    OK(nui_window_set_child(w, NUI_WIDGET(kept)));
    OK(nui_window_set_child(w, NUI_WIDGET(lost)));
    CHECK(nui_object_is_alive(NUI_OBJECT(kept)));
    OK(nui_object_release(NUI_OBJECT(lost)));
    OK(nui_window_set_child(w, NUI_WIDGET(column)));
    CHECK(!nui_object_is_alive(NUI_OBJECT(lost)));

    /* Une fenêtre rendue mais affichée reste ouverte. */
    OK(nui_window_show(w));
    OK(nui_object_release(NUI_OBJECT(w)));
    CHECK(nui_object_is_alive(NUI_OBJECT(w)));
    OK(nui_window_close(w));
    CHECK(!nui_object_is_alive(NUI_OBJECT(column)) && !nui_object_is_alive(NUI_OBJECT(row)));
    CHECK(nui_object_is_alive(NUI_OBJECT(kept)));
    OK(nui_object_destroy(NUI_OBJECT(kept)));

    /* Les onglets et la pile restent justes quand une page part ailleurs. */
    NuiTabs *tabs = nui_tabs_create();
    NuiStack *stack = nui_stack_create();
    NuiLabel *p1 = nui_label_create("1"), *p2 = nui_label_create("2");
    int64_t current = 0;
    OK(nui_tabs_add(tabs, NUI_WIDGET(p1), "Un", NULL, 1));
    OK(nui_tabs_add(tabs, NUI_WIDGET(p2), "Deux", "document", 1));
    OK(nui_stack_add(stack, NUI_WIDGET(p1)));
    OK(nui_tabs_count(tabs, &count));
    CHECK(count == 1);
    OK(nui_object_destroy(NUI_OBJECT(p2)));
    OK(nui_tabs_current(tabs, &current));
    CHECK(current == NUI_NO_INDEX);
    OK(nui_stack_current(stack, &current));
    CHECK(current == 0);
    OK(nui_object_destroy(NUI_OBJECT(stack)));
    OK(nui_object_destroy(NUI_OBJECT(tabs)));
    CHECK(!nui_object_is_alive(NUI_OBJECT(p1)));
    settle(app);
}

static void callbacks(NuiApplication *app) {
    /* Détruire l'objet pendant son propre rappel. */
    Log self = {0}, after = {0};
    NuiButton *button = nui_button_create("x");
    self.destroy = NUI_OBJECT(button);
    watch(button, NUI_EVENT_CLICKED, &self);
    watch(button, NUI_EVENT_CLICKED, &after);
    nui_test_click(NUI_WIDGET(button));
    CHECK(self.calls == 1 && self.destroyed == 1);
    CHECK(after.calls == 0 && after.destroyed == 1);
    CHECK(!nui_object_is_alive(NUI_OBJECT(button)));

    /* Détruire la fenêtre qui contient le bouton. */
    Log window = {0};
    NuiWindow *w = nui_window_create("x");
    button = nui_button_create("Fermer");
    OK(nui_window_set_child(w, NUI_WIDGET(button)));
    window.destroy = NUI_OBJECT(w);
    watch(button, NUI_EVENT_CLICKED, &window);
    nui_test_click(NUI_WIDGET(button));
    CHECK(window.calls == 1 && window.destroyed == 1 && !nui_object_is_alive(NUI_OBJECT(w)));

    /* Se désabonner pendant son propre rappel, puis désabonner deux fois. */
    Log once = {0};
    button = nui_button_create("x");
    NuiConnection *c = watch(button, NUI_EVENT_CLICKED, &once);
    once.disconnect = c;
    OK(nui_test_click(NUI_WIDGET(button)));
    OK(nui_test_click(NUI_WIDGET(button)));
    CHECK(once.calls == 1 && once.destroyed == 1);
    FAILS(nui_connection_disconnect(c), NUI_ERROR_INVALID_HANDLE);
    OK(nui_object_destroy(NUI_OBJECT(button)));

    /* Minuteur : l'arrêter dans son rappel ; rendu, il disparaît alors. */
    NuiTimer *t = nui_timer_create(1);
    Log beat = {0};
    beat.quit = app;
    watch(t, NUI_EVENT_TIMEOUT, &beat);
    OK(nui_timer_start(t));
    OK(nui_object_release(NUI_OBJECT(t)));
    OK(nui_application_run(app));
    CHECK(beat.calls >= 1 && nui_object_is_alive(NUI_OBJECT(t)));
    OK(nui_timer_stop(t));
    CHECK(beat.destroyed == 1 && !nui_object_is_alive(NUI_OBJECT(t)));

    /* L'application ne se détruit pas pendant sa boucle. */
    Log no = {0};
    OK(nui_application_post(record, &no, forget));
    settle(app);
    CHECK(no.calls == 1 && no.destroyed == 1 && no.kind == NUI_EVENT_POSTED);
}

typedef struct { Log *log; NuiLabel *label; int posts; } Work;

static THREAD_FN work(void *data) {
    Work *w = data;
    CHECK(!nui_is_ui_thread());
    FAILS(nui_label_set_text(w->label, "x"), NUI_ERROR_WRONG_THREAD);
    CHECK(nui_label_create("x") == NULL && nui_last_error() == NUI_ERROR_WRONG_THREAD);
    for (int i = 0; i < w->posts; i++) OK(nui_application_post(record, w->log, forget));
    /* Comme le ramasse-miettes d'une machine virtuelle. */
    OK(nui_object_release(NUI_OBJECT(w->label)));
    THREAD_END;
}

static void threads(NuiApplication *app) {
    Log log = {0};
    NuiLabel *label = nui_label_create("fil");
    Work w = {&log, label, 500};
    /* Une erreur dans un autre thread n'écrase pas celle de celui-ci. */
    FAILS(nui_label_set_text(label, NULL), NUI_ERROR_NULL_ARGUMENT);
    Thread t = thread_start(work, &w);
    thread_join(t);
    CHECK(nui_last_error() == NUI_ERROR_NULL_ARGUMENT);
    CHECK(log.calls == 0 && nui_object_is_alive(NUI_OBJECT(label)));
    settle(app);
    CHECK(log.calls == 500 && log.destroyed == 500);
    CHECK(!nui_object_is_alive(NUI_OBJECT(label)));

    /* Un post réveille une boucle endormie. */
    Log wake = {0};
    wake.quit = app;
    NuiLabel *other = nui_label_create("fil");
    Work again = {&wake, other, 1};
    t = thread_start(work, &again);
    OK(nui_application_run(app));
    thread_join(t);
    CHECK(wake.calls == 1);
    settle(app);
}

static void services(NuiApplication *app) {
    /* Sans affichage seulement : personne ne répondrait à un vrai dialogue. */
    if (native) return;
    const char *labels[] = {"Supprimer", "Annuler"};
    const NuiButtonRole roles[] = {NUI_ROLE_DESTRUCTIVE, NUI_ROLE_CANCEL};
    Log log = {0};
    OK(nui_show_message(NULL, NUI_DIALOG_WARNING, "Supprimer ?", NULL, labels, roles, 2, record, &log, forget));
    CHECK(log.calls == 0);
    OK(nui_test_answer_dialog(0, NULL));
    CHECK(log.calls == 1 && log.destroyed == 1 && log.kind == NUI_EVENT_RESPONSE && log.index == 0);
    CHECK(log.source == NUI_OBJECT(app));
    FAILS(nui_show_message(NULL, NUI_DIALOG_INFO, "x", NULL, labels, roles, 0, record, &log, forget), NUI_ERROR_INVALID_ARGUMENT);
    CHECK(log.destroyed == 2);

    Log prompt = {0};
    OK(nui_show_text_prompt(NULL, "Nom", NULL, "a.txt", "Créer", "Annuler", record, &prompt, forget));
    OK(nui_test_answer_dialog(0, "b.txt"));
    CHECK(prompt.calls == 1 && prompt.index == 0 && strcmp(prompt.text, "b.txt") == 0);

    Log files = {0};
    const NuiFileFilter filter = {"Images", "png;jpg"};
    const char *paths[] = {"/tmp/a.png", "/tmp/é.jpg"};
    OK(nui_show_file_dialog(NULL, NUI_FILE_OPEN_MANY, "Ouvrir", NULL, NULL, &filter, 1, record, &files, forget));
    OK(nui_test_answer_files(paths, 2));
    CHECK(files.calls == 1 && files.path_count == 2 && strcmp(files.path, "/tmp/é.jpg") == 0);
    FAILS(nui_test_answer_files(paths, 2), NUI_ERROR_INVALID_STATE);

    Log clip = {0};
    OK(nui_application_set_clipboard_text(app, "copié"));
    OK(nui_application_request_clipboard_text(app, record, &clip, forget));
    CHECK(clip.calls == 0);
    settle(app);
    CHECK(clip.calls == 1 && clip.destroyed == 1 && strcmp(clip.text, "copié") == 0);

    Log scheme = {0};
    NuiBool dark = 0;
    NuiConnection *c = watch(app, NUI_EVENT_APPEARANCE_CHANGED, &scheme);
    OK(nui_application_set_color_scheme(app, NUI_SCHEME_DARK));
    settle(app);
    OK(nui_application_is_dark(app, &dark));
    CHECK(scheme.calls == 1 && scheme.checked == 1 && dark == 1);
    OK(nui_connection_disconnect(c));
    OK(nui_application_set_color_scheme(app, NUI_SCHEME_SYSTEM));
}

static void dialogs(NuiApplication *app) {
    NuiWindow *w = nui_window_create("Dialogues");
    OK(nui_window_show(w));
    NuiDialog *d = nui_dialog_create(NUI_WIDGET(w), "Réglages");
    Log action = {0}, closed = {0};
    watch(d, NUI_EVENT_ACTION, &action);
    watch(d, NUI_EVENT_CLOSED, &closed);
    OK(nui_dialog_set_child(d, NUI_WIDGET(nui_label_create("contenu"))));
    OK(nui_dialog_add_button(d, "ok", "Valider", NUI_ROLE_DEFAULT));
    OK(nui_dialog_show(d));
    settle(app);
    OK(nui_test_action(NUI_WIDGET(d), "ok"));
    CHECK(action.calls == 1 && strcmp(action.text, "ok") == 0);
    /* Refermé par l'utilisateur : masqué, puis détruit s'il n'est plus gardé. */
    OK(nui_test_close(NUI_WIDGET(d)));
    CHECK(closed.calls == 1 && nui_object_is_alive(NUI_OBJECT(d)));
    OK(nui_dialog_show(d));
    OK(nui_object_release(NUI_OBJECT(d)));
    CHECK(nui_object_is_alive(NUI_OBJECT(d)));
    OK(nui_test_close(NUI_WIDGET(d)));
    settle(app);
    CHECK(!nui_object_is_alive(NUI_OBJECT(d)));
    CHECK(action.destroyed == 1 && closed.destroyed == 1);
    OK(nui_window_close(w));
}

/* À la fin : ce qui n'a pas servi est libéré, rien ne répond plus. */
static NuiObject *orphan;
static void cross(const NuiEvent *e, void *data) {
    (void)e;
    /* Depuis la boucle : relancer et détruire sont refusés. */
    FAILS(nui_application_run(data), NUI_ERROR_INVALID_STATE);
    FAILS(nui_object_destroy(data), NUI_ERROR_INVALID_STATE);
}

static void ending(NuiApplication *app, Log *kept, Log *pending, Log *dialog, Log *life) {
    const char *labels[] = {"OK"};
    const NuiButtonRole roles[] = {NUI_ROLE_DEFAULT};
    watch(app, NUI_EVENT_STARTED, life);
    watch(app, NUI_EVENT_CLOSING, life);
    OK(nui_application_post(cross, app, NULL));
    settle(app);
    CHECK(life->calls == 2 && life->kind == NUI_EVENT_CLOSING);

    NuiWindow *w = nui_window_create("Reste");
    NuiButton *button = nui_button_create("x");
    OK(nui_window_set_child(w, NUI_WIDGET(button)));
    watch(button, NUI_EVENT_CLICKED, kept);
    NuiTimer *t = nui_timer_create(1);
    watch(t, NUI_EVENT_TIMEOUT, kept);
    OK(nui_timer_start(t));
    orphan = NUI_OBJECT(nui_label_create("orphelin"));
    OK(nui_application_post(record, pending, forget));
    if (!native) OK(nui_show_message(NULL, NUI_DIALOG_INFO, "x", NULL, labels, roles, 1, record, dialog, forget));

    OK(nui_object_destroy(NUI_OBJECT(app)));
    CHECK(kept->calls == 0 && kept->destroyed == 2);
    CHECK(pending->calls == 0 && pending->destroyed == 1);
    CHECK(native || (dialog->calls == 0 && dialog->destroyed == 1));
    CHECK(life->destroyed == 2);
    CHECK(!nui_object_is_alive(orphan) && !nui_is_ui_thread());
    FAILS(nui_object_destroy(NUI_OBJECT(app)), NUI_ERROR_NOT_INITIALIZED);
    OK(nui_object_release(orphan));
}

typedef struct { const char *name; void (*run)(NuiApplication *); } Scenario;
static const Scenario scenarios[] = {
    {"fenetres", windows},     {"fermeture", closing},  {"widgets", widgets}, {"evenements", events}, {"commandes", actions}, {"erreurs", errors},
    {"propriete", ownership}, {"rappels", callbacks}, {"threads", threads}, {"services", services},  {"dialogues", dialogs},
};

int main(int argc, char **argv) {
    native = argc > 1 && strcmp(argv[1], "natif") == 0;
    setvbuf(stdout, NULL, _IONBF, 0);
    before_application();
    /* Sans affichage, l'application se recrée ; avec le système, une seule. */
    for (int round = 0; round < (native ? 1 : 2); round++) {
        scenario = "creation";
        NuiApplication *app = native ? nui_application_create("org.nativeui.conformite") : nui_test_application_create("org.nativeui.conformite");
        if (!app) {
            printf("application : %s\n", nui_last_error_message());
            return 2;
        }
        OK(nui_application_set_quit_on_last_window(app, 0));
        for (size_t i = 0; i < sizeof scenarios / sizeof *scenarios; i++) {
            int before = failures;
            scenario = scenarios[i].name;
            scenarios[i].run(app);
            printf("%s %s\n", failures == before ? "ok" : "ÉCHEC", scenario);
        }
        scenario = "arret";
        Log kept = {0}, pending = {0}, dialog = {0}, life = {0};
        ending(app, &kept, &pending, &dialog, &life);
        printf("%s arret\n", kept.destroyed == 2 ? "ok" : "ÉCHEC");
    }
    printf(failures ? "%d vérification(s) en échec\n" : "Conforme.\n", failures);
    return failures != 0;
}

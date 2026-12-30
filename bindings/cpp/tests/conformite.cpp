// Conformité de la liaison C++ : les scénarios de docs/ffi/conformite.md.
//
//   conformite            application sans affichage
//   conformite natif      interface réelle du système

#include <nativeui.hpp>

#include <chrono>
#include <cstdio>
#include <cstring>
#include <deque>
#include <functional>
#include <iostream>
#include <thread>

using namespace nui;
namespace fs = std::filesystem;

static int failures;
static bool native;
static std::string scenario;

static void verify(bool ok, const char *what, int line) {
    if (ok) return;
    failures++;
    std::cout << "  ÉCHEC " << scenario << ":" << line << " : " << what << "\n";
}
#define CHECK(...) verify(static_cast<bool>(__VA_ARGS__), #__VA_ARGS__, __LINE__)
#define FAILS(call, expected) verify(code([&] { (void)(call); }) == (expected), #call " -> " #expected, __LINE__)

template <class F>
static NuiStatus code(F f) {
    try {
        f();
    } catch (const Error &e) {
        if (!*e.what()) return -1;
        return e.code();
    }
    return NUI_OK;
}

// Compte les rappels, et la libération de ce qu'ils retiennent.
struct Log {
    int calls = 0;
    std::shared_ptr<int> life = std::make_shared<int>(0);
    // Les fonctions encore tenues par NativeUI.
    long held() const { return life.use_count() - 1; }
};

// Laisse tourner la boucle un instant. Sans affichage seulement : la boucle du
// système ne tourne qu'une fois.
static void settle(Application &app) {
    Timer t(50);
    t.on_timeout([&] { app.quit(); });
    t.start();
    app.run();
    t.stop();
}

// La suite d'un scénario, une fois que la boucle a tourné un instant.
struct Later {
    std::function<void()> run;
    std::function<bool()> ready;
};
static std::deque<Later> next;
/// Attend aussi `ready`, dix secondes au plus : une machine chargée peut être lente.
static void then(std::function<void()> f, std::function<bool()> ready = [] { return true; }) {
    const auto limit = std::chrono::steady_clock::now() + std::chrono::seconds(10);
    next.push_back({std::move(f), [=] { return ready() || std::chrono::steady_clock::now() > limit; }});
}

static void before_application() {
    scenario = "sans-application";
    CHECK(version().size() >= 5);
    CHECK(!is_ui_thread());
    FAILS(Label("x"), NUI_ERROR_NOT_INITIALIZED);
    Log log;
    CHECK(!post([&log, life = log.life] { log.calls++; }));
    CHECK(log.calls == 0 && log.held() == 0);
}

static void windows(Application &) {
    Window w("Fenêtre");
    Label label("contenu");
    const auto gone = std::make_shared<Log>(), child_gone = std::make_shared<Log>();
    w.on_destroyed([gone = gone.get(), life = gone->life] { gone->calls++; });
    label.on_destroyed([gone = child_gone.get(), life = child_gone->life] { gone->calls++; });
    w.resize(480, 320);
    FAILS(w.resize(0, 320), NUI_ERROR_INVALID_ARGUMENT);
    w.set_child(label);
    w.show();
    then([=]() mutable {
        CHECK(w.is_alive());
        w.close();
        CHECK(gone->calls == 1 && gone->held() == 0);
        CHECK(child_gone->calls == 1 && child_gone->held() == 0);
        FAILS(w.set_title("x"), NUI_ERROR_INVALID_HANDLE);
        FAILS(label.set_text("x"), NUI_ERROR_INVALID_HANDLE);
    });
}

// La dernière fenêtre fermée arrête la boucle. Rend ce qui le vérifie ensuite.
static std::function<void()> last_window(Application &app) {
    app.set_quit_on_last_window(true);
    Window last("Dernière");
    last.show();
    Timer t(20);
    t.on_timeout([=]() mutable { if (last.is_alive()) last.close(); });
    t.start();
    return [=, &app]() mutable {
        CHECK(!last.is_alive());
        t.stop();
        app.set_quit_on_last_window(false);
    };
}

static void closing(Application &app) {
    Window w("Fermeture");
    Log ask;
    w.on_close_requested([&ask] { ask.calls++; });
    w.set_confirm_close(true);
    test::close(w);
    CHECK(ask.calls == 1 && w.is_alive());
    w.set_confirm_close(false);
    test::close(w);
    CHECK(ask.calls == 2 && !w.is_alive());

    // Avec le système, c'est ainsi que finit le programme : voir `main`.
    if (native) return;
    const auto closed = last_window(app);
    app.run();
    closed();
}

static void widgets(Application &app) {
    const std::vector<std::string> items = {"un", "deux", "trois"};
    Label label("a", TextStyle::Title);
    label.set_text("héhé 🎉");
    CHECK(label.text() == "héhé 🎉");
    label.set_tone(Tone::Dim);
    FAILS(label.set_tone(static_cast<Tone>(99)), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(label.set_text(std::string("a\0b", 3)), NUI_ERROR_INVALID_ARGUMENT);

    Button button("Enregistrer", ButtonStyle::Accent);
    button.set_icon("save");
    FAILS(button.set_icon("icône-inconnue"), NUI_ERROR_INVALID_ARGUMENT);

    LineEdit line;
    line.set_text("abc");
    CHECK(line.text() == "abc");
    TextEdit text;
    text.set_text("a\nb");
    CHECK(text.text() == "a\nb");

    CheckBox box("Option", true);
    CHECK(box.is_checked());
    box.set_checked(false);
    CHECK(!box.is_checked());

    Slider slider(0, 10, 1);
    slider.set_value(4);
    CHECK(slider.value() == 4);
    FAILS(Slider(10, 0, 1), NUI_ERROR_INVALID_ARGUMENT);

    Choice choice(items);
    CHECK(!choice.current());
    choice.set_current(2);
    CHECK(choice.current() == 2u);
    FAILS(choice.set_current(3), NUI_ERROR_INVALID_ARGUMENT);

    List list;
    list.set_titles(items);
    list.insert(1, {"un et demi", "sous-titre", "folder"});
    list.add({"quatre"});
    list.remove(0);
    CHECK(list.count() == 4);
    FAILS(list.remove(2, 5), NUI_ERROR_INVALID_ARGUMENT);
    list.set_current(2);
    CHECK(list.current() == 2u);
    list.set_current(std::nullopt);
    CHECK(!list.current());
    list.clear();
    CHECK(list.count() == 0);

    DatePicker date;
    date.set_date(Date{2028, 2, 29});
    CHECK(date.date() == Date{2028, 2, 29});
    FAILS(date.set_date(Date{2027, 2, 29}), NUI_ERROR_INVALID_ARGUMENT);
    date.set_date(std::nullopt);
    CHECK(!date.date());

    Image image;
    image.set_rgba(2, 1, {255, 0, 0, 255, 0, 255, 0, 255});
    FAILS(image.set_rgba(2, 2, {1, 2, 3}), NUI_ERROR_INVALID_ARGUMENT);

    label.set_foreground(Color{200, 0, 0, 255});
    label.set_foreground(std::nullopt);
    label.set_margins(4);
    label.set_align(Align::Center, Align::Start);
    label.set_style("margin: 4");
    FAILS(label.set_style("margin 4 {"), NUI_ERROR_INVALID_ARGUMENT);
    label.set_accessible_name("Titre");
    app.set_style_sheet("essai", "label { margin: 2; }");
    app.remove_style_sheet("essai");

    // Une copie désigne le même widget ; la dernière le rend.
    NuiObject *raw = label.handle();
    {
        Label copy = label;
        CHECK(copy == label);
        copy.set_text("copie");
        CHECK(label.text() == "copie");
    }
    CHECK(nui_object_is_alive(raw));
    label = Label("autre");
    CHECK(!nui_object_is_alive(raw));
}

static void events(Application &) {
    Log log;
    Button button("Clic");
    button.on_clicked([&log, life = log.life] { log.calls++; });
    test::click(button);
    test::click(button);
    CHECK(log.calls == 2);

    std::string typed;
    int entered = 0;
    LineEdit line;
    line.on_text_changed([&](const std::string &t) { typed = t; });
    line.on_activated([&] { entered++; });
    line.set_text("programme");
    CHECK(typed.empty());
    test::type(line, "été");
    test::activate(line);
    CHECK(typed == "été" && entered == 1 && line.text() == "été");

    bool on = false;
    Switch sw;
    sw.on_toggled([&](bool v) { on = v; });
    test::toggle(sw, true);
    CHECK(on);

    double value = 0;
    NumberField field(0, 5, 0.5);
    field.on_value_changed([&](double v) { value = v; });
    test::set_value(field, 2.5);
    CHECK(value == 2.5);

    std::optional<std::size_t> chosen;
    Choice choice({"a", "b"}, ChoiceKind::Segmented);
    choice.on_selection_changed([&](std::optional<std::size_t> i) { chosen = i; });
    test::select(choice, 1);
    CHECK(chosen == 1u);

    // Un rappel peut ignorer les données, et ne pas être copiable.
    Log moved;
    Card card;
    card.on_clicked([&moved, only = std::make_unique<int>(1)] { moved.calls += *only; });
    line.on_text_changed([&moved] { moved.calls++; });
    test::click(card);
    test::type(line, "x");
    CHECK(moved.calls == 2);

    button.destroy();
    CHECK(log.held() == 0);
}

static void actions(Application &) {
    Window w("Commandes");
    std::vector<std::string> seen, pages;
    w.on_action([&](const std::string &id) { seen.push_back(id); });
    w.on_page_changed([&](std::string id) { pages.push_back(id); });
    w.add_action("add", "Ajouter", "add");
    test::action(w, "add");

    Menu file("Fichier"), recent("Récents");
    recent.add_item("recent.1", "notes.txt");
    file.add_item("file.save", "Enregistrer", "save", "Primary+S").add_separator().add_submenu(recent);
    FAILS(file.add_item("x", "X", "", "Primary+Rien"), NUI_ERROR_INVALID_ARGUMENT);
    file.set_enabled("recent.1", false);
    FAILS(file.set_enabled("absent", false), NUI_ERROR_INVALID_ARGUMENT);
    w.set_menu_bar({file});
    test::action(w, "file.save");
    CHECK(seen == std::vector<std::string>{"add", "file.save"});

    Label one("1");
    w.add_page("one", "Première", "home", one);
    w.add_page("two", "Seconde", "", Label("2"));
    CHECK(w.current_page() == "one");
    w.set_current_page("two");
    CHECK(pages == std::vector<std::string>{"one", "two"});
    FAILS(w.set_current_page("trois"), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(w.set_child(one), NUI_ERROR_INVALID_STATE);
    FAILS(one.destroy(), NUI_ERROR_INVALID_STATE);

    Label label("menu");
    std::string picked;
    label.on_action([&](const std::string &id) { picked = id; });
    label.set_context_menu(file);
    test::action(label, "file.save");
    CHECK(picked == "file.save");
    w.close();
    CHECK(!one.is_alive());
}

static void errors(Application &app) {
    Label label("x");
    FAILS(label.set_text("\xff\xfe"), NUI_ERROR_INVALID_UTF8);
    CHECK(label.text() == "x");
    try {
        Label("x").remove_from_parent();
        app.set_style_sheet("essai", "label {");
        CHECK(false && "aucune erreur");
    } catch (const std::runtime_error &e) {
        CHECK(std::strlen(e.what()) > 5);
    }
    FAILS(test_application("deux"), NUI_ERROR_ALREADY_INITIALIZED);
    FAILS(test::panic(), NUI_ERROR_INTERNAL);
    label.set_text("encore là");
    CHECK((app.platform() == Platform::Headless) == !native);
    if (!native) {
        CHECK(app.support(Capability::Notifications) == Support::Unsupported);
        FAILS(app.notify("a", "b"), NUI_ERROR_UNSUPPORTED);
    }
}

static void ownership(Application &) {
    Column column;
    Row row;
    Label a("a"), b("b");
    column.add(a).add(row);
    column.insert(0, b);
    row.add(a);
    CHECK(column.count() == 2);
    FAILS(row.add(column), NUI_ERROR_INVALID_ARGUMENT);
    FAILS(row.add(row), NUI_ERROR_INVALID_ARGUMENT);
    Window w("Parent");
    FAILS(row.add(w), NUI_ERROR_INVALID_ARGUMENT);

    // Sans copie, un widget placé reste ; retiré, il disparaît.
    NuiObject *placed = nullptr;
    {
        Label temporary("temporaire");
        placed = temporary.handle();
        row.add(temporary);
    }
    CHECK(nui_object_is_alive(placed));
    a.remove_from_parent();
    CHECK(a.is_alive());
    row.clear();
    CHECK(!nui_object_is_alive(placed));

    Label kept("gardé");
    w.set_child(kept);
    w.set_child(column);
    CHECK(kept.is_alive());

    // Une fenêtre affichée vit sans copie.
    NuiObject *shown = w.handle();
    w.show();
    w = Window("autre");
    CHECK(nui_object_is_alive(shown));
    CHECK(nui_object_destroy(shown) == NUI_OK);
    CHECK(!column.is_alive() && !b.is_alive() && kept.is_alive());

    Tabs tabs;
    Stack stack;
    Label p1("1");
    tabs.add(p1, "Un");
    tabs.add(Label("2"), "Deux", "document", true);
    stack.add(p1);
    CHECK(tabs.count() == 1);
    CHECK(stack.current() == 0u);
    tabs.remove(0);
    CHECK(tabs.count() == 0 && !tabs.current());
    CHECK(Column({Label("1"), Label("2"), Button("3")}).count() == 3);
}

static void callbacks(Application &app) {
    // Détruire l'objet pendant son propre rappel, qui garde ses données.
    std::string seen;
    Log self;
    {
        Button button("x");
        button.on_clicked([&, button, text = std::string("toujours lisible, même après la destruction"), life = self.life]() mutable {
            button.destroy();
            seen = text;
        });
        NuiObject *raw = button.handle();
        nui_test_click(NUI_WIDGET(raw));
        CHECK(!button.is_alive());
    }
    CHECK(seen.size() > 40 && self.held() == 0);

    Window w("x");
    Button closer("Fermer");
    w.set_child(closer);
    closer.on_clicked([w]() mutable { w.close(); });
    nui_test_click(closer.widget());
    CHECK(!w.is_alive() && !closer.is_alive());

    Log once;
    Button button("x");
    Connection c;
    c = button.on_clicked([&, life = once.life] { once.calls++; c.disconnect(); });
    test::click(button);
    test::click(button);
    CHECK(once.calls == 1 && once.held() == 0);
    c.disconnect();

    Log scoped;
    {
        ScopedConnection s = button.on_clicked([&, life = scoped.life] { scoped.calls++; });
        test::click(button);
    }
    test::click(button);
    CHECK(scoped.calls == 1 && scoped.held() == 0);

    // Une exception ne traverse pas la bibliothèque : elle ressort ici.
    button.on_clicked([] { throw std::logic_error("dans un geste"); });
    // Elle arrêterait aussi la boucle du système, qui tourne déjà.
    if (!native) {
        try {
            test::click(button);
            CHECK(false && "aucune exception");
        } catch (const std::logic_error &e) {
            CHECK(std::string(e.what()) == "dans un geste");
        }
    }
    // Montrée sans arrêter la boucle…
    std::string shown;
    app.on_error([&](std::exception_ptr e) {
        try {
            std::rethrow_exception(e);
        } catch (const std::logic_error &x) {
            shown = x.what();
        }
    });
    test::click(button);
    CHECK(shown == "dans un geste");
    app.on_error(nullptr);
    // … ou relevée par `run`.
    if (!native) {
        post([] { throw std::logic_error("dans la boucle"); });
        try {
            app.run();
            CHECK(false && "aucune exception");
        } catch (const std::logic_error &e) {
            CHECK(std::string(e.what()) == "dans la boucle");
        }
    }

    // Un minuteur sans copie bat jusqu'à son arrêt.
    const auto beat = std::make_shared<Log>();
    NuiObject *beating = nullptr;
    {
        Timer t(1);
        beating = t.handle();
        t.on_timeout([beat = beat.get(), life = beat->life] { beat->calls++; });
        t.start();
    }
    then([=] {
        CHECK(beat->calls >= 2 && beat->held() == 1);
        CHECK(nui_timer_stop(reinterpret_cast<NuiTimer *>(beating)) == NUI_OK);
        CHECK(beat->held() == 0 && !nui_object_is_alive(beating));
    }, [=] { return beat->calls >= 2; });
}

static void threads(Application &app) {
    const auto log = std::make_shared<Log>();
    const auto order = std::make_shared<std::string>();
    auto label = std::make_shared<Label>("fil");
    NuiObject *raw = label->handle();
    std::thread t([&, label = std::move(label)]() mutable {
        CHECK(!is_ui_thread());
        FAILS(label->set_text("x"), NUI_ERROR_WRONG_THREAD);
        for (int i = 0; i < 500; i++) CHECK(post([log = log.get(), life = log->life] { log->calls++; }));
        for (char c = 'a'; c < 'f'; c++) post([order, c] { *order += c; });
        // La dernière copie disparaît ici, hors du thread de l'interface.
        label.reset();
    });
    t.join();
    CHECK(log->calls == 0 && nui_object_is_alive(raw));
    then([=, &app] {
        CHECK(!nui_object_is_alive(raw));
        CHECK(log->calls == 500 && log->held() == 0 && *order == "abcde");
        const auto woken = std::make_shared<bool>(false);
        // Un post réveille une boucle endormie.
        const auto waker = std::make_shared<std::thread>([=, &app] {
            post([=, &app] {
                *woken = true;
                if (!native) app.quit();
            });
        });
        if (!native) app.run();
        then([=] {
            waker->join();
            CHECK(*woken);
        }, [=] { return *woken; });
    }, [=] { return !nui_object_is_alive(raw) && order->size() >= 5; });
}

static void services(Application &app) {
    if (native) return;
    std::optional<std::size_t> button;
    int answers = 0;
    show_message(nullptr, DialogKind::Warning, "Supprimer ?", "", {{"Supprimer", ButtonRole::Destructive}, {"Annuler", ButtonRole::Cancel}},
                 [&](std::optional<std::size_t> i) { button = i; answers++; });
    CHECK(answers == 0);
    test::answer_dialog(0);
    CHECK(answers == 1 && button == 0u);
    Log refused;
    FAILS(show_message(nullptr, DialogKind::Info, "x", "", {}, [life = refused.life] {}), NUI_ERROR_INVALID_ARGUMENT);
    CHECK(refused.held() == 0);

    std::optional<std::string> name;
    const auto prompt = [&] {
        show_text_prompt(nullptr, "Nom", "", "a.txt", "Créer", "Annuler", [&](std::optional<std::string> t) { name = std::move(t); });
    };
    prompt();
    test::answer_dialog(0, "b.txt");
    CHECK(name == "b.txt");
    prompt();
    test::answer_dialog(1);
    CHECK(!name);

    std::vector<fs::path> files;
    show_file_dialog(nullptr, FileDialogMode::OpenMany, "Ouvrir", {"/tmp", "", {{"Images", "png;jpg"}}},
                     [&](const std::vector<fs::path> &p) { files = p; });
#ifdef __cpp_lib_char8_t
    const fs::path accent = u8"/tmp/é.jpg";
#else
    const fs::path accent = fs::u8path(u8"/tmp/é.jpg");
#endif
    test::answer_files({"/tmp/a.png", accent});
    CHECK(files.size() == 2 && files[1] == accent);
    FAILS(test::answer_files({}), NUI_ERROR_INVALID_STATE);

    std::optional<std::string> clip;
    app.set_clipboard_text("copié");
    app.request_clipboard_text([&](std::optional<std::string> t) { clip = t; });
    CHECK(!clip);
    settle(app);
    CHECK(clip == "copié");

    bool dark = false;
    ScopedConnection c = app.on_appearance_changed([&](bool d) { dark = d; });
    app.set_color_scheme(ColorScheme::Dark);
    settle(app);
    CHECK(dark && app.is_dark());
    app.set_color_scheme(ColorScheme::System);
}

static void dialogs(Application &) {
    Window w("Dialogues");
    w.show();
    const auto chosen = std::make_shared<std::string>();
    const auto closed = std::make_shared<int>(0);
    auto d = std::make_shared<Dialog>(w, "Réglages");
    NuiObject *raw = d->handle();
    d->on_action([=](const std::string &id) { *chosen = id; });
    d->on_closed([=] { ++*closed; });
    d->set_child(Label("contenu"));
    d->add_button("ok", "Valider", ButtonRole::Default);
    d->show();
    then([=]() mutable {
        test::action(*d, "ok");
        CHECK(*chosen == "ok");
        test::close(*d);
        CHECK(*closed == 1 && d->is_alive());
        d->show();
        d.reset();
        // Ouvert et sans copie : il vit jusqu'à ce que l'utilisateur le referme.
        CHECK(nui_object_is_alive(raw));
        CHECK(nui_test_close(NUI_WIDGET(raw)) == NUI_OK);
        then([=]() mutable {
            CHECK(*closed == 2 && !nui_object_is_alive(raw));
            w.close();
        });
    });
}

/// Un widget écrit par le programme, dessiné.
class Gauge : public Canvas {
public:
    Gauge(int value, std::shared_ptr<void> life) : value_(std::make_shared<int>(value)) {
        on_measure([](int) { return std::pair(100, 20); });
        on_paint([value = value_, life = std::move(life)](Drawing &d, int width, int height) {
            d.rect(0, 0, width, height).paint(Color{224, 224, 224, 255});
            d.rect(0, 0, width * *value / 10.0, height).paint(Color{53, 132, 228, 255});
            d.text(width / 2.0, height / 2.0, std::to_string(*value * 10) + " %", 12, Color{0, 0, 0, 255}, true, Align::Center);
        });
        on_key_pressed([me = *this](const std::string &key) mutable { me.set(me.value() + (key == "Right" ? 1 : key == "Left" ? -1 : 0)); });
        on_pointer_down([me = *this](PointerEvent e) mutable { me.set(static_cast<int>(e.x * 10 / me.size().first)); });
    }
    int value() const { return *value_; }
    void set(int value) {
        *value_ = value;
        update();
    }

private:
    std::shared_ptr<int> value_;
};

/// Un composant fait d'autres widgets.
class Setting : public Row {
public:
    explicit Setting(const std::string &title) {
        add(Label(title));
        add(toggle);
    }
    Switch toggle;
};

static void components(Application &) {
    const auto life = std::make_shared<Log>();
    NuiObject *raw = nullptr;
    Window w("Jauge");
    {
        Gauge gauge(4, life->life);
        raw = gauge.handle();
        test::resize(gauge, 100, 20);
        CHECK(test::drawing(gauge) ==
              "path M 0 0 L 100 0 L 100 20 L 0 20 Z fill #e0e0e0ff\n"
              "path M 0 0 L 40 0 L 40 20 L 0 20 Z fill #3584e4ff\n"
              "text 50 10 \"40 %\" 12 Bold #000000ff Center Middle\n");
        test::key(gauge, "Right");
        CHECK(gauge.value() == 5);
        std::vector<PointerEvent> seen;
        ScopedConnection moved = gauge.on_pointer_moved([&](PointerEvent e) { seen.push_back(e); });
        ScopedConnection up = gauge.on_pointer_up([&](PointerEvent e) { seen.push_back(e); });
        test::pointer_down(gauge, 75, 10);
        test::pointer_move(gauge, 80, 11);
        test::pointer_up(gauge, 80, 11);
        CHECK(gauge.value() == 7 && seen.size() == 2);
        CHECK(seen[0].x == 80 && seen[0].y == 11 && seen[0].button == PointerButton::None && seen[1].button == PointerButton::Primary);

        // Une surface simple, sans copie, part tout de suite.
        NuiObject *alone = nullptr;
        {
            Canvas c;
            alone = c.handle();
            c.on_paint([](Drawing &d, int, int) {
                FAILS(d.line_to(1, 1), NUI_ERROR_INVALID_STATE);
                FAILS(d.pop_clip(), NUI_ERROR_INVALID_STATE);
                FAILS(d.circle(0, 0, -1), NUI_ERROR_INVALID_ARGUMENT);
                d.move_to(0, 0).line_to(3, 4).paint(Color{1, 2, 3, 255}, Color{4, 5, 6, 255}, 2);
            });
            test::resize(c, 10, 10);
            CHECK(test::drawing(c) == "path M 0 0 L 3 4 fill #010203ff stroke #040506ff 2\n");
        }
        CHECK(!nui_object_is_alive(alone));

        const auto changed = std::make_shared<bool>(false);
        Setting setting("Son");
        setting.toggle.on_toggled([=](bool v) { *changed = v; });
        test::toggle(setting.toggle, true);
        CHECK(*changed);
        w.set_child(Column{gauge, setting});
        w.show();
    }
    // Placée, elle continue sans copie du programme.
    then([=]() mutable {
        NuiCanvas *canvas = reinterpret_cast<NuiCanvas *>(raw);
        CHECK(detail::take(nui_test_canvas_drawing(canvas)).find("\"70 %\"") != std::string::npos);
        std::int32_t width = 0, height = 0;
        CHECK(nui_canvas_size(canvas, &width, &height) == NUI_OK && width >= 100);
        w.close();
        CHECK(!nui_object_is_alive(raw) && life->held() == 0);
    });
}

// Pas de `? :` : MSVC y copierait l'application, ce qu'elle interdit.
static Application create(const std::string &id) {
    if (native) return Application(id);
    return test_application(id);
}

struct Scenario {
    const char *name;
    void (*run)(Application &);
};
static const Scenario scenarios[] = {
    {"fenetres", windows},    {"fermeture", closing}, {"widgets", widgets}, {"evenements", events}, {"commandes", actions}, {"erreurs", errors},
    {"propriete", ownership}, {"rappels", callbacks}, {"threads", threads}, {"services", services}, {"dialogues", dialogs},
    {"composants", components},
};

static std::size_t done;
static int before;

// Une étape ; rend faux quand il n'y en a plus.
static bool step(Application &app) {
    const auto report = [] { std::cout << (failures == before ? "ok " : "ÉCHEC ") << scenario << "\n"; };
    std::function<void()> f;
    if (!next.empty()) {
        if (!next.front().ready()) return true;
        f = std::move(next.front().run);
        next.pop_front();
    } else {
        if (done) report();
        if (done == std::size(scenarios)) return false;
        const Scenario &s = scenarios[done++];
        scenario = s.name;
        before = failures;
        f = [&] { s.run(app); };
    }
    try {
        f();
    } catch (const std::exception &e) {
        failures++;
        std::cout << "  ÉCHEC " << scenario << " : exception " << e.what() << "\n";
    }
    return true;
}

int main(int argc, char **argv) {
    native = argc > 1 && std::string(argv[1]) == "natif";
    std::cout << std::unitbuf;
    before_application();
    for (int round = 0; round < (native ? 1 : 2); round++) {
        Log kept, pending, asked;
        std::optional<Label> survivor;
        try {
            const std::string id = "ax.ibr.nativeui.conformite";
            Application app = create(id);
            app.set_quit_on_last_window(false);
            done = 0;
            const auto create_last = [&] {
                survivor.emplace("survivant");
                Button cycle("se tient lui-même");
                cycle.on_clicked([cycle, &kept, life = kept.life] { kept.calls++; });
            };
            if (native) {
                // Une étape par battement, puis la dernière fenêtre.
                std::function<void()> closed;
                Timer t(100);
                t.on_timeout([&] {
                    if (step(app)) return;
                    t.stop();
                    create_last();
                    closed = last_window(app);
                });
                t.start();
                app.run();
                CHECK(closed != nullptr);
                if (closed) closed();
                FAILS(app.run(), NUI_ERROR_INVALID_STATE);
            } else {
                while (step(app)) settle(app);
                create_last();
                Timer t(1);
                t.on_timeout([&kept, life = kept.life] { kept.calls++; });
                t.start();
                show_message(nullptr, DialogKind::Info, "x", "", {{"OK"}}, [&asked, life = asked.life] { asked.calls++; });
            }
            scenario = "arret";
            post([&pending, life = pending.life] { pending.calls++; });
        } catch (const std::exception &e) {
            std::cout << "application : " << e.what() << "\n";
            return 2;
        }
        before = failures;
        CHECK(kept.calls == 0 && kept.held() == 0);
        CHECK(pending.calls == 0 && pending.held() == 0);
        CHECK(asked.calls == 0 && asked.held() == 0);
        CHECK(!survivor->is_alive() && !is_ui_thread());
        FAILS(survivor->set_text("x"), NUI_ERROR_NOT_INITIALIZED);
        std::cout << (failures == before ? "ok" : "ÉCHEC") << " arret\n";
    }
    if (failures) {
        std::cout << failures << " vérification(s) en échec\n";
        return 1;
    }
    std::cout << "Conforme.\n";
    return 0;
}

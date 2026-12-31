// NativeUI pour C++17 et suivants. Guide : docs/ffi/cpp.md.
//
// Tout tient dans ce fichier, au-dessus de l'interface C (nativeui.h) : rien de
// C++ ne traverse la bibliothèque, donc n'importe quel compilateur convient.
//
// - Un objet C++ est une référence partagée : le copier désigne le même widget.
// - Quand la dernière copie disparaît, le widget vit tant qu'un parent ou
//   l'écran le tient. Un widget placé n'a donc pas besoin d'être gardé.
// - Une erreur lève nui::Error. Une exception sortie d'un rappel arrête la
//   boucle et ressort de Application::run.
// - Tout s'appelle depuis le thread de l'interface, sauf nui::post.

#ifndef NATIVEUI_HPP
#define NATIVEUI_HPP

#include "nativeui.h"

#include <cstddef>
#include <cstdint>
#include <exception>
#include <filesystem>
#include <functional>
#include <initializer_list>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#if (defined(_MSVC_LANG) ? _MSVC_LANG : __cplusplus) < 201703L
#error "nativeui.hpp demande C++17 (/std:c++17 ou -std=c++17)"
#endif

namespace nui {

/// Placement d'un widget dans la place qu'on lui donne.
enum class Align : std::int32_t {
    Fill = NUI_ALIGN_FILL,
    Start = NUI_ALIGN_START,
    Center = NUI_ALIGN_CENTER,
    End = NUI_ALIGN_END,
};

/// Direction d'une disposition ou de volets.
enum class Orientation : std::int32_t {
    Horizontal = NUI_HORIZONTAL,
    Vertical = NUI_VERTICAL,
};

/// Rôle typographique d'un texte.
enum class TextStyle : std::int32_t {
    Body = NUI_TEXT_BODY,
    LargeTitle = NUI_TEXT_LARGE_TITLE,
    Title = NUI_TEXT_TITLE,
    Heading = NUI_TEXT_HEADING,
    Caption = NUI_TEXT_CAPTION,
    Numeric = NUI_TEXT_NUMERIC,
    Monospace = NUI_TEXT_MONOSPACE,
    Display = NUI_TEXT_DISPLAY,
    Strong = NUI_TEXT_STRONG,
};

/// Ton d'un texte, d'une icône ou d'un message.
enum class Tone : std::int32_t {
    Neutral = NUI_TONE_NEUTRAL,
    Accent = NUI_TONE_ACCENT,
    Success = NUI_TONE_SUCCESS,
    Warning = NUI_TONE_WARNING,
    Error = NUI_TONE_ERROR,
    Dim = NUI_TONE_DIM,
};

/// Apparence d'un bouton.
enum class ButtonStyle : std::int32_t {
    Standard = NUI_BUTTON_STANDARD,
    Accent = NUI_BUTTON_ACCENT,
    Flat = NUI_BUTTON_FLAT,
    Destructive = NUI_BUTTON_DESTRUCTIVE,
    Glass = NUI_BUTTON_GLASS,
    Link = NUI_BUTTON_LINK,
    Tonal = NUI_BUTTON_TONAL,
};

/// Rôle d'un bouton de dialogue.
enum class ButtonRole : std::int32_t {
    Normal = NUI_ROLE_NORMAL,
    Default = NUI_ROLE_DEFAULT,
    Destructive = NUI_ROLE_DESTRUCTIVE,
    Cancel = NUI_ROLE_CANCEL,
};

/// Gravité d'un message.
enum class DialogKind : std::int32_t {
    Info = NUI_DIALOG_INFO,
    Question = NUI_DIALOG_QUESTION,
    Warning = NUI_DIALOG_WARNING,
    Error = NUI_DIALOG_ERROR,
};

/// Ce que choisit un sélecteur de fichiers.
enum class FileDialogMode : std::int32_t {
    Open = NUI_FILE_OPEN,
    OpenMany = NUI_FILE_OPEN_MANY,
    Folder = NUI_FILE_FOLDER,
    Save = NUI_FILE_SAVE,
};

/// Apparence claire ou sombre.
enum class ColorScheme : std::int32_t {
    System = NUI_SCHEME_SYSTEM,
    Light = NUI_SCHEME_LIGHT,
    Dark = NUI_SCHEME_DARK,
};

/// Matériau voulu ; le système donne celui qu'il a.
enum class Material : std::int32_t {
    Solid = NUI_MATERIAL_SOLID,
    Glass = NUI_MATERIAL_GLASS,
    ClearGlass = NUI_MATERIAL_CLEAR_GLASS,
    Surface = NUI_MATERIAL_SURFACE,
    Sidebar = NUI_MATERIAL_SIDEBAR,
};

/// Rôle lu par les lecteurs d'écran.
enum class AccessibleRole : std::int32_t {
    Generic = NUI_ACCESSIBLE_GENERIC,
    Presentation = NUI_ACCESSIBLE_PRESENTATION,
    Group = NUI_ACCESSIBLE_GROUP,
    Button = NUI_ACCESSIBLE_BUTTON,
    Link = NUI_ACCESSIBLE_LINK,
    Image = NUI_ACCESSIBLE_IMAGE,
    Heading = NUI_ACCESSIBLE_HEADING,
    List = NUI_ACCESSIBLE_LIST,
    ListItem = NUI_ACCESSIBLE_LIST_ITEM,
    Alert = NUI_ACCESSIBLE_ALERT,
    Status = NUI_ACCESSIBLE_STATUS,
};

/// Une annonce attend, ou interrompt.
enum class Politeness : std::int32_t {
    Polite = NUI_POLITE,
    Assertive = NUI_ASSERTIVE,
};

/// Système.
enum class Platform : std::int32_t {
    Unknown = NUI_PLATFORM_UNKNOWN,
    Linux = NUI_PLATFORM_LINUX,
    Windows = NUI_PLATFORM_WINDOWS,
    Macos = NUI_PLATFORM_MACOS,
    Android = NUI_PLATFORM_ANDROID,
    Ios = NUI_PLATFORM_IOS,
    Headless = NUI_PLATFORM_HEADLESS,
};

/// Niveau de prise en charge.
enum class Support : std::int32_t {
    Unsupported = NUI_SUPPORT_NONE,
    Partial = NUI_SUPPORT_PARTIAL,
    Full = NUI_SUPPORT_FULL,
};

/// Ce qu'un système sait faire ou non.
enum class Capability : std::int32_t {
    MessageDialogs = NUI_CAPABILITY_MESSAGE_DIALOGS,
    FileDialogs = NUI_CAPABILITY_FILE_DIALOGS,
    ClipboardWrite = NUI_CAPABILITY_CLIPBOARD_WRITE,
    ClipboardRead = NUI_CAPABILITY_CLIPBOARD_READ,
    OpenUri = NUI_CAPABILITY_OPEN_URI,
    NativeBlur = NUI_CAPABILITY_NATIVE_BLUR,
    Notifications = NUI_CAPABILITY_NOTIFICATIONS,
    Trash = NUI_CAPABILITY_TRASH,
    RevealFile = NUI_CAPABILITY_REVEAL_FILE,
    WidgetBounds = NUI_CAPABILITY_WIDGET_BOUNDS,
    WindowCapture = NUI_CAPABILITY_WINDOW_CAPTURE,
    ContextMenus = NUI_CAPABILITY_CONTEXT_MENUS,
    FileDrop = NUI_CAPABILITY_FILE_DROP,
    WindowFocus = NUI_CAPABILITY_WINDOW_FOCUS,
    WidgetFocus = NUI_CAPABILITY_WIDGET_FOCUS,
    Accessibility = NUI_CAPABILITY_ACCESSIBILITY,
    Announcements = NUI_CAPABILITY_ANNOUNCEMENTS,
    SuspendResume = NUI_CAPABILITY_SUSPEND_RESUME,
};

/// Sorte de champ de saisie.
enum class LineEditKind : std::int32_t {
    Text = NUI_LINE_EDIT_TEXT,
    Password = NUI_LINE_EDIT_PASSWORD,
    Search = NUI_LINE_EDIT_SEARCH,
};

/// Bouton de la souris.
enum class PointerButton : std::int32_t {
    None = NUI_POINTER_BUTTON_NONE,
    Primary = NUI_POINTER_BUTTON_PRIMARY,
    Middle = NUI_POINTER_BUTTON_MIDDLE,
    Secondary = NUI_POINTER_BUTTON_SECONDARY,
};

/// Forme d'un choix.
enum class ChoiceKind : std::int32_t {
    Combo = NUI_CHOICE_COMBO,
    Segmented = NUI_CHOICE_SEGMENTED,
};

using Color = NuiColor;
using Rect = NuiRect;

/// Date du calendrier ; mois de 1 à 12, jour de 1 à 31.
struct Date {
    int year = 0;
    int month = 0;
    int day = 0;
    friend bool operator==(const Date &a, const Date &b) { return a.year == b.year && a.month == b.month && a.day == b.day; }
    friend bool operator!=(const Date &a, const Date &b) { return !(a == b); }
};

/// Souris, doigt ou stylet dans une Canvas, en pixels logiques.
struct PointerEvent {
    double x = 0;
    double y = 0;
    PointerButton button = PointerButton::None;
    /// 2 pour un double-clic.
    int clicks = 0;
};

/// Appel refusé, ou impossible sur ce système. `what()` dit pourquoi.
class Error : public std::runtime_error {
public:
    Error(NuiStatus code, const std::string &message) : std::runtime_error(message), code_(code) {}
    /// NUI_ERROR_UNSUPPORTED, NUI_ERROR_INVALID_HANDLE…
    NuiStatus code() const noexcept { return code_; }

private:
    NuiStatus code_;
};

namespace detail {

inline void check(NuiStatus status) {
    if (status != NUI_OK) throw Error(status, nui_last_error_message());
}

template <class T>
T *made(T *object) {
    if (!object) throw Error(nui_last_error(), nui_last_error_message());
    return object;
}

/// Une chaîne C s'arrêterait au premier octet nul : le refuser.
inline const char *text(const std::string &s) {
    if (s.find('\0') != std::string::npos) throw Error(NUI_ERROR_INVALID_ARGUMENT, "le texte contient un octet nul");
    return s.c_str();
}

/// Vide : absent.
inline const char *opt(const std::string &s) { return s.empty() ? nullptr : text(s); }

inline std::string take(char *owned) {
    struct Free {
        void operator()(char *s) const noexcept { nui_string_free(s); }
    };
    return std::unique_ptr<char, Free>(made(owned)).get();
}

template <class T, class F, class... A>
T get(F f, A... args) {
    T result{};
    check(f(args..., &result));
    return result;
}

inline std::optional<std::size_t> index(std::int64_t i) {
    return i == NUI_NO_INDEX ? std::nullopt : std::optional<std::size_t>(static_cast<std::size_t>(i));
}

inline std::int64_t index(std::optional<std::size_t> i) { return i ? static_cast<std::int64_t>(*i) : NUI_NO_INDEX; }

/// NativeUI attend des chemins en UTF-8 sous Windows, tels quels ailleurs.
inline std::string from_path(const std::filesystem::path &p) {
#ifdef _WIN32
    const auto s = p.u8string();
    return std::string(s.begin(), s.end());
#else
    return p.native();
#endif
}

inline std::filesystem::path to_path(const char *s) {
#if !defined(_WIN32)
    return std::filesystem::path(s);
#elif defined(__cpp_lib_char8_t)
    return std::filesystem::path(reinterpret_cast<const char8_t *>(s));
#else
    return std::filesystem::u8path(s);
#endif
}

inline std::vector<std::filesystem::path> paths(const NuiEvent &e) {
    std::vector<std::filesystem::path> r;
    for (std::size_t i = 0; i < e.path_count; i++) r.push_back(to_path(e.paths[i]));
    return r;
}

inline std::string string(const NuiEvent &e) { return e.text ? e.text : ""; }

inline std::vector<const char *> texts(const std::vector<std::string> &strings) {
    std::vector<const char *> r;
    for (const auto &s : strings) r.push_back(text(s));
    return r;
}

// Du thread de l'interface seulement.
inline NuiApplication *running = nullptr;
// Le système tient la boucle : plus personne n'attend l'exception d'un rappel.
inline bool external = false;
inline std::exception_ptr failure;
inline std::function<void(std::exception_ptr)> on_error;

/// Une exception ne traverse pas le C : on la garde pour Application::run, si le
/// programme ne la traite pas avant.
inline void fail() noexcept {
    if (on_error) {
        try {
            // Une copie : la fonction peut se remplacer.
            const auto f = on_error;
            return f(std::current_exception());
        } catch (...) {
            // Celle-ci arrêtera la boucle.
            if (external) std::terminate();
            if (!failure) failure = std::current_exception();
        }
    }
    if (external) std::terminate();
    if (!failure) failure = std::current_exception();
    if (running) nui_application_quit(running);
}

inline void rethrow() {
    if (failure) std::rethrow_exception(std::exchange(failure, nullptr));
}

/// Appelle `f` avec les données de l'événement, ou sans si elle n'en veut pas.
template <class F, class... A>
void call(F &f, A &&...args) {
    if constexpr (std::is_invocable_v<F &, A...>) {
        f(std::forward<A>(args)...);
    } else {
        static_assert(std::is_invocable_v<F &>, "ce rappel ne prend pas les données de cet événement");
        f();
    }
}

struct Nothing {
    template <class F>
    void operator()(F &f, const NuiEvent &) const { call(f); }
};
struct Text {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, string(e)); }
};
struct Checked {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, e.checked != 0); }
};
struct Value {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, e.value); }
};
struct Index {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, index(e.index)); }
};
struct Number {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, static_cast<std::size_t>(e.index)); }
};
struct Pixels {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, static_cast<int>(e.index)); }
};
struct Size {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, static_cast<int>(e.width), static_cast<int>(e.height)); }
};
struct Pointer {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const {
        call(f, PointerEvent{e.x, e.y, static_cast<PointerButton>(e.button), static_cast<int>(e.clicks)});
    }
};
struct Scroll {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, e.x, e.y); }
};
struct Day {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const {
        call(f, e.year ? std::optional<Date>(Date{e.year, e.month, e.day}) : std::nullopt);
    }
};
struct Paths {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, paths(e)); }
};
/// Validé : le texte. Annulé : rien.
struct Answer {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, e.index == 0 ? std::optional<std::string>(string(e)) : std::nullopt); }
};
struct OptionalText {
    template <class F>
    void operator()(F &f, const NuiEvent &e) const { call(f, e.text ? std::optional<std::string>(e.text) : std::nullopt); }
};

/// Une fonction C++ confiée à NativeUI, qui la rend par `drop`, une seule fois.
template <class Decode, class F>
struct Slot {
    F f;
    static void run(const NuiEvent *event, void *data) noexcept {
        try {
            Decode{}(static_cast<Slot *>(data)->f, *event);
        } catch (...) {
            fail();
        }
    }
    static void drop(void *data) noexcept { delete static_cast<Slot *>(data); }
};

/// `install` reçoit le rappel, ses données et leur destructeur : à elle de les
/// donner à une fonction C, qui les libère même si elle échoue.
template <class Decode, class F, class Install>
auto give(F &&f, Install install) {
    using S = Slot<Decode, std::decay_t<F>>;
    auto slot = std::make_unique<S>(S{std::forward<F>(f)});
    return install(&S::run, static_cast<void *>(slot.release()), &S::drop);
}

} // namespace detail

/// Abonnement à un événement. Le laisser disparaître n'arrête rien : il dure
/// autant que l'objet écouté. Voir ScopedConnection.
class Connection {
public:
    Connection() = default;
    explicit Connection(NuiConnection *c) : c_(c) {}
    /// Sans effet s'il est déjà terminé.
    void disconnect() noexcept {
        if (c_) nui_connection_disconnect(std::exchange(c_, nullptr));
    }

private:
    NuiConnection *c_ = nullptr;
};

/// Abonnement qui s'arrête avec sa portée : pour un rappel qui désigne un objet
/// plus éphémère que le widget.
class ScopedConnection {
public:
    ScopedConnection() = default;
    ScopedConnection(Connection c) : c_(c) {}
    ScopedConnection(ScopedConnection &&other) noexcept : c_(std::exchange(other.c_, Connection())) {}
    ScopedConnection &operator=(ScopedConnection &&other) noexcept {
        if (this != &other) {
            c_.disconnect();
            c_ = std::exchange(other.c_, Connection());
        }
        return *this;
    }
    ~ScopedConnection() { c_.disconnect(); }
    /// Se désabonne avant la fin de la portée.
    void disconnect() noexcept { c_.disconnect(); }

private:
    Connection c_;
};

/// Tout objet de NativeUI, sauf l'application.
class Object {
public:
    /// Vrai tant que le widget, la fenêtre ou le minuteur existe.
    bool is_alive() const noexcept { return nui_object_is_alive(handle()) != 0; }
    /// Détruit l'objet et son contenu maintenant. D'ordinaire, inutile.
    void destroy() { detail::check(nui_object_destroy(handle())); }
    /// Le handle C, pour ce que cette interface ne couvre pas. Reste à NativeUI.
    NuiObject *handle() const noexcept { return h_.get(); }
    /// L'objet n'existe plus.
    template <class F>
    Connection on_destroyed(F &&f) { return on<detail::Nothing>(NUI_EVENT_DESTROYED, std::forward<F>(f)); }

    friend bool operator==(const Object &a, const Object &b) noexcept { return a.h_ == b.h_; }
    friend bool operator!=(const Object &a, const Object &b) noexcept { return !(a == b); }

protected:
    template <class T>
    explicit Object(T *created) : h_(NUI_OBJECT(detail::made(created)), [](NuiObject *h) { nui_object_release(h); }) {}

    template <class T>
    T *as() const noexcept { return reinterpret_cast<T *>(h_.get()); }

    template <class Decode, class F>
    Connection on(NuiEventType kind, F &&f) {
        return Connection(detail::made(detail::give<Decode>(
            std::forward<F>(f), [&](auto... slot) { return nui_object_connect(handle(), kind, slot...); })));
    }

private:
    std::shared_ptr<NuiObject> h_;
};

/// Menu, à donner à une fenêtre, à un bouton ou à un widget, qui en prennent
/// une copie. Le choix d'une commande émet `on_action` sur eux.
class Menu : public Object {
public:
    explicit Menu(const std::string &title = "") : Object(nui_menu_create(detail::text(title))) {}
    /// `icon` : nom commun, ou vide. `shortcut` : « Primary+S », ou vide.
    Menu &add_item(const std::string &id, const std::string &title, const std::string &icon = "", const std::string &shortcut = "") {
        detail::check(nui_menu_add_item(menu(), detail::text(id), detail::text(title), detail::opt(icon), detail::opt(shortcut)));
        return *this;
    }
    Menu &add_separator() {
        detail::check(nui_menu_add_separator(menu()));
        return *this;
    }
    Menu &add_submenu(const Menu &submenu) {
        detail::check(nui_menu_add_submenu(menu(), submenu.menu()));
        return *this;
    }
    void set_enabled(const std::string &id, bool enabled) { detail::check(nui_menu_set_enabled(menu(), detail::text(id), enabled)); }
    void set_checked(const std::string &id, bool checked) { detail::check(nui_menu_set_checked(menu(), detail::text(id), checked)); }
    void set_destructive(const std::string &id, bool destructive) {
        detail::check(nui_menu_set_destructive(menu(), detail::text(id), destructive));
    }
    NuiMenu *menu() const noexcept { return as<NuiMenu>(); }
};

/// Minuteur. Sans copie, il bat jusqu'à son arrêt.
class Timer : public Object {
public:
    explicit Timer(std::uint32_t interval_ms) : Object(nui_timer_create(interval_ms)) {}
    void start() { detail::check(nui_timer_start(as<NuiTimer>())); }
    void stop() { detail::check(nui_timer_stop(as<NuiTimer>())); }
    void set_interval(std::uint32_t interval_ms) { detail::check(nui_timer_set_interval(as<NuiTimer>(), interval_ms)); }
    template <class F>
    Connection on_timeout(F &&f) { return on<detail::Nothing>(NUI_EVENT_TIMEOUT, std::forward<F>(f)); }
};

// ── Widgets ─────────────────────────────────────────────────────────────

/// Ce que tous les widgets savent faire.
class Widget : public Object {
public:
    NuiWidget *widget() const noexcept { return as<NuiWidget>(); }

    void remove_from_parent() { detail::check(nui_widget_remove_from_parent(widget())); }
    void set_visible(bool visible) { detail::check(nui_widget_set_visible(widget(), visible)); }
    void set_enabled(bool enabled) { detail::check(nui_widget_set_enabled(widget(), enabled)); }
    void set_tooltip(const std::string &tooltip) { detail::check(nui_widget_set_tooltip(widget(), detail::text(tooltip))); }
    void set_margins(int all) { set_margins(all, all, all, all); }
    void set_margins(int top, int right, int bottom, int left) {
        detail::check(nui_widget_set_margins(widget(), top, right, bottom, left));
    }
    /// Prend la place disponible.
    void set_expand(bool horizontal, bool vertical) { detail::check(nui_widget_set_expand(widget(), horizontal, vertical)); }
    void set_align(Align horizontal, Align vertical) {
        detail::check(nui_widget_set_align(widget(), static_cast<NuiAlign>(horizontal), static_cast<NuiAlign>(vertical)));
    }
    void set_minimum_size(int width, int height) { detail::check(nui_widget_set_minimum_size(widget(), width, height)); }
    void set_maximum_width(int width) { detail::check(nui_widget_set_maximum_width(widget(), width)); }
    void set_opacity(double opacity) { detail::check(nui_widget_set_opacity(widget(), opacity)); }
    /// Sans couleur : celle du système.
    void set_foreground(std::optional<Color> color) { detail::check(nui_widget_set_foreground(widget(), color ? &*color : nullptr)); }
    void set_background(std::optional<Color> color) { detail::check(nui_widget_set_background(widget(), color ? &*color : nullptr)); }
    void set_corner_radius(int pixels) { detail::check(nui_widget_set_corner_radius(widget(), pixels)); }
    void set_material(Material material) { detail::check(nui_widget_set_material(widget(), static_cast<NuiMaterial>(material))); }
    /// Nom pour les feuilles de style (`#nom`).
    void set_name(const std::string &name) { detail::check(nui_widget_set_name(widget(), detail::text(name))); }
    void set_class(const std::string &name, bool on = true) { detail::check(nui_widget_set_class(widget(), detail::text(name), on)); }
    /// Style propre à ce widget : « margin: 4; tone: dim ».
    void set_style(const std::string &style) { detail::check(nui_widget_set_style(widget(), detail::text(style))); }
    void focus() { detail::check(nui_widget_focus(widget())); }
    bool has_focus() const { return detail::get<NuiBool>(nui_widget_has_focus, widget()) != 0; }
    /// Place dans la fenêtre ; une erreur s'il n'est pas affiché.
    Rect bounds() const { return detail::get<Rect>(nui_widget_bounds, widget()); }
    void set_accessible_name(const std::string &name) { detail::check(nui_widget_set_accessible_name(widget(), detail::text(name))); }
    void set_accessible_description(const std::string &description) {
        detail::check(nui_widget_set_accessible_description(widget(), detail::text(description)));
    }
    void set_accessible_role(AccessibleRole role) {
        detail::check(nui_widget_set_accessible_role(widget(), static_cast<NuiAccessibleRole>(role)));
    }
    /// `label` nomme ce widget pour les lecteurs d'écran.
    void set_accessible_label(const Widget &label) { detail::check(nui_widget_set_accessible_label(widget(), label.widget())); }
    void set_context_menu(const Menu &menu) { detail::check(nui_widget_set_context_menu(widget(), menu.menu())); }
    void clear_context_menu() { detail::check(nui_widget_set_context_menu(widget(), nullptr)); }

    /// bool : le focus entre dans le widget, ou en sort.
    template <class F>
    Connection on_focus_changed(F &&f) { return on<detail::Checked>(NUI_EVENT_FOCUS_CHANGED, std::forward<F>(f)); }
    /// std::string : identifiant de la commande choisie dans son menu.
    template <class F>
    Connection on_action(F &&f) { return on<detail::Text>(NUI_EVENT_ACTION, std::forward<F>(f)); }

protected:
    using Object::Object;
};

/// Widget sur lequel on peut cliquer sans qu'il soit un bouton.
class Clickable : public Widget {
public:
    template <class F>
    Connection on_clicked(F &&f) { return on<detail::Nothing>(NUI_EVENT_CLICKED, std::forward<F>(f)); }

protected:
    using Widget::Widget;
};

class Label : public Clickable {
public:
    explicit Label(const std::string &text) : Clickable(nui_label_create(detail::text(text))) {}
    Label(const std::string &text, TextStyle style) : Label(text) { set_text_style(style); }
    void set_text(const std::string &text) { detail::check(nui_label_set_text(label(), detail::text(text))); }
    std::string text() const { return detail::take(nui_label_text(label())); }
    void set_text_style(TextStyle style) { detail::check(nui_label_set_style(label(), static_cast<NuiTextStyle>(style))); }
    void set_tone(Tone tone) { detail::check(nui_label_set_tone(label(), static_cast<NuiTone>(tone))); }
    void set_wrap(bool wrap) { detail::check(nui_label_set_wrap(label(), wrap)); }
    /// Coupe un texte trop long par des points de suspension.
    void set_elided(bool elided) { detail::check(nui_label_set_elided(label(), elided)); }

private:
    NuiLabel *label() const noexcept { return as<NuiLabel>(); }
};

class Button : public Clickable {
public:
    explicit Button(const std::string &text) : Clickable(nui_button_create(detail::text(text))) {}
    Button(const std::string &text, ButtonStyle style) : Button(text) { set_button_style(style); }
    /// Vide : l'icône seule ; donner alors un nom accessible.
    void set_text(const std::string &text) { detail::check(nui_button_set_text(button(), detail::text(text))); }
    /// Nom commun : « save », « folder-open »…
    void set_icon(const std::string &name) { detail::check(nui_button_set_icon(button(), detail::text(name))); }
    void set_button_style(ButtonStyle style) { detail::check(nui_button_set_style(button(), static_cast<NuiButtonStyle>(style))); }
    void set_checked(bool checked) { detail::check(nui_button_set_checked(button(), checked)); }
    void set_menu(const Menu &menu) { detail::check(nui_button_set_menu(button(), menu.menu())); }
    void clear_menu() { detail::check(nui_button_set_menu(button(), nullptr)); }

private:
    NuiButton *button() const noexcept { return as<NuiButton>(); }
};

class LineEdit : public Widget {
public:
    explicit LineEdit(LineEditKind kind = LineEditKind::Text) : Widget(nui_line_edit_create(static_cast<NuiLineEditKind>(kind))) {}
    void set_text(const std::string &text) { detail::check(nui_line_edit_set_text(edit(), detail::text(text))); }
    std::string text() const { return detail::take(nui_line_edit_text(edit())); }
    void set_placeholder(const std::string &text) { detail::check(nui_line_edit_set_placeholder(edit(), detail::text(text))); }
    /// std::string : le nouveau texte.
    template <class F>
    Connection on_text_changed(F &&f) { return on<detail::Text>(NUI_EVENT_TEXT_CHANGED, std::forward<F>(f)); }
    /// Touche Entrée.
    template <class F>
    Connection on_activated(F &&f) { return on<detail::Nothing>(NUI_EVENT_ACTIVATED, std::forward<F>(f)); }

private:
    NuiLineEdit *edit() const noexcept { return as<NuiLineEdit>(); }
};

/// Zone de texte ; `code` : police à chasse fixe.
class TextEdit : public Widget {
public:
    explicit TextEdit(bool code = false) : Widget(nui_text_edit_create(code)) {}
    void set_text(const std::string &text) { detail::check(nui_text_edit_set_text(edit(), detail::text(text))); }
    std::string text() const { return detail::take(nui_text_edit_text(edit())); }
    void set_wrap(bool wrap) { detail::check(nui_text_edit_set_wrap(edit(), wrap)); }
    template <class F>
    Connection on_text_changed(F &&f) { return on<detail::Text>(NUI_EVENT_TEXT_CHANGED, std::forward<F>(f)); }

private:
    NuiTextEdit *edit() const noexcept { return as<NuiTextEdit>(); }
};

class CheckBox : public Widget {
public:
    explicit CheckBox(const std::string &text, bool checked = false) : Widget(nui_check_box_create(detail::text(text), checked)) {}
    void set_text(const std::string &text) { detail::check(nui_check_box_set_text(box(), detail::text(text))); }
    void set_checked(bool checked) { detail::check(nui_check_box_set_checked(box(), checked)); }
    bool is_checked() const { return detail::get<NuiBool>(nui_check_box_is_checked, box()) != 0; }
    /// bool : cochée.
    template <class F>
    Connection on_toggled(F &&f) { return on<detail::Checked>(NUI_EVENT_TOGGLED, std::forward<F>(f)); }

private:
    NuiCheckBox *box() const noexcept { return as<NuiCheckBox>(); }
};

class Switch : public Widget {
public:
    explicit Switch(bool checked = false) : Widget(nui_switch_create(checked)) {}
    void set_checked(bool checked) { detail::check(nui_switch_set_checked(as<NuiSwitch>(), checked)); }
    bool is_checked() const { return detail::get<NuiBool>(nui_switch_is_checked, as<NuiSwitch>()) != 0; }
    template <class F>
    Connection on_toggled(F &&f) { return on<detail::Checked>(NUI_EVENT_TOGGLED, std::forward<F>(f)); }
};

class Slider : public Widget {
public:
    Slider(double min, double max, double step) : Widget(nui_slider_create(min, max, step)) {}
    void set_range(double min, double max, double step) { detail::check(nui_slider_set_range(as<NuiSlider>(), min, max, step)); }
    void set_value(double value) { detail::check(nui_slider_set_value(as<NuiSlider>(), value)); }
    double value() const { return detail::get<double>(nui_slider_value, as<NuiSlider>()); }
    template <class F>
    Connection on_value_changed(F &&f) { return on<detail::Value>(NUI_EVENT_VALUE_CHANGED, std::forward<F>(f)); }
};

class NumberField : public Widget {
public:
    NumberField(double min, double max, double step) : Widget(nui_number_field_create(min, max, step)) {}
    void set_range(double min, double max, double step) { detail::check(nui_number_field_set_range(field(), min, max, step)); }
    void set_value(double value) { detail::check(nui_number_field_set_value(field(), value)); }
    double value() const { return detail::get<double>(nui_number_field_value, field()); }
    /// Chiffres après la virgule.
    void set_digits(std::uint32_t digits) { detail::check(nui_number_field_set_digits(field(), digits)); }
    template <class F>
    Connection on_value_changed(F &&f) { return on<detail::Value>(NUI_EVENT_VALUE_CHANGED, std::forward<F>(f)); }

private:
    NuiNumberField *field() const noexcept { return as<NuiNumberField>(); }
};

/// Liste déroulante, ou segments.
class Choice : public Widget {
public:
    explicit Choice(const std::vector<std::string> &items, ChoiceKind kind = ChoiceKind::Combo)
        : Widget(nui_choice_create(static_cast<NuiChoiceKind>(kind), detail::texts(items).data(), items.size())) {}
    void set_items(const std::vector<std::string> &items) {
        detail::check(nui_choice_set_items(as<NuiChoice>(), detail::texts(items).data(), items.size()));
    }
    void set_current(std::optional<std::size_t> index) { detail::check(nui_choice_set_current(as<NuiChoice>(), detail::index(index))); }
    std::optional<std::size_t> current() const { return detail::index(detail::get<std::int64_t>(nui_choice_current, as<NuiChoice>())); }
    /// std::optional<std::size_t> : l'élément choisi.
    template <class F>
    Connection on_selection_changed(F &&f) { return on<detail::Index>(NUI_EVENT_SELECTION_CHANGED, std::forward<F>(f)); }
};

/// Une ligne de liste ; sous-titre et icône facultatifs.
struct ListItem {
    std::string title;
    std::string subtitle = {};
    std::string icon = {};
};

class List : public Widget {
public:
    List() : Widget(nui_list_create()) {}
    /// Ajoute une ligne à la fin.
    void add(const ListItem &item) { insert(count(), item); }
    void insert(std::size_t index, const ListItem &item) {
        detail::check(nui_list_insert(list(), index, detail::text(item.title), detail::opt(item.subtitle), detail::opt(item.icon)));
    }
    void set(std::size_t index, const ListItem &item) {
        detail::check(nui_list_set(list(), index, detail::text(item.title), detail::opt(item.subtitle), detail::opt(item.icon)));
    }
    /// Remplace toutes les lignes ; celles qui ne changent pas gardent leur affichage.
    void set_titles(const std::vector<std::string> &titles) {
        detail::check(nui_list_set_titles(list(), detail::texts(titles).data(), titles.size()));
    }
    void remove(std::size_t index, std::size_t count = 1) { detail::check(nui_list_remove(list(), index, count)); }
    /// Retire toutes les lignes.
    void clear() { set_titles({}); }
    std::size_t count() const { return detail::get<std::size_t>(nui_list_count, list()); }
    void set_current(std::optional<std::size_t> index) { detail::check(nui_list_set_current(list(), detail::index(index))); }
    std::optional<std::size_t> current() const { return detail::index(detail::get<std::int64_t>(nui_list_current, list())); }
    template <class F>
    Connection on_selection_changed(F &&f) { return on<detail::Index>(NUI_EVENT_SELECTION_CHANGED, std::forward<F>(f)); }

private:
    NuiList *list() const noexcept { return as<NuiList>(); }
};

class DatePicker : public Widget {
public:
    DatePicker() : Widget(nui_date_picker_create()) {}
    void set_date(std::optional<Date> date) {
        const Date d = date.value_or(Date{});
        detail::check(nui_date_picker_set_date(as<NuiDatePicker>(), d.year, d.month, d.day));
    }
    std::optional<Date> date() const {
        Date d;
        detail::check(nui_date_picker_date(as<NuiDatePicker>(), &d.year, &d.month, &d.day));
        return d.year ? std::optional<Date>(d) : std::nullopt;
    }
    /// std::optional<Date>.
    template <class F>
    Connection on_date_changed(F &&f) { return on<detail::Day>(NUI_EVENT_DATE_CHANGED, std::forward<F>(f)); }
};

class ProgressBar : public Widget {
public:
    ProgressBar() : Widget(nui_progress_bar_create()) {}
    /// De 0 à 1.
    void set_value(double value) { detail::check(nui_progress_bar_set_value(as<NuiProgressBar>(), value)); }
};

class Spinner : public Widget {
public:
    Spinner() : Widget(nui_spinner_create()) {}
    void set_active(bool active) { detail::check(nui_spinner_set_active(as<NuiSpinner>(), active)); }
};

class Icon : public Clickable {
public:
    explicit Icon(const std::string &name, int size = 16) : Clickable(nui_icon_create(detail::text(name), size)) {}
    void set_tone(Tone tone) { detail::check(nui_icon_set_tone(as<NuiIcon>(), static_cast<NuiTone>(tone))); }
};

class Badge : public Clickable {
public:
    explicit Badge(const std::string &text, Tone tone = Tone::Neutral) : Clickable(nui_badge_create(detail::text(text), static_cast<NuiTone>(tone))) {}
    void set(const std::string &text, Tone tone) { detail::check(nui_badge_set(as<NuiBadge>(), detail::text(text), static_cast<NuiTone>(tone))); }
};

class Image : public Clickable {
public:
    Image() : Clickable(nui_image_create()) {}
    /// Quatre octets par pixel, ligne par ligne, sans marge. Copiés.
    void set_rgba(std::uint32_t width, std::uint32_t height, const std::vector<std::uint8_t> &pixels) {
        detail::check(nui_image_set_rgba(as<NuiImage>(), width, height, pixels.data(), pixels.size()));
    }
};

class InfoBar : public Widget {
public:
    InfoBar(const std::string &title, const std::string &message, Tone tone = Tone::Neutral)
        : Widget(nui_info_bar_create(detail::text(title), detail::text(message), static_cast<NuiTone>(tone))) {}
    void set_text(const std::string &message) { detail::check(nui_info_bar_set_text(as<NuiInfoBar>(), detail::text(message))); }
    /// Son bouton, qui émet `on_action`.
    void set_action(const std::string &id, const std::string &title) {
        detail::check(nui_info_bar_set_action(as<NuiInfoBar>(), detail::text(id), detail::text(title)));
    }
    void set_closable(bool closable) { detail::check(nui_info_bar_set_closable(as<NuiInfoBar>(), closable)); }
    template <class F>
    Connection on_closed(F &&f) { return on<detail::Nothing>(NUI_EVENT_CLOSED, std::forward<F>(f)); }
};

class Separator : public Widget {
public:
    Separator() : Widget(nui_separator_create()) {}
};

// ── Composants dessinés ─────────────────────────────────────────────────

/// Dessin d'une Canvas. Un tracé se compose (`rect`, `move_to`…), puis `paint` le
/// peint et en commence un autre. En pixels logiques, depuis le coin haut gauche.
class Drawing : public Object {
public:
    Drawing() : Object(nui_drawing_create()) {}
    Drawing &clear() { return done(nui_drawing_clear(drawing())); }
    /// Commence une ligne.
    Drawing &move_to(double x, double y) { return done(nui_drawing_move_to(drawing(), x, y)); }
    Drawing &line_to(double x, double y) { return done(nui_drawing_line_to(drawing(), x, y)); }
    /// Courbe de Bézier jusqu'à (x, y), par deux points de contrôle.
    Drawing &cubic_to(double x1, double y1, double x2, double y2, double x, double y) {
        return done(nui_drawing_cubic_to(drawing(), x1, y1, x2, y2, x, y));
    }
    /// Arc de cercle, relié à ce qui précède. En radians : 0 à droite, dans le sens
    /// des aiguilles d'une montre.
    Drawing &arc(double center_x, double center_y, double radius, double start, double sweep) {
        return done(nui_drawing_arc(drawing(), center_x, center_y, radius, start, sweep));
    }
    /// Relie le dernier point au premier.
    Drawing &close_path() { return done(nui_drawing_close_path(drawing())); }
    /// `radius` : rayon des coins.
    Drawing &rect(double x, double y, double width, double height, double radius = 0) {
        return done(nui_drawing_rect(drawing(), x, y, width, height, radius));
    }
    Drawing &circle(double center_x, double center_y, double radius) {
        return done(nui_drawing_circle(drawing(), center_x, center_y, radius));
    }
    /// Peint l'intérieur et le trait du tracé ; std::nullopt : sans.
    Drawing &paint(std::optional<Color> fill, std::optional<Color> stroke = std::nullopt, double stroke_width = 1) {
        return done(nui_drawing_paint(drawing(), fill ? &*fill : nullptr, stroke ? &*stroke : nullptr, stroke_width));
    }
    /// Écrit une ligne dans la police de l'interface. `horizontal` et `vertical` : ce
    /// que (x, y) désigne dans le texte, son début, son milieu ou sa fin.
    Drawing &text(double x, double y, const std::string &content, double size, Color color, bool bold = false,
                  Align horizontal = Align::Start, Align vertical = Align::Center) {
        return done(nui_drawing_text(drawing(), x, y, detail::text(content), size, bold, &color, static_cast<NuiAlign>(horizontal),
                                     static_cast<NuiAlign>(vertical)));
    }
    /// Limite la suite du dessin à un rectangle, jusqu'à `pop_clip`.
    Drawing &push_clip(double x, double y, double width, double height) {
        return done(nui_drawing_push_clip(drawing(), x, y, width, height));
    }
    Drawing &pop_clip() { return done(nui_drawing_pop_clip(drawing())); }
    NuiDrawing *drawing() const noexcept { return as<NuiDrawing>(); }

private:
    Drawing &done(NuiStatus status) {
        detail::check(status);
        return *this;
    }
};

/// Surface dessinée par le programme : de quoi écrire son propre widget.
///
///     class Gauge : public nui::Canvas {
///     public:
///         explicit Gauge(double value) : value_(std::make_shared<double>(value)) {
///             on_measure([](int) { return std::pair(120, 24); });
///             on_paint([value = value_](nui::Drawing &d, int width, int height) {
///                 d.rect(0, 0, width * *value, height, 4).paint(nui::Color{53, 132, 228, 255});
///             });
///         }
///         void set_value(double value) { *value_ = value; update(); }
///     private:
///         std::shared_ptr<double> value_;
///     };
///
/// Une copie désigne la même surface : ce que lisent les fonctions se partage, comme
/// `value_` ici. Ne pas y capturer `this`, qui peut disparaître avant la surface.
/// Provisoire, comme toute l'interface 0.x.
class Canvas : public Widget {
public:
    Canvas() : Widget(nui_canvas_create()), state_(std::make_shared<State>()) {
        state_->canvas = as<NuiCanvas>();
        on<detail::Nothing>(NUI_EVENT_RESIZED, [state = state_] { refresh(state); });
    }

    /// `f(dessin, largeur, hauteur)` dessine le contenu. Appelée quand la taille change
    /// et par `update`.
    void on_paint(std::function<void(Drawing &, int, int)> f) {
        state_->paint = std::move(f);
        update();
    }
    /// `f(largeur actuelle)` rend la largeur et la hauteur dont le contenu a besoin. La
    /// largeur rendue ne doit pas dépendre de celle reçue.
    void on_measure(std::function<std::pair<int, int>(int)> f) {
        state_->measure = std::move(f);
        update();
    }
    /// Mesure et dessine à nouveau : à appeler quand le contenu change.
    void update() { refresh(state_); }
    /// Largeur et hauteur ; 0 tant que la surface n'est pas à l'écran.
    std::pair<int, int> size() const { return size_of(as<NuiCanvas>()); }

    /// Bouton enfoncé, ou doigt posé : PointerEvent.
    template <class F>
    Connection on_pointer_down(F &&f) { return on<detail::Pointer>(NUI_EVENT_POINTER_DOWN, std::forward<F>(f)); }
    /// Déplacement, bouton enfoncé ou non : PointerEvent.
    template <class F>
    Connection on_pointer_moved(F &&f) { return on<detail::Pointer>(NUI_EVENT_POINTER_MOVED, std::forward<F>(f)); }
    template <class F>
    Connection on_pointer_up(F &&f) { return on<detail::Pointer>(NUI_EVENT_POINTER_UP, std::forward<F>(f)); }
    /// Le pointeur entre dans la surface : PointerEvent.
    template <class F>
    Connection on_pointer_entered(F &&f) { return on<detail::Pointer>(NUI_EVENT_POINTER_ENTERED, std::forward<F>(f)); }
    /// Le pointeur sort de la surface.
    template <class F>
    Connection on_pointer_left(F &&f) { return on<detail::Nothing>(NUI_EVENT_POINTER_LEFT, std::forward<F>(f)); }
    /// Geste interrompu : `on_pointer_up` ne viendra pas.
    template <class F>
    Connection on_pointer_cancelled(F &&f) { return on<detail::Nothing>(NUI_EVENT_POINTER_CANCELLED, std::forward<F>(f)); }
    /// Molette ou défilement : deux nombres, en pixels.
    template <class F>
    Connection on_scrolled(F &&f) { return on<detail::Scroll>(NUI_EVENT_SCROLLED, std::forward<F>(f)); }
    /// Touche qui n'écrit rien, ou raccourci : « Left », « Primary+C ».
    template <class F>
    Connection on_key_pressed(F &&f) { return on<detail::Text>(NUI_EVENT_KEY_PRESSED, std::forward<F>(f)); }
    /// Texte tapé, déjà composé.
    template <class F>
    Connection on_text_input(F &&f) { return on<detail::Text>(NUI_EVENT_TEXT_INPUT, std::forward<F>(f)); }
    /// Autre thème du système ; vrai s'il est sombre.
    template <class F>
    Connection on_appearance_changed(F &&f) { return on<detail::Checked>(NUI_EVENT_APPEARANCE_CHANGED, std::forward<F>(f)); }

    NuiCanvas *canvas() const noexcept { return as<NuiCanvas>(); }

private:
    // Tenu par la surface elle-même : le handle nu évite qu'elle se retienne.
    struct State {
        NuiCanvas *canvas = nullptr;
        Drawing drawing;
        std::function<void(Drawing &, int, int)> paint;
        std::function<std::pair<int, int>(int)> measure;
        std::optional<std::pair<int, int>> measured;
    };

    static std::pair<int, int> size_of(NuiCanvas *canvas) {
        std::int32_t width = 0, height = 0;
        detail::check(nui_canvas_size(canvas, &width, &height));
        return {width, height};
    }

    // Des copies : ces fonctions peuvent se remplacer, ou détruire la surface.
    static void refresh(const std::shared_ptr<State> &shared) {
        const auto s = shared;
        const auto [width, height] = size_of(s->canvas);
        if (const auto measure = s->measure) {
            const auto need = measure(width);
            if (s->measured != need) {
                s->measured = need;
                detail::check(nui_widget_set_minimum_size(NUI_WIDGET(s->canvas), need.first, need.second));
            }
        }
        const auto paint = s->paint;
        if (!paint || width == 0 || height == 0) return;
        s->drawing.clear();
        paint(s->drawing, width, height);
        detail::check(nui_canvas_set_drawing(s->canvas, s->drawing.drawing()));
    }

    std::shared_ptr<State> state_;
};

// ── Dispositions et conteneurs ──────────────────────────────────────────

/// Plusieurs widgets, à la suite. Voir aussi Column et Row.
class Layout : public Clickable {
public:
    explicit Layout(Orientation direction) : Clickable(nui_layout_create(static_cast<NuiOrientation>(direction))) {}
    /// Passe à la ligne quand la largeur manque.
    static Layout flow(int item_width) { return Layout(nui_layout_create_flow(item_width)); }
    /// Les uns sur les autres.
    static Layout overlay() { return Layout(nui_layout_create_overlay()); }

    /// Un widget placé ailleurs est déplacé.
    Layout &add(const Widget &child) {
        detail::check(nui_layout_add(layout(), child.widget()));
        return *this;
    }
    void insert(std::size_t index, const Widget &child) { detail::check(nui_layout_insert(layout(), index, child.widget())); }
    /// Un espace qui prend toute la place libre.
    Layout &add_stretch() {
        detail::check(nui_layout_add_stretch(layout()));
        return *this;
    }
    Layout &add_spacing(int pixels) {
        detail::check(nui_layout_add_spacing(layout(), pixels));
        return *this;
    }
    void set_spacing(int pixels) { detail::check(nui_layout_set_spacing(layout(), pixels)); }
    void set_homogeneous(bool homogeneous) { detail::check(nui_layout_set_homogeneous(layout(), homogeneous)); }
    std::size_t count() const { return detail::get<std::size_t>(nui_layout_count, layout()); }
    /// Détruit tout son contenu, même ce dont il reste une copie.
    void clear() { detail::check(nui_layout_clear(layout())); }

protected:
    explicit Layout(NuiLayout *created) : Clickable(created) {}
    NuiLayout *layout() const noexcept { return as<NuiLayout>(); }
    void fill(std::initializer_list<Widget> children) {
        for (const auto &c : children) add(c);
    }
};

/// Les uns sous les autres : `nui::Column{titre, champ, bouton}`.
class Column : public Layout {
public:
    Column() : Layout(Orientation::Vertical) {}
    Column(std::initializer_list<Widget> children) : Column() { fill(children); }
};

/// Côte à côte.
class Row : public Layout {
public:
    Row() : Layout(Orientation::Horizontal) {}
    Row(std::initializer_list<Widget> children) : Row() { fill(children); }
};

class Grid : public Clickable {
public:
    Grid() : Clickable(nui_grid_create()) {}
    Grid &set(const Widget &child, int row, int column, int row_span = 1, int column_span = 1) {
        detail::check(nui_grid_set(as<NuiGrid>(), child.widget(), row, column, row_span, column_span));
        return *this;
    }
    void set_spacing(int rows, int columns) { detail::check(nui_grid_set_spacing(as<NuiGrid>(), rows, columns)); }
    /// Détruit tout son contenu, même ce dont il reste une copie.
    void clear() { detail::check(nui_grid_clear(as<NuiGrid>())); }
};

class Card : public Clickable {
public:
    Card() : Clickable(nui_card_create()) {}
    explicit Card(const Widget &child) : Card() { set_child(child); }
    void set_child(const Widget &child) { detail::check(nui_card_set_child(as<NuiCard>(), child.widget())); }
    void set_padding(int pixels) { detail::check(nui_card_set_padding(as<NuiCard>(), pixels)); }
};

class ScrollArea : public Widget {
public:
    ScrollArea() : Widget(nui_scroll_area_create()) {}
    explicit ScrollArea(const Widget &child) : ScrollArea() { set_child(child); }
    void set_child(const Widget &child) { detail::check(nui_scroll_area_set_child(as<NuiScrollArea>(), child.widget())); }
    void scroll_to(double offset) { detail::check(nui_scroll_area_scroll_to(as<NuiScrollArea>(), offset)); }
    /// Reste en bas quand le contenu grandit.
    void set_follow_end(bool follow) { detail::check(nui_scroll_area_set_follow_end(as<NuiScrollArea>(), follow)); }
};

class Expander : public Widget {
public:
    explicit Expander(const std::string &title) : Widget(nui_expander_create(detail::text(title))) {}
    void set_child(const Widget &child) { detail::check(nui_expander_set_child(as<NuiExpander>(), child.widget())); }
    void set_expanded(bool expanded) { detail::check(nui_expander_set_expanded(as<NuiExpander>(), expanded)); }
    bool is_expanded() const { return detail::get<NuiBool>(nui_expander_is_expanded, as<NuiExpander>()) != 0; }
    template <class F>
    Connection on_toggled(F &&f) { return on<detail::Checked>(NUI_EVENT_TOGGLED, std::forward<F>(f)); }
};

/// Des pages, une seule visible.
class Stack : public Widget {
public:
    Stack() : Widget(nui_stack_create()) {}
    void add(const Widget &page) { detail::check(nui_stack_add(as<NuiStack>(), page.widget())); }
    void set_current(std::size_t index) { detail::check(nui_stack_set_current(as<NuiStack>(), index)); }
    std::optional<std::size_t> current() const { return detail::index(detail::get<std::int64_t>(nui_stack_current, as<NuiStack>())); }
};

class Tabs : public Widget {
public:
    Tabs() : Widget(nui_tabs_create()) {}
    void add(const Widget &page, const std::string &title, const std::string &icon = "", bool closable = false) {
        detail::check(nui_tabs_add(tabs(), page.widget(), detail::text(title), detail::opt(icon), closable));
    }
    void remove(std::size_t index) { detail::check(nui_tabs_remove(tabs(), index)); }
    void set_title(std::size_t index, const std::string &title) { detail::check(nui_tabs_set_title(tabs(), index, detail::text(title))); }
    void set_modified(std::size_t index, bool modified) { detail::check(nui_tabs_set_modified(tabs(), index, modified)); }
    void set_current(std::size_t index) { detail::check(nui_tabs_set_current(tabs(), index)); }
    std::optional<std::size_t> current() const { return detail::index(detail::get<std::int64_t>(nui_tabs_current, tabs())); }
    std::size_t count() const { return detail::get<std::size_t>(nui_tabs_count, tabs()); }
    /// std::optional<std::size_t>. Émis aussi quand le programme change d'onglet.
    template <class F>
    Connection on_selection_changed(F &&f) { return on<detail::Index>(NUI_EVENT_SELECTION_CHANGED, std::forward<F>(f)); }
    /// std::size_t : l'onglet à fermer, avec `remove`.
    template <class F>
    Connection on_tab_close_requested(F &&f) { return on<detail::Number>(NUI_EVENT_TAB_CLOSE_REQUESTED, std::forward<F>(f)); }

private:
    NuiTabs *tabs() const noexcept { return as<NuiTabs>(); }
};

/// Deux volets séparés par une poignée.
class Splitter : public Widget {
public:
    Splitter(Orientation direction, const Widget &start, const Widget &end)
        : Widget(nui_splitter_create(static_cast<NuiOrientation>(direction), start.widget(), end.widget())) {}
    /// `keep_end` : c'est le second volet qui garde sa taille.
    void set_position(int pixels, bool keep_end = false) { detail::check(nui_splitter_set_position(as<NuiSplitter>(), pixels, keep_end)); }
    int position() const { return detail::get<std::int32_t>(nui_splitter_position, as<NuiSplitter>()); }
    /// int : taille du volet gardé.
    template <class F>
    Connection on_split_moved(F &&f) { return on<detail::Pixels>(NUI_EVENT_SPLIT_MOVED, std::forward<F>(f)); }
};

// ── Fenêtres ────────────────────────────────────────────────────────────

/// Fenêtre. Affichée, elle vit jusqu'à sa fermeture, même sans copie.
class Window : public Widget {
public:
    explicit Window(const std::string &title) : Widget(nui_window_create(detail::text(title))) {}
    void set_title(const std::string &title) { detail::check(nui_window_set_title(window(), detail::text(title))); }
    void set_subtitle(const std::string &subtitle) { detail::check(nui_window_set_subtitle(window(), detail::text(subtitle))); }
    void resize(int width, int height) { detail::check(nui_window_resize(window(), width, height)); }
    void set_minimum_size(int width, int height) { detail::check(nui_window_set_minimum_size(window(), width, height)); }
    void set_child(const Widget &child) { detail::check(nui_window_set_child(window(), child.widget())); }

    /// Une page de la barre latérale. Elle reste jusqu'à la fermeture.
    void add_page(const std::string &id, const std::string &title, const std::string &icon, const Widget &page) {
        detail::check(nui_window_add_page(window(), detail::text(id), detail::text(title), detail::opt(icon), page.widget()));
    }
    void set_current_page(const std::string &id) { detail::check(nui_window_set_current_page(window(), detail::text(id))); }
    std::string current_page() const { return detail::take(nui_window_current_page(window())); }
    void set_page_badge(const std::string &id, const std::string &badge) {
        detail::check(nui_window_set_page_badge(window(), detail::text(id), detail::opt(badge)));
    }
    void set_sidebar_visible(bool visible) { detail::check(nui_window_set_sidebar_visible(window(), visible)); }

    /// Un bouton de la barre de la fenêtre, qui émet `on_action`.
    void add_action(const std::string &id, const std::string &title, const std::string &icon = "", bool secondary = false) {
        detail::check(nui_window_add_action(window(), detail::text(id), detail::text(title), detail::opt(icon), secondary));
    }
    void set_action_enabled(const std::string &id, bool enabled) {
        detail::check(nui_window_set_action_enabled(window(), detail::text(id), enabled));
    }
    void set_menu_bar(const std::vector<Menu> &menus) {
        std::vector<NuiMenu *> m;
        for (const auto &x : menus) m.push_back(x.menu());
        detail::check(nui_window_set_menu_bar(window(), m.data(), m.size()));
    }
    void set_search(const std::string &placeholder) { detail::check(nui_window_set_search(window(), detail::text(placeholder))); }
    void set_accept_files(bool accept) { detail::check(nui_window_set_accept_files(window(), accept)); }
    /// Message bref en bas de la fenêtre.
    void toast(const std::string &message, Tone tone = Tone::Neutral) {
        detail::check(nui_window_toast(window(), detail::text(message), static_cast<NuiTone>(tone)));
    }
    /// Fermer n'émet alors que `on_close_requested` : au programme de fermer.
    void set_confirm_close(bool confirm) { detail::check(nui_window_set_confirm_close(window(), confirm)); }
    void show() { detail::check(nui_window_show(window())); }
    /// Ferme et détruit la fenêtre, avec son contenu.
    void close() { detail::check(nui_window_close(window())); }
    void save_png(const std::filesystem::path &file) {
        detail::check(nui_window_save_png(window(), detail::text(detail::from_path(file))));
    }

    template <class F>
    Connection on_close_requested(F &&f) { return on<detail::Nothing>(NUI_EVENT_CLOSE_REQUESTED, std::forward<F>(f)); }
    /// int, int : largeur et hauteur.
    template <class F>
    Connection on_resized(F &&f) { return on<detail::Size>(NUI_EVENT_RESIZED, std::forward<F>(f)); }
    template <class F>
    Connection on_active_changed(F &&f) { return on<detail::Checked>(NUI_EVENT_ACTIVE_CHANGED, std::forward<F>(f)); }
    /// std::string : identifiant de la page.
    template <class F>
    Connection on_page_changed(F &&f) { return on<detail::Text>(NUI_EVENT_PAGE_CHANGED, std::forward<F>(f)); }
    template <class F>
    Connection on_search_changed(F &&f) { return on<detail::Text>(NUI_EVENT_SEARCH_CHANGED, std::forward<F>(f)); }
    /// std::vector<std::filesystem::path>.
    template <class F>
    Connection on_files_dropped(F &&f) { return on<detail::Paths>(NUI_EVENT_FILES_DROPPED, std::forward<F>(f)); }

private:
    NuiWindow *window() const noexcept { return as<NuiWindow>(); }
};

/// Dialogue dont le contenu est un widget. Pour un simple message, voir
/// show_message.
class Dialog : public Widget {
public:
    Dialog(const Widget &owner, const std::string &title) : Widget(nui_dialog_create(owner.widget(), detail::text(title))) {}
    void set_child(const Widget &child) { detail::check(nui_dialog_set_child(as<NuiDialog>(), child.widget())); }
    /// Choisi, il émet `on_action` ; le dialogue reste ouvert jusqu'à `close`.
    void add_button(const std::string &id, const std::string &title, ButtonRole role = ButtonRole::Normal) {
        detail::check(nui_dialog_add_button(as<NuiDialog>(), detail::text(id), detail::text(title), static_cast<NuiButtonRole>(role)));
    }
    void set_button_enabled(const std::string &id, bool enabled) {
        detail::check(nui_dialog_set_button_enabled(as<NuiDialog>(), detail::text(id), enabled));
    }
    void show() { detail::check(nui_dialog_show(as<NuiDialog>())); }
    void close() { detail::check(nui_dialog_close(as<NuiDialog>())); }
    /// Refermé par l'utilisateur.
    template <class F>
    Connection on_closed(F &&f) { return on<detail::Nothing>(NUI_EVENT_CLOSED, std::forward<F>(f)); }
};

/// Bulle attachée à un widget.
class Popover : public Widget {
public:
    explicit Popover(const Widget &anchor) : Widget(nui_popover_create(anchor.widget())) {}
    void set_child(const Widget &child) { detail::check(nui_popover_set_child(as<NuiPopover>(), child.widget())); }
    void show() { detail::check(nui_popover_show(as<NuiPopover>())); }
    void hide() { detail::check(nui_popover_hide(as<NuiPopover>())); }
    template <class F>
    Connection on_closed(F &&f) { return on<detail::Nothing>(NUI_EVENT_CLOSED, std::forward<F>(f)); }
};

// ── Application ─────────────────────────────────────────────────────────

/// Version de NativeUI.
inline std::string version() { return nui_version(); }

/// Exécute `f` dans le thread de l'interface. **S'appelle de n'importe quel
/// thread**, et rend la main tout de suite. Rend faux si l'application n'existe
/// pas ou plus : `f` est alors détruite sans être appelée.
template <class F>
bool post(F &&f) {
    return detail::give<detail::Nothing>(std::forward<F>(f), [](auto... slot) { return nui_application_post(slot...); }) == NUI_OK;
}

inline bool is_ui_thread() noexcept { return nui_is_ui_thread() != 0; }

/// L'application, une par processus. La créer d'abord, sur le thread principal.
/// Sa fin détruit tout ce qui reste ; les objets C++ qui lui survivent sont
/// sans effet.
class Application {
public:
    explicit Application(const std::string &id) : Application((compatible(), nui_application_create(detail::text(id)))) {}
    Application(const Application &) = delete;
    Application &operator=(const Application &) = delete;
    ~Application() {
        nui_object_destroy(NUI_OBJECT(app_));
        if (nui_object_is_alive(NUI_OBJECT(app_))) return;
        detail::running = nullptr;
        detail::failure = nullptr;
        detail::on_error = nullptr;
    }

    /// Fait tourner la boucle jusqu'à `quit` ou à la fermeture de la dernière
    /// fenêtre, une seule fois. Lève l'exception sortie d'un rappel, s'il y en a une.
    ///
    /// Sur Android et iOS, rend la main tout de suite et l'application continue :
    /// un rappel ne doit rien capturer par référence de la fonction qui l'appelle,
    /// et une exception qui en sort arrête le programme.
    void run() {
        detail::rethrow();
        detail::check(nui_application_run(app_));
        detail::external = is_running();
        detail::rethrow();
    }
    /// Vrai pendant `run` ; sur Android et iOS, aussi après.
    bool is_running() const { return detail::get<NuiBool>(nui_application_is_running, app_) != 0; }
    void quit() { detail::check(nui_application_quit(app_)); }
    /// Reçoit les exceptions sorties des rappels, au lieu d'arrêter la boucle ;
    /// `nullptr` y revient.
    void on_error(std::function<void(std::exception_ptr)> f) { detail::on_error = std::move(f); }
    void set_quit_on_last_window(bool quit) { detail::check(nui_application_set_quit_on_last_window(app_, quit)); }

    void set_color_scheme(ColorScheme scheme) { detail::check(nui_application_set_color_scheme(app_, static_cast<NuiColorScheme>(scheme))); }
    /// Sans couleur : celle de l'utilisateur.
    void set_accent_color(std::optional<Color> color) { detail::check(nui_application_set_accent_color(app_, color ? &*color : nullptr)); }
    bool is_dark() const { return detail::get<NuiBool>(nui_application_is_dark, app_) != 0; }
    std::string locale() const { return detail::take(nui_application_locale(app_)); }
    void set_style_sheet(const std::string &name, const std::string &source) {
        detail::check(nui_application_set_style_sheet(app_, detail::text(name), detail::text(source)));
    }
    void remove_style_sheet(const std::string &name) { detail::check(nui_application_remove_style_sheet(app_, detail::text(name))); }
    /// Fait dire un message aux lecteurs d'écran.
    void announce(const std::string &message, Politeness when = Politeness::Polite) {
        detail::check(nui_application_announce(app_, detail::text(message), static_cast<NuiPoliteness>(when)));
    }

    Platform platform() const { return static_cast<Platform>(detail::get<NuiPlatform>(nui_application_platform, app_)); }
    std::string toolkit() const { return detail::take(nui_application_toolkit(app_)); }
    Support support(Capability feature) const {
        return static_cast<Support>(detail::get<NuiSupport>(nui_application_support, app_, static_cast<NuiCapability>(feature)));
    }

    void set_clipboard_text(const std::string &text) { detail::check(nui_application_set_clipboard_text(app_, detail::text(text))); }
    /// `f` reçoit std::optional<std::string>.
    template <class F>
    void request_clipboard_text(F &&f) {
        detail::check(detail::give<detail::OptionalText>(
            std::forward<F>(f), [&](auto... slot) { return nui_application_request_clipboard_text(app_, slot...); }));
    }
    void open_uri(const std::string &uri) { detail::check(nui_application_open_uri(app_, detail::text(uri))); }
    void notify(const std::string &title, const std::string &body) {
        detail::check(nui_application_notify(app_, detail::text(title), detail::text(body)));
    }
    void move_to_trash(const std::filesystem::path &file) {
        detail::check(nui_application_move_to_trash(app_, detail::text(detail::from_path(file))));
    }
    void reveal_file(const std::filesystem::path &file) {
        detail::check(nui_application_reveal_file(app_, detail::text(detail::from_path(file))));
    }

    template <class F>
    Connection on_started(F &&f) { return on<detail::Nothing>(NUI_EVENT_STARTED, std::forward<F>(f)); }
    template <class F>
    Connection on_suspended(F &&f) { return on<detail::Nothing>(NUI_EVENT_SUSPENDED, std::forward<F>(f)); }
    template <class F>
    Connection on_resumed(F &&f) { return on<detail::Nothing>(NUI_EVENT_RESUMED, std::forward<F>(f)); }
    /// La boucle est arrêtée, les widgets existent encore.
    template <class F>
    Connection on_closing(F &&f) { return on<detail::Nothing>(NUI_EVENT_CLOSING, std::forward<F>(f)); }
    /// bool : l'apparence est sombre.
    template <class F>
    Connection on_appearance_changed(F &&f) { return on<detail::Checked>(NUI_EVENT_APPEARANCE_CHANGED, std::forward<F>(f)); }

    NuiApplication *handle() const noexcept { return app_; }

private:
    friend Application test_application(const std::string &id);
    explicit Application(NuiApplication *created) : app_(detail::made(created)) {
        detail::running = app_;
        detail::external = false;
        // Ce qu'a pu laisser l'application d'une activité Android précédente.
        detail::failure = nullptr;
        detail::on_error = nullptr;
    }

    /// Cet en-tête et la bibliothèque parlent-ils la même version ?
    static void compatible() {
        const std::uint32_t abi = nui_abi_version(), major = abi >> 16, minor = abi & 0xFFFF;
        // Une version 0.x peut tout changer d'une mineure à l'autre.
        const bool ok = major == NUI_ABI_VERSION_MAJOR && (major == 0 ? minor == NUI_ABI_VERSION_MINOR : minor >= NUI_ABI_VERSION_MINOR);
        if (!ok) {
            throw Error(NUI_ERROR_UNSUPPORTED, "ABI de NativeUI " + std::to_string(major) + "." + std::to_string(minor) + ", attendue : " +
                                                   std::to_string(NUI_ABI_VERSION_MAJOR) + "." + std::to_string(NUI_ABI_VERSION_MINOR));
        }
    }

    template <class Decode, class F>
    Connection on(NuiEventType kind, F &&f) {
        return Connection(detail::made(detail::give<Decode>(
            std::forward<F>(f), [&](auto... slot) { return nui_object_connect(NUI_OBJECT(app_), kind, slot...); })));
    }

    NuiApplication *app_;
};

/// Point d'entrée d'une application, une fois, hors de toute fonction :
/// `NATIVEUI_MAIN(app);` où `void app()` crée l'application, montre une fenêtre
/// et appelle `run`. Convient aux ordinateurs, à Android et à iOS.
#define NATIVEUI_MAIN(function)                             \
    extern "C" {                                            \
    static void nui_main_entry(void *) { function(); }      \
    }                                                       \
    NUI_MAIN(nui_main_entry)

// ── Questions ───────────────────────────────────────────────────────────

struct MessageButton {
    std::string label;
    ButtonRole role = ButtonRole::Normal;
};

/// Message du système. `f` reçoit std::optional<std::size_t> : le bouton choisi,
/// ou rien si le message est refermé. `owner` peut être nul.
template <class F>
void show_message(const Widget *owner, DialogKind kind, const std::string &title, const std::string &message,
                  const std::vector<MessageButton> &buttons, F &&f) {
    std::vector<const char *> labels;
    std::vector<NuiButtonRole> roles;
    for (const auto &b : buttons) {
        labels.push_back(detail::text(b.label));
        roles.push_back(static_cast<NuiButtonRole>(b.role));
    }
    const char *t = detail::text(title), *m = detail::opt(message);
    detail::check(detail::give<detail::Index>(std::forward<F>(f), [&](auto... slot) {
        return nui_show_message(owner ? owner->widget() : nullptr, static_cast<NuiDialogKind>(kind), t, m, labels.data(), roles.data(), labels.size(), slot...);
    }));
}

/// Demande un texte. `f` reçoit std::optional<std::string>.
template <class F>
void show_text_prompt(const Widget *owner, const std::string &title, const std::string &message, const std::string &initial_text,
                      const std::string &accept_label, const std::string &cancel_label, F &&f) {
    const char *t = detail::text(title), *m = detail::opt(message), *i = detail::opt(initial_text);
    const char *a = detail::text(accept_label), *c = detail::text(cancel_label);
    detail::check(detail::give<detail::Answer>(
        std::forward<F>(f), [&](auto... slot) { return nui_show_text_prompt(owner ? owner->widget() : nullptr, t, m, i, a, c, slot...); }));
}

/// Un filtre : « Images », « png;jpg ».
struct FileFilter {
    std::string name;
    std::string extensions;
};

/// Réglages facultatifs d'un sélecteur de fichiers.
struct FileDialogOptions {
    std::filesystem::path directory = {};
    std::string file_name = {};
    std::vector<FileFilter> filters = {};
};

/// Sélecteur de fichiers. `f` reçoit std::vector<std::filesystem::path>, vide si
/// l'utilisateur renonce.
template <class F>
void show_file_dialog(const Widget *owner, FileDialogMode mode, const std::string &title, const FileDialogOptions &options, F &&f) {
    std::vector<NuiFileFilter> filters;
    for (const auto &x : options.filters) filters.push_back({detail::text(x.name), detail::text(x.extensions)});
    const std::string directory = detail::from_path(options.directory);
    const char *t = detail::text(title), *d = detail::opt(directory), *n = detail::opt(options.file_name);
    detail::check(detail::give<detail::Paths>(std::forward<F>(f), [&](auto... slot) {
        return nui_show_file_dialog(owner ? owner->widget() : nullptr, static_cast<NuiFileDialogMode>(mode), t, d, n, filters.data(), filters.size(), slot...);
    }));
}

// ── Essais ──────────────────────────────────────────────────────────────

/// Application sans affichage, avec une vraie boucle : pour les tests.
inline Application test_application(const std::string &id) {
    Application::compatible();
    return Application(nui_test_application_create(detail::text(id)));
}

/// Gestes de l'utilisateur, simulés. Lèvent l'exception sortie d'un rappel.
/// Sans garantie de version.
namespace test {
namespace detail_ {
inline void done(NuiStatus s) {
    detail::rethrow();
    detail::check(s);
}
} // namespace detail_
inline void click(const Widget &w) { detail_::done(nui_test_click(w.widget())); }
inline void type(const Widget &w, const std::string &text) { detail_::done(nui_test_type(w.widget(), detail::text(text))); }
inline void activate(const Widget &w) { detail_::done(nui_test_activate(w.widget())); }
inline void toggle(const Widget &w, bool checked) { detail_::done(nui_test_toggle(w.widget(), checked)); }
inline void set_value(const Widget &w, double value) { detail_::done(nui_test_set_value(w.widget(), value)); }
inline void select(const Widget &w, std::optional<std::size_t> index) { detail_::done(nui_test_select(w.widget(), detail::index(index))); }
inline void action(const Widget &w, const std::string &id) { detail_::done(nui_test_action(w.widget(), detail::text(id))); }
inline void close(const Widget &w) { detail_::done(nui_test_close(w.widget())); }
/// Répond au plus ancien message ; `text` pour une demande de texte.
inline void answer_dialog(std::optional<std::size_t> button, const std::string &text = "") {
    detail_::done(nui_test_answer_dialog(detail::index(button), detail::opt(text)));
}
inline void answer_files(const std::vector<std::filesystem::path> &paths) {
    std::vector<std::string> s;
    for (const auto &p : paths) s.push_back(detail::from_path(p));
    detail_::done(nui_test_answer_files(detail::texts(s).data(), s.size()));
}
/// Donne cette taille à une surface.
inline void resize(const Canvas &c, int width, int height) { detail_::done(nui_test_canvas_resize(c.canvas(), width, height)); }
inline void pointer_down(const Canvas &c, double x, double y) {
    detail_::done(nui_test_canvas_pointer(c.canvas(), NUI_EVENT_POINTER_DOWN, x, y));
}
inline void pointer_move(const Canvas &c, double x, double y) {
    detail_::done(nui_test_canvas_pointer(c.canvas(), NUI_EVENT_POINTER_MOVED, x, y));
}
inline void pointer_up(const Canvas &c, double x, double y) {
    detail_::done(nui_test_canvas_pointer(c.canvas(), NUI_EVENT_POINTER_UP, x, y));
}
/// Touche, écrite comme un raccourci : « Left », « Primary+S ».
inline void key(const Canvas &c, const std::string &key) { detail_::done(nui_test_canvas_key(c.canvas(), detail::text(key))); }
/// Ce que montre une surface, une opération par ligne.
inline std::string drawing(const Canvas &c) { return detail::take(nui_test_canvas_drawing(c.canvas())); }
/// Provoque un défaut interne.
inline void panic() { detail_::done(nui_test_panic()); }
} // namespace test

} // namespace nui

#endif // NATIVEUI_HPP

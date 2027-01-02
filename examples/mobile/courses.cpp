// Une liste de courses, en C++. Le même fichier sur ordinateur, Android et iOS :
// docs/ffi/mobile.md.
#include <memory>
#include <nativeui.hpp>
#include <string>

namespace {

// Ce dont se servent les rappels. Sur un téléphone, `app` finit avant
// l'application : rien ici ne peut vivre sur sa pile.
struct Courses {
    nui::Label count{"Rien à acheter", nui::TextStyle::Title};
    nui::LineEdit field;
    nui::Button add_button{"Ajouter", nui::ButtonStyle::Accent};
    nui::List list;
    int bought = 0;

    void add() {
        const std::string text = field.text();
        if (text.empty()) return;
        list.add({text});
        field.set_text("");
        bought++;
        count.set_text(std::to_string(bought) + (bought > 1 ? " articles" : " article"));
    }
};

void app() {
    nui::Application application("ax.ibr.nativeui.courses");
    auto courses = std::make_shared<Courses>();
    courses->field.set_placeholder("Pain, tomates…");
    courses->list.set_expand(true, true);
    courses->field.on_activated([courses] { courses->add(); });
    courses->add_button.on_clicked([courses] { courses->add(); });

    nui::Column page{courses->count, courses->field, courses->add_button, courses->list};
    page.set_spacing(12);
    page.set_margins(16);
    nui::Window window("Courses");
    window.resize(400, 700);
    window.set_child(page);
    window.show();
    application.run();
}

} // namespace

NATIVEUI_MAIN(app);

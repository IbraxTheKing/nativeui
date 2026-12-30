// Une application complète : des pages, une liste, un dialogue, une commande, et
// un calcul dans un autre thread qui rend compte à l'interface.

#include <nativeui.hpp>

#include <atomic>
#include <chrono>
#include <iostream>
#include <thread>

class Tasks {
public:
    Tasks() {
        window_.resize(760, 480);
        window_.add_page("tasks", "Tâches", "check", tasks_page());
        window_.add_page("work", "Calcul", "clock", work_page());
        window_.add_action("clear", "Vider", "delete");
        window_.on_action([this](const std::string &id) {
            if (id == "clear") ask_to_clear();
        });
        window_.show();
    }

    ~Tasks() {
        stop_ = true;
        if (worker_.joinable()) worker_.join();
    }

private:
    nui::Widget tasks_page() {
        nui::Button add("Ajouter");
        entry_.set_placeholder("Nouvelle tâche");
        entry_.set_expand(true, false);
        entry_.on_activated([this] { add_task(); });
        add.on_clicked([this] { add_task(); });
        nui::Row row{entry_, add};
        row.set_spacing(8);

        list_.set_titles({"Lire la documentation", "Écrire une application"});
        list_.set_accessible_name("Tâches");
        list_.set_expand(true, true);

        nui::Column page{row, list_};
        page.set_spacing(12);
        page.set_margins(18);
        return page;
    }

    nui::Widget work_page() {
        nui::Label text("Le calcul tourne dans un autre thread : la fenêtre reste vive.");
        text.set_wrap(true);
        start_.on_clicked([this] { compute(); });
        nui::Column page{text, progress_, start_};
        page.set_spacing(12);
        page.set_margins(18);
        return page;
    }

    void add_task() {
        if (const std::string text = entry_.text(); !text.empty()) {
            list_.add({text, "Ajoutée à l'instant", "check"});
            entry_.set_text("");
        }
        entry_.focus();
    }

    void ask_to_clear() {
        nui::show_message(&window_, nui::DialogKind::Question, "Vider la liste ?", "Toutes les tâches seront retirées.",
                          {{"Vider", nui::ButtonRole::Destructive}, {"Annuler", nui::ButtonRole::Cancel}},
                          [this](std::optional<std::size_t> button) {
                              if (button != 0u) return;
                              list_.clear();
                              window_.toast("Liste vidée", nui::Tone::Success);
                          });
    }

    void compute() {
        start_.set_enabled(false);
        if (worker_.joinable()) worker_.join();
        worker_ = std::thread([this] {
            for (int i = 1; i <= 20 && !stop_; i++) {
                std::this_thread::sleep_for(std::chrono::milliseconds(60));
                // Seul chemin vers l'interface.
                nui::post([this, value = i / 20.0] { progressed(value); });
            }
        });
    }

    void progressed(double value) {
        if (!window_.is_alive()) return;
        progress_.set_value(value);
        if (value >= 1) {
            start_.set_enabled(true);
            window_.toast("Calcul terminé", nui::Tone::Success);
        }
    }

    nui::Window window_{"Tâches"};
    nui::LineEdit entry_;
    nui::List list_;
    nui::ProgressBar progress_;
    nui::Button start_{"Lancer le calcul", nui::ButtonStyle::Accent};
    std::atomic<bool> stop_{false};
    std::thread worker_;
};

int main() try {
    nui::Application app("org.exemple.taches");
    Tasks tasks;
    app.run();
} catch (const nui::Error &e) {
    std::cerr << "NativeUI : " << e.what() << "\n";
    return 1;
}

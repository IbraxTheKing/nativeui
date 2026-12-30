// La plus petite application : une fenêtre, un bouton, un compteur.

#include <nativeui.hpp>

#include <iostream>

int main() try {
    nui::Application app("org.exemple.bonjour");

    nui::Label title("Bonjour depuis le C++ !", nui::TextStyle::Title);
    nui::Label count("Le bouton attend.");
    nui::Button button("Appuyer", nui::ButtonStyle::Accent);
    button.on_clicked([count, clicks = 0]() mutable { count.set_text("Bouton pressé " + std::to_string(++clicks) + " fois"); });

    nui::Column column{title, count, button};
    column.set_spacing(12);
    column.set_margins(24);

    nui::Window window("Bonjour");
    window.resize(420, 240);
    window.set_child(column);
    window.show();

    app.run();
} catch (const nui::Error &e) {
    std::cerr << "NativeUI : " << e.what() << "\n";
    return 1;
}

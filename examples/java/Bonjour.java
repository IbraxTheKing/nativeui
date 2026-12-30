import ax.ibr.nativeui.*;

/** Une fenêtre, un bouton, un compteur. */
public final class Bonjour {
    private static int count;

    public static void main(String[] args) {
        try (Application app = new Application("org.exemple.bonjour")) {
            Label label = new Label("Bonjour depuis Java !");
            label.setStyle(TextStyle.TITLE);
            Button button = new Button("Appuyer");
            button.setStyle(ButtonStyle.ACCENT);
            button.onClicked(() -> label.setText("Appuyé " + ++count + " fois"));

            Column column = new Column(label, button);
            column.setSpacing(12);
            column.setMargins(24);
            Window window = new Window("Bonjour");
            window.resize(360, 200);
            window.setChild(column);
            window.show();
            app.run();
        }
    }
}

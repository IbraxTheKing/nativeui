package ax.ibr.nativeui.courses;

import ax.ibr.nativeui.Application;
import ax.ibr.nativeui.Button;
import ax.ibr.nativeui.ButtonStyle;
import ax.ibr.nativeui.Column;
import ax.ibr.nativeui.Label;
import ax.ibr.nativeui.LineEdit;
import ax.ibr.nativeui.ListView;
import ax.ibr.nativeui.NativeUiActivity;
import ax.ibr.nativeui.TextStyle;
import ax.ibr.nativeui.Window;

/** Une liste de courses, en Java. */
public final class Courses extends NativeUiActivity {
    @Override
    protected void main() {
        try (Application app = new Application("ax.ibr.nativeui.courses")) {
            Label count = new Label("Rien à acheter");
            count.setStyle(TextStyle.TITLE);
            LineEdit field = new LineEdit();
            field.setPlaceholder("Pain, tomates…");
            ListView list = new ListView();
            list.setExpand(true, true);

            Runnable add = () -> {
                if (field.getText().isEmpty()) return;
                list.add(field.getText());
                field.setText("");
                count.setText(list.size() + (list.size() > 1 ? " articles" : " article"));
            };
            field.onActivated(add);
            Button button = new Button("Ajouter");
            button.setStyle(ButtonStyle.ACCENT);
            button.onClicked(add);

            Column page = new Column(count, field, button, list);
            page.setSpacing(12);
            page.setMargins(16);
            Window window = new Window("Courses");
            window.setChild(page);
            window.show();
            app.run();
        }
    }
}

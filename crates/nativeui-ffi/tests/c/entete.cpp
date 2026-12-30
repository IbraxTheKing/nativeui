// L'en-tête C se compile et se lie en C++.
#include "nativeui.h"

int main() {
    NuiApplication *app = nui_test_application_create("org.nativeui.cpp");
    NuiLabel *label = nui_label_create("C++");
    const bool ok = app && nui_widget_set_visible(NUI_WIDGET(label), 1) == NUI_OK;
    return ok && nui_object_destroy(NUI_OBJECT(app)) == NUI_OK ? 0 : 1;
}

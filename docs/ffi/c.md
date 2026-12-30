# NativeUI en C

Aucun besoin de Rust : un en-tête, une bibliothèque, un compilateur C99.

## Obtenir la bibliothèque

À partir de la prochaine version, chaque
[release](https://github.com/IbraxTheKing/nativeui/releases) joint un paquet par
système : `nativeui-c-<version>-<système>-<processeur>`.

| Paquet | Pour l'utiliser |
|---|---|
| `linux-x86_64` | GTK 4.14 et libadwaita 1.5 au moins (Ubuntu 24.04, Fedora 40, Debian 13) |
| `windows-x86_64` | Windows App Runtime 2.7 |
| `macos-aarch64` | Mac Apple Silicon |

Depuis les sources, pour la machine courante :

```sh
tools/empaqueter_c.py /tmp/paquet
```

Le paquet contient `include/nativeui.h`, `lib/`, `examples/` et un `LISEZMOI.md` avec les
commandes de compilation du système.

## Première fenêtre

```c
#include <nativeui.h>
#include <stdio.h>

static void clicked(const NuiEvent *event, void *label) {
    (void)event;
    nui_label_set_text(label, "Merci !");
}

int main(void) {
    NuiApplication *app = nui_application_create("org.exemple.bonjour");
    if (!app) {
        fprintf(stderr, "%s\n", nui_last_error_message());
        return 1;
    }
    NuiLabel *label = nui_label_create("Bonjour !");
    NuiButton *button = nui_button_create("Appuyer");
    nui_object_connect(NUI_OBJECT(button), NUI_EVENT_CLICKED, clicked, label, NULL);

    NuiLayout *column = nui_layout_create(NUI_VERTICAL);
    nui_layout_add(column, NUI_WIDGET(label));
    nui_layout_add(column, NUI_WIDGET(button));

    NuiWindow *window = nui_window_create("Bonjour");
    nui_window_set_child(window, NUI_WIDGET(column));
    nui_window_show(window);

    nui_application_run(app);
    nui_object_destroy(NUI_OBJECT(app));
    return 0;
}
```

```sh
cc -std=c99 bonjour.c -Iinclude -Llib -lnativeui_c -Wl,-rpath,'$ORIGIN/lib' -o bonjour
```

Un exemple complet, avec pages, liste, dialogue et calcul en arrière-plan :
[`taches.c`](../../examples/c/taches.c).

## Ce qu'il faut savoir

- **Rien à détruire à la main** dans un programme simple : les widgets partent avec leur
  fenêtre, et tout part avec l'application.
- **Vérifier la création** des objets donnés par l'utilisateur ou le système. Un `NULL`
  passé ensuite donne `NUI_ERROR_NULL_ARGUMENT`, pas un plantage. Lancer avec
  `NATIVEUI_STRICT=1` pour voir chaque erreur.
- **Un travail long** va dans un autre thread, et revient par `nui_application_post`. Lui
  donner `free` comme `destroy` : la mémoire est rendue même si l'application se ferme
  avant.
- **Les données d'un événement** ne valent que pendant le rappel : les copier pour les
  garder.
- **Les icônes** ont des noms : `add`, `save`, `folder`, `settings`… (`StandardIcon` dans
  la documentation Rust). Chaque système dessine la sienne.
- **L'apparence** suit le système. `nui_widget_set_style` et
  `nui_application_set_style_sheet` prennent les propriétés de
  [`.nuis`](../vues-et-styles.md).

Le reste (propriété, erreurs, threads, fermeture) est dans le [contrat](contrat.md).

## En C++

L'en-tête se compile tel quel en C++. Une vraie liaison, avec des objets et des
destructeurs, est la phase suivante de la
[feuille de route](../architecture/feuille-de-route.md#autres-langages).

# Cycle de vie et threads : garanties

Contrat entre le Core (`nativeui-core`), la couche Platform
(`nativeui-platform`) et les backends, fixé en phase 1 (fiche d'évolution,
§ 2, 5 et 11). Tout backend, y compris Android et UIKit, doit le
respecter.

## Threads

1. **Un seul thread UI.** L'`Application` (donc le `Context` du Core) est
   créée sur le thread qui fera tourner la boucle d'événements. Sous macOS,
   c'est obligatoirement le thread principal ; sous Windows et Linux,
   c'est fortement recommandé.
2. **Le Core n'est pas `Send`.** `Context`, les widgets, `Signal`,
   `Property` et `ListModel` utilisent `Rc` : le compilateur interdit de
   les utiliser depuis un autre thread. Aucune vérification à l'exécution
   n'est nécessaire.
3. **Toutes les méthodes de `Backend` sont appelées sur le thread UI**,
   jamais en parallèle.
4. **Seule porte d'entrée depuis un autre thread : le `Dispatcher`**
   (`Backend::dispatcher()`, `Send + Sync`). `invoke(f)` exécute `f` plus
   tard sur le thread UI, dans l'ordre d'envoi. Les canaux
   `nativeui::channel()` s'appuient dessus.
5. **Pas de ré-entrance.** Un événement natif émis *pendant* l'application
   d'une `Mutation` est différé au tour de boucle suivant : la couche
   métier ne reçoit jamais d'événement au milieu de sa propre mutation.
6. **Callbacks des services** (`show_dialog`, `show_file_dialog`,
   `request_clipboard_text`) : appelés sur le thread UI, au plus une fois,
   jamais pendant l'appel qui les reçoit (sauf la lecture du presse-papiers,
   qui peut répondre immédiatement). Si l'appel renvoie `Err`, le callback
   n'est jamais appelé.
7. **Minuteurs** : `start_timer` exécute son callback sur le thread UI ;
   un intervalle de 0 ms signifie « au prochain tour de boucle ».

8. **Boucle tenue par le système** (Android, iOS). `has_external_loop()` vaut
   `true` : l'application est appelée **depuis** la boucle, `exec()` rend la
   main tout de suite, `ApplicationStarted` arrive au tour suivant et le
   backend émet lui-même `ApplicationClosing`. Android peut appeler la
   fonction de l'application plusieurs fois dans le même processus.

> Limite connue (phase 2) : les canaux actuels sont non bornés
> (`std::sync::mpsc::channel`). Les canaux bornés, « dernière valeur » et
> par lots sont prévus dans la phase 2.

## Cycle de vie de l'application

Les événements arrivent par `UiEvent::Lifecycle(LifecycleEvent)` et, côté
API publique, par `Application::lifecycle()`.

| Événement | Émis par | Quand | Garanties |
|---|---|---|---|
| `ApplicationStarted` | Core | premier tour de la boucle d'événements | une seule fois, après `exec()` ; les fenêtres déjà présentées sont créées |
| `ApplicationSuspended` | backend (mobile) | passage en arrière-plan | l'application peut être tuée ensuite sans autre préavis : enregistrer l'état ici. Capacité `AppSuspendResume` |
| `ApplicationResumed` | backend (mobile) | retour au premier plan | toujours précédé de `ApplicationSuspended` |
| `ApplicationClosing` | Core | la boucle d'événements s'est arrêtée (`quit`, dernière fenêtre fermée) | une seule fois ; les widgets existent encore : dernier moment pour enregistrer et libérer |

Sur desktop, `ApplicationSuspended` / `ApplicationResumed` ne sont pas émis
(capacité non déclarée).

## Cycle de vie des fenêtres et des vues

| Concept (fiche § 11) | Contrat actuel |
|---|---|
| `WindowCreated` | `Mutation::Create { kind: Window }` puis `Mutation::Present` : la fenêtre existe dès sa construction côté API ; elle est affichée par `show()` / `present()`. |
| `WindowResized` | `UiEvent::Resized { window, width, height }` (tous les backends desktop). |
| `WindowFocused` / `WindowUnfocused` | `LifecycleEvent::WindowActivated(id, bool)`. Capacité `WindowFocusEvents` : **pas encore émis** par les backends desktop. |
| `ViewAppeared` / `ViewDisappeared` | `LifecycleEvent::ViewVisible(id, bool)`. Émis pour le contenu de chaque `Screen` par `nativeui_mobile::Navigator`. |
| Fermeture | `UiEvent::CloseRequested` → le Core ferme la fenêtre, sauf si `set_close_guard` / `MainWindow::set_confirm_close` : l'application décide. |

## Destruction et ressources natives

- `Mutation::Destroy { id }` est envoyée **après** la destruction de tous
  les enfants ; le backend libère l'objet natif et ne doit plus émettre
  d'événement pour `id`.
- Un événement en file d'attente pour un widget détruit est ignoré par le
  Core (plus de gestionnaire enregistré).
- Les fenêtres fermées par l'utilisateur sont détruites par le Core ; les
  dialogues et popovers sont seulement masqués (`Mutation::Close`) : leur
  propriétaire décide.
- Les objets natifs ne sortent jamais du backend : l'API commune ne manipule
  que des `WidgetId`. Seule exception, explicite : les
  [extensions natives](extensions-natives.md) (capacité `NativeHandles`).

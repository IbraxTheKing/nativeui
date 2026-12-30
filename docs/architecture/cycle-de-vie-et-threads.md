# Cycle de vie et threads : garanties

Contrat entre le Core (`nativeui-core`), la couche Platform
(`nativeui-platform`) et les backends. Tout backend, officiel ou non, doit le
respecter ; la [suite de conformité](conformite.md) en vérifie les points marqués
**(vérifié)**.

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
   tard sur le thread UI, dans l'ordre d'envoi, **jamais pendant l'appel**, même
   depuis le thread UI **(vérifié)**. Les canaux `nativeui::channel()`
   s'appuient dessus.
5. **Pas de ré-entrance.** Un événement natif émis *pendant* l'application
   d'une `Mutation` est différé au tour de boucle suivant : la couche
   métier ne reçoit jamais d'événement au milieu de sa propre mutation
   **(vérifié)**.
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

9. **Panique.** Une panique dans un gestionnaire, un minuteur ou un closure de
   canal ne peut pas traverser le code natif : l'application s'arrête (sous
   Android, par une exception Java qui garde les deux piles). Un échec attendu se
   traite dans le gestionnaire.

### Ce qui passe d'un thread à l'autre

| Type | `Send` | Pourquoi |
|---|---|---|
| widgets, `Context`, `Property`, `Signal`, `Connection`, `ListModel`, `Timer` | non | état de l'interface, partagé par `Rc` sans verrou |
| `Receiver` | non | se branche sur le thread UI ; ailleurs il ne recevrait rien |
| `Sender` | oui, et se clone | la porte d'entrée des threads de travail |
| `Dispatcher` | oui (`Arc<dyn Dispatcher>`) | exécuter une fonction sur le thread UI |
| données (`Color`, `Rect`, `ListItem`, `ImageData`, `DrawOp`…) | oui | à préparer dans un thread, puis à envoyer |

Le compilateur refuse le reste. Les canaux, leur saturation et leur fermeture :
[canaux-et-listes.md](canaux-et-listes.md).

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
| `WindowFocused` / `WindowUnfocused` | `LifecycleEvent::WindowActivated(id, bool)`, aux changements seulement **(vérifié)** ; côté application, `MainWindow::active_changed()`. Capacité `WindowFocusEvents`, sur les cinq systèmes. |
| `ViewAppeared` / `ViewDisappeared` | `LifecycleEvent::ViewVisible(id, bool)`. Émis pour le contenu de chaque `Screen` par `nativeui_mobile::Navigator`. |
| Fermeture | `UiEvent::CloseRequested` → le Core ferme la fenêtre, sauf si `set_close_guard` / `MainWindow::set_confirm_close` : l'application décide. |

## Destruction et ressources natives

Ordre, pour `Context::destroy` (et la fermeture d'une fenêtre) :

1. le widget est retiré de son parent ;
2. ses enfants sont détruits d'abord, chacun par ces mêmes étapes ;
3. ses gestionnaires d'événements sont oubliés, puis ce qui lui a été confié
   (`widget.own(connexion)`) est défait : abonnements, réceptions de canaux,
   ressources (`Connection::new(|| …)`) ;
4. le backend reçoit `Mutation::Destroy { id }`, libère l'objet natif et n'émet
   plus d'événement pour `id` **(vérifié)**.

Chaque widget est détruit une seule fois, même si une libération en détruit
d'autres au passage. Détruire deux fois, ou régler un widget détruit, ne fait
rien.

- Un événement en file d'attente pour un widget détruit est ignoré par le
  Core (plus de gestionnaire enregistré).
- Les fenêtres fermées par l'utilisateur sont détruites par le Core ; les
  dialogues et popovers sont seulement masqués (`Mutation::Close`) : leur
  propriétaire décide.
- Les objets natifs ne sortent jamais du backend : l'API commune ne manipule
  que des `WidgetId`. Seule exception, explicite : les
  [extensions natives](extensions-natives.md) (capacité `NativeHandles`).

### Durée de vie d'un abonnement

Laisser tomber une `Connection` ne la défait pas. Trois façons de la borner :

| Je veux que l'abonnement dure… | J'écris |
|---|---|
| autant que le signal | `signal.connect(…);` |
| autant qu'un widget | `widget.own(signal.connect(…))` |
| autant qu'une variable ou un champ | `let garde = signal.connect(…).scoped();` |

Les méthodes `bind…` des widgets choisissent la deuxième. Une propriété dérivée
(`map`, `zip`) est oubliée par sa source quand plus personne ne la garde ni ne
l'observe.

## Fermeture, annulation, destruction pendant une opération

| Situation | Ce qui se passe |
|---|---|
| Un abonné en retire un autre pendant une émission | l'autre n'est plus appelé, même par cette émission |
| Un abonné en ajoute un pendant une émission | le nouveau reçoit à partir de l'émission suivante |
| Un abonné ré-émet le même signal | il n'est pas rappelé (pas de boucle) ; les autres le sont |
| Un abonné change la `Property` qui le prévient | les autres reçoivent la dernière valeur seulement, jamais l'ancienne après la nouvelle |
| Un gestionnaire détruit son propre widget | les gestionnaires suivants de ce widget ne sont pas appelés |
| Une réception de canal est annulée, ou son widget détruit | les valeurs en attente sont abandonnées ; `send` renvoie `Err` : le thread de travail sait qu'il peut s'arrêter |
| Un `send` attendait une place à ce moment | il se réveille avec `Err` |
| Un thread de travail finit | ses derniers envois sont livrés, puis le closure est libéré |
| L'application se ferme pendant un travail | `ApplicationClosing`, widgets encore présents ; les threads de travail ne sont pas interrompus : les prévenir (canal fermé, drapeau) |
| Un minuteur n'a plus lieu d'être | il bat jusqu'à `Timer::stop` ; le lier à un widget : `widget.own(Connection::new(move \|\| minuteur.stop()))` |
| Une boîte de dialogue ou un sélecteur est ouvert | pas d'annulation par le code : la réponse arrive quand l'utilisateur ferme la boîte |

Tests : `crates/nativeui-core/tests/{canaux,cycle_de_vie}.rs` et les tests des
modules `signal` et `property`.

# Couche mobile

Phase 5 de la [fiche d'évolution](fiche-evolution.md) (§ 9). Elle fixe ce que
NativeUI attend d'Android et d'iOS, et fournit ce qui leur est commun. Les deux
backends (phase 6) sont décrits dans [android.md](android.md) et
[ios.md](ios.md). Android a tourné
dans un émulateur, iOS dans le simulateur ; aucun appareil réel n'a encore
servi.

`demos/carnet` montre le tout : une application, le même code sur Android, iOS
et desktop (`cargo run -p carnet`).

```text
application
   │
nativeui-mobile            pile d'écrans, gestes, zones sûres, classes de taille
   │
nativeui · nativeui-core   widgets, signaux, modèles (inchangés)
   │
nativeui-platform          contrat : ScreenMetrics, TouchEvent, Permission…
   │
backend-android │ backend-uikit │ backends desktop (aperçu)
```

Un backend desktop ne déclare aucune de ces capacités et n'a rien à
implémenter. `cargo run -p nativeui-mobile --example apercu_mobile` montre la
couche commune sur un desktop, avec une zone sûre simulée et les gestes à la
souris.

## Ce qui change par rapport au desktop

| Desktop | Mobile | Dans NativeUI |
|---|---|---|
| Fenêtre | Écran | `Navigator`, `Screen` |
| Barre de menus | Actions et menus contextuels | `set_context_menu`, actions de la barre |
| Clic droit | Appui long | `Gesture::LongPress` ; natif pour `set_context_menu` |
| Survol | Interaction tactile | rien d'essentiel ne doit dépendre du survol |
| Barre latérale permanente | Navigation adaptative | `ScreenInfo::size_class_changed` |
| Glisser-déposer | Gestes tactiles ; fichiers entre deux applications à l'écran | `GestureDetector` ; `set_drag_files`, `set_accept_file_drops` |
| Clavier physique | Clavier virtuel | `ScreenMetrics::keyboard`, `SafeArea` |

## Contrat pour les backends

| Capacité | Le backend doit | Android | iOS |
|---|---|---|---|
| `ScreenMetrics` | émettre `UiEvent::ScreenChanged` à la première présentation, puis à chaque changement, en **un seul** événement | `WindowInsets` : `systemBars`, `displayCutout`, `ime` | `safeAreaInsets`, `keyboardLayoutGuide` ou `keyboardWillChangeFrame` |
| `Touch` | émettre `UiEvent::Touch` sur les widgets qui ont `Prop::ReportTouch` ; `Cancelled` quand le système reprend le geste | `MotionEvent` (`ACTION_CANCEL`, `getPointerId`, `getEventTime`) | `touchesBegan` … `touchesCancelled`, `UITouch.timestamp` |
| `SoftKeyboard` | montrer ou cacher le clavier | `WindowInsetsController.show(ime())` | `becomeFirstResponder`, `resignFirstResponder` |
| `OrientationLock` | restreindre les orientations | `setRequestedOrientation` | `supportedInterfaceOrientations` |
| `Permissions` | demander et répondre une fois, sur le thread UI | `requestPermissions` ; `Blocked` si `shouldShowRequestPermissionRationale` est faux après un refus | API de chaque service ; un refus est toujours `Blocked` |
| `AppSuspendResume` | émettre `ApplicationSuspended` et `ApplicationResumed` | `onStop`, `onStart` | `sceneDidEnterBackground`, `sceneWillEnterForeground` |
| Retour | émettre `UiEvent::BackRequested(fenêtre)` | `OnBackInvokedCallback` | balayage depuis le bord gauche |
| `CanvasIme` | composition par `UiEvent::TextPreedit` | `InputConnection.setComposingText` | `UITextInput.setMarkedText` |

Règles communes :

1. **Thread.** Les garanties de
   [cycle-de-vie-et-threads.md](cycle-de-vie-et-threads.md) valent telles
   quelles. Le thread UI est le *main looper* sous Android, le thread principal
   sous iOS. Le système tient déjà la boucle :
   `Backend::has_external_loop()` vaut `true` et `run` rend la main.
2. **Unités.** Pixels logiques partout : dp sous Android, points sous iOS.
3. **`ScreenMetrics.keyboard` recouvre `safe_area.bottom`**, il ne s'y ajoute
   pas ; `ScreenMetrics::insets()` fait le bon calcul.
4. **Recréation d'activité.** Android détruit et recrée l'activité à une
   rotation. Le backend déclare `configChanges` ou reconstruit l'arbre natif ;
   dans les deux cas, les `WidgetId` restent valides pour l'application.
5. **Arrêt en arrière-plan.** `ApplicationSuspended` est la dernière occasion
   d'enregistrer : `Navigator::save()`.

`RecordingBackend` avec `presets::android16()` ou `presets::ios26()` simule ces
capacités : les tests de `nativeui-mobile` s'en servent. La suite de conformité
vérifie déjà que chaque service refuse explicitement ce qu'il ne déclare pas.

## Point d'entrée

Une même fonction sert partout. Android l'appelle par JNI, iOS une fois
`UIApplicationMain` lancé, un desktop directement.

```rust
// src/lib.rs, crate-type = ["cdylib", "rlib"]
pub fn app() { /* Application, MainWindow… */ app.exec(); }
nativeui_mobile::entry_point!(app);

// src/main.rs : desktop et iOS
fn main() { nativeui_mobile::launch(notes::app) }
```

Dans un autre langage que Rust : [docs/ffi/mobile.md](../ffi/mobile.md).

## Navigation

Une route (`"note/42"`) désigne un écran ; la fabrique enregistrée sous
`"note"` reçoit `"42"`.

```rust
let nav = Navigator::new();
nav.register("notes", move |_| Screen::new("Notes", &liste));
nav.register("note", |id| {
    Screen::new("Note", &detail(id))
        .on_appear(|| capteur.demarrer())
        .on_disappear(|| capteur.arreter())
        .on_back(|| brouillon.demander_confirmation())
});
nav.handle_back(&window);
nav.push("notes")?;

// Reprise après un arrêt par le système.
app.lifecycle().connect(move |e| {
    if *e == LifecycleEvent::ApplicationSuspended { enregistrer(nav.save()) }
});
```

- L'écran recouvert reçoit « disparaît » **avant** que le nouveau reçoive
  « apparaît » ; une seule fois chacun. Suspendre l'application fait
  disparaître l'écran visible, la reprendre le fait réapparaître. Le contenu
  reçoit aussi `LifecycleEvent::ViewVisible`.
- Un écran recouvert garde son état. Un écran fermé est détruit une fois la
  transition passée.
- Au premier écran, le retour quitte sous Android et ne fait rien ailleurs ;
  `exit_requested` est émis dans tous les cas.

## Gestes

`GestureRecognizer` est une machine à états sans horloge ni widget.
`GestureDetector::attach(&widget)` la relie à un widget : toucher (simple,
double), appui long, glissement, balayage, pincement. Les seuils sont dans
`GestureSettings`. Un geste interrompu par le système se termine par
`GesturePhase::Cancelled` : revenir à l'état de départ.

## Navigation adaptative

| Composant | `Compact` | `Medium` | `Expanded` |
|---|---|---|---|
| `AdaptiveTabs` | onglets en bas | onglets sur le côté | onglets sur le côté |
| `ListDetail` | liste **ou** détail | liste **ou** détail | liste **et** détail |

```rust
let tabs = AdaptiveTabs::new(&info);
tabs.add_navigator("Notes", StandardIcon::Document, &nav_notes);   // sa propre pile
tabs.add_tab("Réglages", StandardIcon::Settings, &reglages);
tabs.handle_back(&window);   // le retour agit sur l'onglet affiché

let ld = ListDetail::new(&info, &liste, &detail);
Screen::new("Notes", &ld).on_back({ let ld = ld.clone(); move || ld.back() });
```

La classe vient de la **fenêtre** : une tablette en écran partagé passe en
`Compact`. L'onglet et le détail affichés survivent à la rotation.

## Clavier virtuel

- `LineEdit::set_keyboard(KeyboardInput::Email, ReturnKey::Next)` choisit le
  clavier et sa touche d'action, qui émet `return_pressed`. `Next` laisse le
  clavier ouvert. Sans effet sur desktop.
- Dans une `SafeArea`, le contenu s'arrête au-dessus du clavier.
- **Champ caché.** Quand le clavier apparaît, le backend fait défiler la
  `ScrollArea` qui contient le champ actif jusqu'à le rendre visible.
  L'application n'a rien à faire, à condition de placer ses formulaires dans
  une `ScrollArea`.

# Préparation mobile

Phase 5 de la [fiche d'évolution](fiche-evolution.md) (§ 9). Elle fixe ce que
NativeUI attend d'Android et d'iOS, et fournit ce qui leur est commun. Il n'y a
**pas encore de backend mobile** : ils viennent en phase 6. Rien ici n'a tourné
sur un appareil.

```text
application
   │
nativeui-mobile            pile d'écrans, gestes, zones sûres, classes de taille
   │
nativeui · nativeui-core   widgets, signaux, modèles (inchangés)
   │
nativeui-platform          contrat : ScreenMetrics, TouchEvent, Permission…
   │
backend-android (phase 6) │ backend-uikit (phase 6) │ backends desktop (aperçu)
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
| Glisser-déposer | Gestes tactiles | `GestureDetector` |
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
   sous iOS. Sous Android, `Backend::run` ne bloque pas une boucle à lui : le
   système en tient déjà une. C'est le point du contrat à trancher en premier
   en phase 6.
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
- Au premier écran, le retour émet `exit_requested` : quitter sous Android,
  ne rien faire sous iOS.

## Gestes

`GestureRecognizer` est une machine à états sans horloge ni widget.
`GestureDetector::attach(&widget)` la relie à un widget : toucher (simple,
double), appui long, glissement, balayage, pincement. Les seuils sont dans
`GestureSettings`. Un geste interrompu par le système se termine par
`GesturePhase::Cancelled` : revenir à l'état de départ.

## Reste à faire

Dans la phase 5 :

- navigation adaptative toute faite (liste et détail côte à côte en
  `Expanded`, onglets en bas en `Compact`) ; aujourd'hui, l'application réagit
  à `size_class_changed` ;
- type de clavier et touche d'action par champ (e-mail, nombre, « Suivant ») ;
- défilement automatique jusqu'au champ caché par le clavier ;
- cas de conformité pour `ScreenChanged` et `Touch`, à écrire avec le premier
  backend qui les émet.

En phase 6 : les backends, la boucle d'événements Android, les essais sur
appareils réels.

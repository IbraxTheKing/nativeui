# Backend Android

`nativeui-backend-android` : composants du framework Android, Android 11
(API 30) ou plus récent. Contrat commun : [mobile.md](mobile.md).

**État : `Starts`.** L'APK de `demos/carnet` a tourné dans un émulateur
Android 11 (x86_64, ART) le 24 décembre 2026 : listes, navigation, clavier
virtuel et champ ramené à l'écran, saisie, gestes, rotation, thème sombre,
retour du système. La suite de conformité et les 8 essais de bout en
bout passent, mais dans une **JVM**, sur le framework Android 15 (Robolectric).
Aucun **téléphone** n'a encore servi.

## Deux moitiés

```text
application Rust ── nativeui ── nativeui-core
                                    │ Mutation / UiEvent
                 crates/nativeui-backend-android/src   (Rust, crate jni)
                                    │ JSON, par lots, sur le thread UI
                 crates/nativeui-backend-android/java  (ax.ibr.nativeui)
                                    │
                 Button, EditText, Switch, ListView, Dialog…
```

La partie Java existe parce qu'Android l'impose : une vue personnalisée, une
activité ou une connexion au clavier (`InputConnection`) sont des
**sous-classes**, que JNI ne sait pas créer. Elle n'utilise ni AndroidX ni
Material Components : aucune dépendance. Les règles de **Material 3** (rôles de
couleur, texte, formes, mesures) sont dans `Theme.java` et `Palette.java`.

**Material 3 Expressive** se demande avec
`window.add_native_class("expressive")`, avant de créer les widgets : coins qui
se resserrent sous le doigt, listes et boutons groupés, grands titres, barre de
navigation flottante (`Theme.java`, `Shape.java`). Des classes précisent un
widget : `headline`, `fab`, `medium`, `shape-tl|tr|bl|br`. Les autres systèmes
les ignorent. Les mouvements (`Motion.java`) valent dans les deux modes.

## Boucle et cycle de vie

- Le *main looper* appartient à Android : `Backend::has_external_loop()` vaut
  `true`, `Application::exec` rend la main tout de suite.
- Une seule activité, `NativeUiActivity`. Elle garde ses vues à une rotation
  ou un changement de thème (`configChanges`).
- Android garde souvent le **processus** après avoir détruit l'activité : la
  fonction de l'application est alors appelée une seconde fois. Ne rien garder
  de la première dans un `static`.
- `onStop` → `ApplicationSuspended`, `onStart` → `ApplicationResumed`.

## Faire une application

En Rust ; pour Java, Kotlin, C et C++, voir [docs/ffi/mobile.md](../ffi/mobile.md).

1. La fonction de l'application dans une bibliothèque :

   ```toml
   [lib]
   crate-type = ["cdylib", "rlib"]
   ```

   ```rust
   pub fn app() { /* Application, MainWindow… */ app.exec(); }
   nativeui_mobile::entry_point!(app);
   ```

2. Un projet Gradle : copier `demos/carnet/android` (manifeste, icône,
   `build.gradle`). Il compile la partie Java du backend et lance `cargo` avec
   l'éditeur de liens du NDK. Changer `applicationId`, `crate`, et la
   métadonnée `ax.ibr.nativeui.library` du manifeste.

3. Construire et installer (SDK 35, NDK 27, JDK 17+, Gradle 8.11+) :

   ```sh
   rustup target add aarch64-linux-android
   cd demos/carnet/android
   gradle installDebug                 # téléphone ARM
   gradle installDebug -Pabis=x86_64   # émulateur sur PC
   adb logcat -s NativeUI              # messages et paniques Rust
   ```

**Autorisations.** Chaque `Permission` demandée doit aussi figurer dans le
manifeste (`<uses-permission>`). Sinon `request_permission` répond `Failed` et
nomme la ligne qui manque.

**Partager ou faire glisser des fichiers.** L'application déclare le fournisseur
de NativeUI, qui ne donne que les fichiers choisis, en lecture seule :

```xml
<provider
    android:name="ax.ibr.nativeui.SharedFiles"
    android:authorities="${applicationId}.nativeui.files"
    android:exported="false"
    android:grantUriPermissions="true" />
```

Sans lui, `system::share` répond `Failed` avec cette explication, et
`set_drag_files` est signalé comme non pris en charge.

## Essais sans appareil

`crates/nativeui-backend-android/essais/lancer.sh` : voir
[LISEZMOI.md](../../crates/nativeui-backend-android/essais/LISEZMOI.md).

## Limites

| Sujet | État |
|---|---|
| Fenêtres | un écran à la fois ; une seconde fenêtre recouvre la première |
| Dialogues de fichiers | sélecteur du système ; l'application reçoit une **copie**, dans son cache |
| Glisser-déposer | un appui long emporte les fichiers ; sans bouger, il ouvre le menu contextuel. Un fichier reçu est une **copie**. Pas les lignes d'une liste |
| Corbeille, gestionnaire de fichiers | `Unsupported` |
| Extensions natives | `nativeui::native::android::{with_activity, with_view}` ; pas de rappel Java → application |
| Services, tâches de fond, notifications planifiées | hors de NativeUI |

# nativeui-backend-winui

Backend Windows de NativeUI : **WinUI 3** (Windows App SDK 2.7), application
non empaquetée, appelée depuis Rust via `windows-rs`.

## Ce que fait le backend

| Contrat NativeUI         | WinUI 3                                                                  |
|--------------------------|--------------------------------------------------------------------------|
| Fenêtre                  | `Window` + `TitleBar` (contenu étendu dans la barre de titre)            |
| Pages / barre latérale   | `NavigationView` (`PaneDisplayMode=Auto`, bouton du volet dans `TitleBar`) |
| Recherche                | `AutoSuggestBox` dans la `TitleBar`                                      |
| Actions                  | `CommandBar` (principales + menu « … »)                                  |
| Matériaux                | `MicaBackdrop` (Base / BaseAlt), `DesktopAcrylicBackdrop`, `AcrylicBrush` |
| Boîtes, grilles, pile    | `Grid` (lignes/colonnes recalculées comme `hexpand`/`vexpand` de GTK)    |
| Carte                    | `Border` (styles `Nui.Card*` thémés clair/sombre)                        |
| Textes, icônes, badges   | Rampe typographique Fluent, glyphes Segoe Fluent Icons                   |
| Saisie                   | `TextBox`, `PasswordBox`, `AutoSuggestBox`, `ToggleSwitch`, `ComboBox`   |
| Segments, listes         | `SelectorBar`, `ListView`                                                |
| Volets scindés           | `Grid` à trois pistes + poignée (capture du pointeur, curseur ↔/↕)      |
| Onglets de documents     | `TabView` (fermeture demandée à l'application)                          |
| Menus, raccourcis        | `MenuBar` sous la barre de titre, `KeyboardAccelerator`                  |
| Canvas (vues dessinées)  | `UserControl` focalisable + `Canvas` XAML (`Rectangle`, `TextBlock`)     |
| Presse-papiers           | API Win32 (`CF_UNICODETEXT`)                                             |
| Images                   | `SoftwareBitmapSource` (RGBA → BGRA prémultiplié)                        |
| Minuteries, autre thread | `DispatcherQueueTimer`, `DispatcherQueue::TryEnqueue`                    |
| Capture PNG              | `PrintWindow(PW_RENDERFULLCONTENT)` + encodeur PNG interne               |

Windows 11 : Mica, Acrylic et volet compact. Windows 10 : Acrylic (repli
déjà décidé par `nativeui-core`). La couleur d'accent de l'utilisateur
n'est jamais forcée (`set_accent_color` est ignoré, comme le veut Fluent).

## Lancer sur Windows

1. Rust avec la chaîne **MSVC** (`rustup default stable-x86_64-pc-windows-msvc`)
   et les Build Tools de Visual Studio (C++).
2. Le **Windows App Runtime 2.7** :
   <https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe>
   (sinon Windows propose de l'installer au premier lancement).
3. ```powershell
   cargo run -p nativeui --example orbit
   ```

`build.rs` télécharge une fois `Microsoft.WindowsAppRuntime.Bootstrap.dll`
(paquet NuGet `Microsoft.WindowsAppSDK.Foundation` 2.7.2) et la copie à côté
des exécutables. Hors ligne : `NATIVEUI_WINAPPSDK_BOOTSTRAP_DLL=chemin\dll`
ou `NATIVEUI_WINUI_NO_DOWNLOAD=1` puis copie à la main. Pour distribuer une
application, livrez cette DLL avec l'exécutable.

## Vérifier depuis Linux ou macOS

```sh
rustup target add x86_64-pc-windows-msvc
cargo check -p nativeui --examples --target x86_64-pc-windows-msvc
cargo test -p nativeui-backend-winui   # styles XAML et encodeur PNG
```

## Régénérer les liaisons

`src/bindings.rs` est généré (`windows-bindgen`, style minimal) à partir des
métadonnées du Windows App SDK. Les `.winmd` ne sont pas redistribuables :
ils sont téléchargés dans `target/winmd/`, jamais versionnés.

```sh
python3 crates/nativeui-backend-winui/tools/fetch_winmd.py 2.7.2
cargo run --manifest-path crates/nativeui-backend-winui/tools/bindgen/Cargo.toml
```

Un type WinUI manquant s'ajoute dans `FILTERS` (`tools/bindgen/src/main.rs`).

## À valider sur une vraie machine

Le code est vérifié par le compilateur (cible Windows) mais n'a pas encore
été lancé. Points à regarder en premier : le chargement des dictionnaires
XAML (`style.rs`), la capture `PrintWindow`, la teinte des boutons de
la barre de titre en thème sombre, et la couleur des `ProgressBar` à tonalité
quand le thème change pendant l'exécution.

## Livrer une application autonome

`python tools/windows/autonome.py target/release/app.exe sortie/` met WinUI à
côté de l'application (environ 50 Mo, 15 une fois compressés) et déclare ses
classes dans le manifeste de l'exécutable. Rien n'est alors à installer sur le
PC. Windows 10 1903 ou plus récent.

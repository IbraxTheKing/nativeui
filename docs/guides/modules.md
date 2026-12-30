# Écrire un module

Un module est une crate Cargo qui ajoute des widgets ou des services à NativeUI. Il n'y
a pas de greffons chargés à l'exécution : une application choisit ses modules dans son
`Cargo.toml`, et le compilateur vérifie qu'ils vont ensemble.

## Les modules officiels

| Crate | Apporte |
|---|---|
| [`nativeui-data`](../../crates/nativeui-data/README.md) | tableau trié et virtualisé, vue triée et filtrée d'une liste, chargement en arrière-plan |
| [`nativeui-charts`](../../crates/nativeui-charts/README.md) | graphiques en lignes, aires et barres |
| [`nativeui-workspace`](../../crates/nativeui-workspace/README.md) | documents en onglets, panneaux, disposition enregistrée |
| `nativeui-mobile` | écrans empilés, gestes, zones sûres |

Les trois premiers suivent exactement le contrat ci-dessous, sans accès privilégié : ils
servent d'exemples.

## Le contrat

1. **Ne dépendre que de `nativeui`.** `nativeui-platform` et `nativeui-core` changent dans
   les versions mineures ([règles](../architecture/stabilite-api.md#contrat-des-backends)) ;
   `nativeui` non. Les tests peuvent s'en servir.
2. **Prendre une version compatible, pas une version exacte** : `nativeui = "1"`. Deux
   versions de NativeUI dans une application ne partageraient ni fenêtre ni état.
3. **Aucun état global.** Le module crée ses objets quand l'application le demande, sur le
   thread de l'interface. Rien ne s'exécute parce que la crate est présente.
4. **Dire ce qui manque.** Un service absent d'un système rend `PlatformError`, un widget
   vérifie `Capability` ; jamais d'échec silencieux.
5. **Libérer avec le widget.** `Component` coupe les abonnements ; `on_destroy` fait le
   reste.
6. **Être accessible** : tout au clavier, un nom et un rôle pour ce qui est dessiné.
7. **Suivre le thème** : couleurs de `canvas.appearance()` ou des styles `.nuis`, pas de
   couleur fixe pour le texte et les fonds.
8. **Ne pas imposer de moteur asynchrone.** Recevoir ses résultats par un canal de NativeUI
   (`channel`, `latest_channel`) marche avec un thread, Tokio ou autre chose.

## Dans les vues et les outils

`markup::register_element` ajoute le widget du module aux vues `.nuiv`. Un
[fichier de composants](../architecture/outils.md#composants-dun-module), nommé dans le
`Cargo.toml`, le fait apparaître dans la complétion et la palette d'un éditeur :

```toml
[package.metadata.nativeui]
components = "nativeui-components.json"
```

## Nom et version

Les noms `nativeui-*` de ce dépôt sont ceux des modules officiels. Pour les autres,
`nativeui-contrib-…` ou un nom à soi évite la confusion.

Un module a sa propre version. Il expose des types de `nativeui` : passer à une nouvelle
version **majeure** de NativeUI est donc une rupture pour lui aussi. Suivre les versions
mineures n'en est pas une. Demander la plus petite version qui contient ce dont le module
se sert.

## Squelette

```toml
[package]
name = "nativeui-contrib-notes"
version = "0.1.0"
edition = "2021"

[dependencies]
nativeui = "1"

[dev-dependencies]
nativeui-core = "1"      # le backend sans écran, pour les tests
```

```rust
use nativeui::prelude::*;

/// Note de zéro à cinq.
#[derive(Clone)]
pub struct Rating(Component<State>);

struct State {
    value: Property<u32>,
}

impl Widget for Rating {
    fn widget_id(&self) -> WidgetId {
        self.0.widget_id()
    }
}
```

La suite est celle de tout composant : [guide](composants.md). Le widget se place alors
dans une disposition comme ceux de NativeUI, et reçoit toutes les méthodes de `WidgetExt`.

## Tester

`RecordingBackend` joue le système sans écran, sur n'importe quelle machine :

```rust
let backend = RecordingBackend::new(presets::windows11());
nativeui_core::Context::install(backend.clone());
let note = Rating::new();
backend.fire(UiEvent::Clicked(note.widget_id()));
```

Les jeux `presets` imitent chaque système : essayer au moins celui qui a le moins de
capacités. `NATIVEUI_STRICT=1` arrête le programme sur une propriété sans effet. Exemples
complets : [`table.rs`](../../crates/nativeui-data/tests/table.rs),
[`chart.rs`](../../crates/nativeui-charts/tests/chart.rs).

## Officiel ou communautaire

| | Officiel | Communautaire |
|---|---|---|
| Où | ce dépôt | le dépôt de son auteur |
| Essayé | en CI, sur les cinq systèmes | par son auteur |
| Mis à jour avec NativeUI | dans la même pull request | par son auteur |

Un module devient officiel s'il sert à beaucoup d'applications, respecte ce contrat et si
quelqu'un s'engage à le suivre. Sinon, une ligne dans la liste des modules
communautaires suffit : la proposer par une pull request sur ce guide.

### Modules communautaires

Aucun pour l'instant.

# Les couches et leurs responsabilités

[Fiche technique](fiche-technique.md), § 1. Chaque couche a un rôle, et ne
connaît que celles du dessous. `tools/verifier_couches.py` refuse en CI une
dépendance qui remonte ou qui saute de côté.

```
application Rust          application C, puis d'autres langages
   │                               │
   │                          nativeui-ffi   interface C de nativeui (nativeui-jni pour Java)
   │
   ├── nativeui-mobile      écrans, gestes, zones sûres
   ├── nativeui-data · nativeui-charts · nativeui-workspace
   │       │                modules, comme ceux de tiers
   │       │
   └── nativeui             fenêtres, widgets, dispositions, services
           │  │  └───────── nativeui-editor   moteur d'édition (facultatif)
           │  │
           │  └── nativeui-core    état, signaux, canaux, arbre logique
           │          │
           │    nativeui-platform  contrat : Backend, Mutation, UiEvent, capacités
           │          │
           └── nativeui-backend-*  GTK 4 · WinUI 3 · AppKit · Android · UIKit
```

À côté, `nativeui-tooling` sert les éditeurs et la CI : elle lit les vues et les projets
à partir de Core et de Platform, et aucune application n'en dépend. Son aperçu reprend la
mise en page de `nativeui-backend-uikit`, écrite en Rust pur
([outils](outils.md)).

`nativeui-devtools` (simulateur d'iPhone, inspecteur) se place entre `nativeui` et un
backend, par la seule feature `devtools`, éteinte par défaut : le simulateur est un backend,
l'inspecteur en enveloppe un ([simulateur](simulateur.md), [inspecteur](outils.md#inspecteur)).

## Qui fait quoi

| Couche | Crate | Responsable de | N'a pas à |
|---|---|---|---|
| **Platform** | `nativeui-platform` | le contrat : types échangés, trait `Backend`, capacités, erreurs | contenir un comportement ou un état |
| **Core** | `nativeui-core` | l'état (`Property`, `Signal`, `ListModel`), les canaux, l'arbre logique, les durées de vie, les styles, le choix des matériaux | connaître un widget précis, un système ou un service |
| **Framework** | `nativeui` | les fenêtres, widgets, dispositions, événements et focus, avec une API agréable | appeler un toolkit |
| **Services** | `nativeui`, modules `system` et `clipboard` | presse-papiers, dialogues, fichiers, notifications, adresses | dépendre d'un widget (une fenêtre parente est facultative) |
| **Backends** | `nativeui-backend-*` | traduire `Mutation` en objets natifs et leurs signaux en `UiEvent` | se connaître entre eux, ou connaître le Core |
| **Autres langages** | `nativeui-ffi`, `nativeui-jni` | exposer `nativeui` en C : handles, erreurs, rappels ([contrat](../ffi/contrat.md)) ; passer ces fonctions à Java | ajouter un comportement |
| **Modules** | `nativeui-editor`, `nativeui-mobile`, `nativeui-data`, `nativeui-charts`, `nativeui-workspace`, fonctionnalités Cargo de `nativeui` | ce dont toutes les applications n'ont pas besoin | être requis par une couche plus basse |
| **Développement** | `nativeui-devtools` | essayer l'application sur un iPhone imité, l'observer en marche | entrer dans une application publiée |
| **Outils** | `nativeui-tooling` | le registre des composants, la lecture et la modification des vues, l'aperçu simulé, le serveur de langage | ouvrir une fenêtre, ou être requise par une application |

### Où ranger une nouveauté

1. Un backend doit la connaître (nouvelle propriété, nouveau service) : le type va
   dans **Platform**, avec une capacité si tous les systèmes ne l'ont pas.
2. C'est un mécanisme dont *toutes* les couches hautes ont besoin et qui ne parle
   d'aucun widget : **Core**. Être commun à plusieurs systèmes ne suffit pas.
3. C'est un widget ou un service : **Framework**.
4. Une application normale peut s'en passer : **module**, derrière une
   fonctionnalité Cargo ou dans sa crate.

Une nouvelle crate se justifie par l'une de ces raisons : des dépendances que les
autres ne doivent pas subir, un usage possible sans NativeUI, ou un rythme de
version à part. Sinon, un module suffit.

`nativeui-data`, `nativeui-charts` et `nativeui-workspace` ont leur rythme de version et
ne dépendent que de `nativeui` : ils prouvent que l'API publique suffit à un module
tiers ([contrat](../guides/modules.md)).

## Fondamental et facultatif

Toujours là : widgets, fenêtres, dispositions, services, canaux, accessibilité,
listes virtualisées, `Canvas`.

| Fonctionnalité Cargo de `nativeui` | Apporte | Par défaut |
|---|---|---|
| `markdown` | `Markdown`, `RichText::set_markdown` | oui |
| `views` | vues `.nuiv`, chargement des feuilles `.nuis` ; active `markdown` | oui |
| `editor` | `CodeEditorView`, `nativeui::editor` | oui |

```toml
nativeui = { version = "1", default-features = false, features = ["markdown"] }
```

`nativeui-mobile` ne demande aucune de ces trois parties : elles restent le choix
de l'application. Retirer une fonctionnalité, ou en rendre une facultative, est une
rupture au sens de [stabilite-api.md](stabilite-api.md) ; en ajouter une ne l'est
pas.

## Se servir des couches basses

- **Core seul** (`nativeui-core`) : état, signaux, modèles et canaux, avec le
  backend sans écran `testing::RecordingBackend`. C'est ainsi que se teste la
  logique d'une application.
- **Core et un backend**, sans `nativeui` : `Context` crée et règle des widgets
  par `WidgetKind` et `Prop`. Exemple complet :
  `cargo run -p nativeui-backend-gtk --example bas_niveau`.
- **Platform et un backend**, sans le Core : la suite de conformité travaille
  ainsi, par les seules `Mutation`.
- **`nativeui-editor` seul** : le moteur d'édition n'a besoin d'aucun toolkit.

`Context` suit la règle de version du
[contrat des backends](stabilite-api.md#contrat-des-backends), pas celle de
`nativeui`.

## Ce que la CI vérifie

- aucune dépendance entre couches hors de ce tableau (les dépendances de test
  sont libres) ;
- aucune dépendance extérieure hors des backends, sauf les deux tables Unicode du
  moteur d'édition ;
- `nativeui` compile sans ses parties facultatives, et avec chacune seule.

# Suite de conformité et CI

Fiche d'évolution, § 12 : « Un backend qui compile n'est pas
nécessairement fonctionnel. »

## `nativeui-conformance`

Crate commune qui pilote un **vrai** backend à travers le seul contrat
`Backend` (aucun accès à ses détails internes), dans sa boucle
d'événements, un cas par tour de boucle :

| Cas | Vérifie |
|---|---|
| `capacites.coherentes` | validation déclarée ≥ `CoreFeatures` ⇒ aucune capacité du cœur absente ; plateforme correcte ; capacités non déclarées listées |
| `fenetre.ouverture` | création, contenu et affichage d'une fenêtre |
| `ecran.mesures` | `ScreenChanged` reçu à la première présentation, avec une place utile positive (si `ScreenMetrics`) |
| `widgets.creation_destruction` | chaque `WidgetKind` créé, inséré, retiré, détruit (et détruit sans avoir été inséré) |
| `proprietes.communes` | visibilité, activation, info-bulle, tailles, marges, expansion, alignements sur chaque type |
| `proprietes.specifiques_et_modeles` | texte, valeurs, styles ; listes (`ListItems`, `ListItemsSplice`), arborescences, dessin |
| `mise_en_page.positions` | deux libellés d'une boîte verticale ne se chevauchent pas (`WidgetBounds`) |
| `mise_en_page.volet_masque` | un volet masqué laisse toute la place à l'autre et retrouve sa taille en revenant (`WidgetBounds`) |
| `mise_en_page.taille_minimale` | un widget reçoit au moins la taille demandée par `MinSize` (`WidgetBounds`) |
| `fenetre.active` | `WindowActivated` à l'activation, jamais deux fois le même état (`WindowFocusEvents`) |
| `focus.canvas` | `Prop::Focus` sur un canvas puis sur un champ : `FocusChanged` vrai, puis faux |
| `focus.clavier` | `Prop::Focus` sur un champ, puis l'autre, puis sa destruction : `KeyboardFocus` suit, jamais deux fois le même (`FocusEvents`) |
| `destruction.silence` | un sous-arbre détruit (défilement, saisie, dessin, valeur) n'émet plus rien |
| `evenements.defilement` | `ScrollOffset` puis `ViewportChanged` (`ViewportEvents`) |
| `minuteurs` | un minuteur s'arrête quand son rappel renvoie `false` ; `stop_timer` empêche le déclenchement |
| `thread_ui.dispatcher` | une closure postée depuis un autre thread s'exécute sur le thread UI |
| `thread_ui.ordre` | `invoke` depuis le thread UI n'exécute rien tout de suite ; 500 closures d'un autre thread arrivent dans l'ordre |
| `presse_papiers` | écriture puis relecture ; `Unsupported` si non déclaré |
| `erreurs_explicites` | une capacité non déclarée renvoie `Unsupported`, une capacité déclarée ne le renvoie pas |
| `accessibilite` | propriétés `Accessible*` sur une vue dessinée et un champ |
| `accessibilite.relue` | relu auprès du système, un bouton ou une case dessinés ont le rôle, le nom et l'aide d'un vrai ; cocher se lit (`AccessibilityInspection`) |
| `clavier.champ` | chaque type de clavier s'applique à un champ (si `SoftKeyboard`) |
| `extensions_natives` | `Backend::native()` concorde avec `Capability::NativeHandles` |
| `apparence` | `appearance()` et changement de thème |
| `cycle_de_vie.fenetres` | seconde fenêtre ouverte, fermée et détruite |
| `thread_ui.sans_reentrance` | pendant toute la suite, aucun événement reçu au milieu d'une mutation |
| `fermeture` | la fenêtre de test se ferme et se détruit |

`cargo test -p nativeui-conformance` compare ce tableau aux cas réellement
lancés, et chaque backend officiel compare ses capacités à celui de
[capacites.md](capacites.md) : la documentation ne peut plus s'en écarter sans que
la CI échoue.

Les propriétés qu'un backend signale comme non appliquées ne font pas
échouer la suite : elles sont listées dans les remarques du rapport, qui
sert de matrice de prise en charge.

```sh
# Linux (écran réel ou Xvfb)
NATIVEUI_CONFORMANCE=1 xvfb-run -a cargo test -p nativeui-backend-gtk --test conformite -- --nocapture
# Windows / macOS
NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-winui --test conformite -- --nocapture
NATIVEUI_CONFORMANCE=1 cargo test -p nativeui-backend-appkit --test conformite -- --nocapture
```

`NATIVEUI_CONFORMANCE_REPORT=rapport.md` écrit le rapport Markdown. La
suite passe aussi sur le backend d'enregistrement (`cargo test -p
nativeui-conformance`), ce qui teste la suite elle-même.

Elle a déjà trouvé cinq défauts :

- un `ScrollOffset` envoyé avant la mise en page était perdu ; les backends le
  retiennent jusqu'à ce que le contenu soit assez haut ;
- sous GTK, une closure postée depuis le thread UI s'exécutait tout de suite, au
  milieu du code appelant ;
- sous macOS, `Resized` et d'autres événements revenaient pendant la mutation qui
  les provoquait ;
- sous Windows, `bounds` d'un texte ignorait sa taille minimale ;
- sous Android, un `ScrollOffset` faisait revenir `ViewportChanged` pendant la
  mutation elle-même.

## CI (`.github/workflows/ci.yml`)

| Tâche | Compile | Tests | Conformité |
|---|---|---|---|
| Linux (ubuntu-24.04) | tout l'espace de travail, clippy (`correctness`) | `cargo test --workspace` | GTK sous Xvfb, **bloquante** |
| API (ubuntu-24.04) | `nativeui` avec Rust 1.85, puis sans chaque partie facultative | documentation complète, `tools/verifier_api.sh`, `tools/verifier_couches.py` | sans objet |
| Windows (windows-2022) | backend WinUI, exemples | cœur et API | WinUI après installation du Windows App Runtime 2.7, **bloquante** |
| macOS (macos-latest) | backend AppKit, exemples | cœur et API | AppKit, **bloquante** |
| Android (ubuntu-24.04) | bibliothèque et APK de démonstration | `CarnetTest`, de bout en bout | dans une JVM (Robolectric), **bloquante** |
| iOS (macos-15) | iPhone et simulateur | capture de Carnet | UIKit dans le simulateur, **bloquante** |

Les rapports de conformité sont publiés comme artefacts de chaque exécution
et affichés dans le journal. Les tests `conformite` n'utilisent pas le
harnais de test (`harness = false`) : AppKit exige le thread principal.

Une exécution complète compte 27 cas. Un cas est **sauté**, avec sa raison, quand
la capacité n'est pas déclarée, ou quand la session de test n'active aucune fenêtre
(focus, fenêtre active).

## États de validation (§ 12.1)

| Backend | Déclaré | Justification |
|---|---|---|
| GTK 4 | `Conformance` | suite commune sous Xvfb ; écran et clavier virtuel sans objet |
| WinUI 3 | `Conformance` | suite commune en CI Windows ; écran et clavier virtuel sans objet |
| AppKit | `Conformance` | suite commune en CI macOS ; écran et clavier virtuel sans objet ; composition d'un `Canvas` : `tests/saisie.rs` |
| Android | `Starts` | `demos/carnet` parcourue à la main dans un émulateur Android 11 ; suite commune passée, mais dans une JVM sur le framework Android 15 ; aucun téléphone ([android.md](android.md)) |
| UIKit | `Starts` | suite commune en CI, dans le simulateur d'iPhone ; Carnet démarre, pas encore parcourue à la main ; aucun iPhone ([ios.md](ios.md)) |

`RealHardware` (dernier niveau) attend des essais sur les machines et
versions du système annoncées.

# Code `unsafe`

Relu en entier le 30 décembre 2026.

## Où il est permis

| Crates | Règle |
|---|---|
| `nativeui`, `nativeui-core`, `nativeui-platform`, `nativeui-editor`, `nativeui-mobile`, `nativeui-conformance`, modules `nativeui-data`, `nativeui-charts`, `nativeui-workspace` | `#![forbid(unsafe_code)]` : aucun, et le compilateur refuse d'en ajouter |
| les cinq backends | permis pour appeler le système ; chaque bloc dit pourquoi il est correct |
| `nativeui-ffi`, `nativeui-jni` | permis pour les pointeurs reçus d'un autre langage, vérifiés avant usage ([contrat](../ffi/contrat.md)) |

`tools/verifier_unsafe.sh`, lancé en CI, refuse un tel bloc sans son commentaire
`// SAFETY: …`. Seules les liaisons WinRT générées en sont exemptées.

## À quoi il sert

- **GTK, Android** : une poignée de blocs, là où les bibliothèques n'ont pas de version sûre.
- **AppKit, UIKit** : appels Objective-C que `objc2` ne peut pas vérifier : méthodes
  héritées, constantes, actions, pointeurs donnés aux blocs.
- **WinUI** : appels Win32 (presse-papiers, dialogues de fichiers, capture, démarrage).

## Règles suivies

- Tout objet de l'interface reste sur le thread principal. Les seuls types déclarés `Send`
  sont le délégué de glissement (`swipe.rs`, un identifiant) et un fichier WinRT
  (`dnd.rs`, classe agile).
- Une cible d'action ou un délégué est gardé avec sa vue : AppKit et UIKit n'en gardent
  qu'une référence faible.
- Un abonnement à une notification ou aux touches est une valeur (`Observer`,
  `KeyMonitor` sous macOS) : la lâcher le retire.
- Une taille venue du système ou d'une autre application borne la lecture.

## Ce que la relecture a trouvé

| Défaut | Correction |
|---|---|
| macOS : des abonnements jamais retirés gardaient en mémoire les vues détruites (zone défilante, `FlowBox`, popover) | `Observer`, testé par `tests/memoire.rs` |
| macOS : une fenêtre détruite restait en mémoire avec ses raccourcis | `KeyMonitor` |
| Windows : lecture du presse-papiers bornée par le seul zéro final | bornée par la taille du bloc |

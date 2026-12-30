# Changer de version

Ce que chaque version peut contenir est fixé par [stabilite-api.md](../architecture/stabilite-api.md) :
dans la 1.x, rien de stable n'est retiré. Le détail de chaque version est au
[journal](../../CHANGELOG.md).

## La marche à suivre

1. Lire « Rupture » et « Incompatible » au journal, entre votre version et la nouvelle.
2. Mettre à jour, puis `cargo check`. Un avertissement `deprecated` donne le nouveau nom :
   l'ancien marche encore jusqu'à la 2.0.
3. Lancer l'application avec `NATIVEUI_STRICT=1` : elle s'arrête si une propriété n'a pas
   d'effet sur ce système.
4. La regarder sur chaque système livré. L'apparence suit le système et peut changer, même
   dans une version corrective du toolkit.

Rester sur une version précise :

```toml
nativeui = { git = "https://github.com/IbraxTheKing/nativeui", tag = "1.0.0-rc.2" }
```

## De 1.0.0-rc.2 à la suivante

Deux ruptures, faites avant la 1.0.0 pour ne pas les faire après.

| Votre code | Ce qui change | À faire |
|---|---|---|
| envoie un `Receiver` à un autre thread | il n'est plus `Send` : il n'y recevait rien | le garder sur le thread de l'interface, et y envoyer le `Sender` |
| `rx.attach(…)` en dernière expression d'une fonction `-> ()` | `attach` et `attach_batch` rendent une `Connection` | ajouter `;`, ou la confier : `widget.own(rx.attach(…))` |

Et un comportement : `Sender::send` sur un canal plein, depuis le thread de l'interface,
panique au lieu de bloquer l'application pour toujours. Utiliser `try_send` à cet endroit.

## De 0.1.0 à 1.0.0-rc.1

- Les énumérations destinées aux applications (`Key`, `StandardIcon`, `Tone`…) sont
  `#[non_exhaustive]` : un `match` prend une branche `_`.
- Cinq noms ont changé ; les anciens marchent encore :

| Avant | Après |
|---|---|
| `grab_focus()` | `set_focus()` |
| `set_max_width()` | `set_maximum_width()` |
| `add_style_class()` | `add_native_class()` |
| `TreeView::select()` | `TreeView::set_selected()` |
| `KeyCode` | `Key` |

## Pour l'auteur d'un module ou d'un backend

- Un **module** dépend de `nativeui` seul : la règle est la même que pour une application.
- Un **backend** suit le contrat de `nativeui-platform`, qui peut grandir dans une version
  mineure : dépendre de `~1.0`, et laisser le compilateur montrer les variantes à traiter.

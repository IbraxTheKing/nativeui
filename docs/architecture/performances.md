# Performances

Des mesures à refaire avant et après une modification, sur la même machine. Aucune
n'échoue : les temps varient trop d'une machine à l'autre. Ce qui est **vérifié** par des
tests, c'est la quantité de travail : nombre de widgets d'une grande liste, lignes relues,
mutations envoyées.

```sh
cargo bench -p nativeui-core                              # le Core seul
cargo run --release -p nativeui --example mesures         # le vrai toolkit
```

Sur GitHub, Actions → Mesures → Run workflow donne les chiffres de Linux, Windows et macOS.

## Le Core

Linux, processeur de serveur à 2,3 GHz, 30 décembre 2026.

| Opération | Temps |
|---|---|
| `Signal::emit`, 1 abonné ; 100 abonnés | 13 ns ; 304 ns |
| `Property::set`, valeur différente | 14 ns |
| Une `Property` liée à un widget, jusqu'au backend | 54 ns |
| Une valeur dans un canal, envoi et livraison | 32 ns |
| `ListModel::push`, un abonné | 14 ns |

## Avec GTK

Même machine, sans carte graphique, écran virtuel.

| Mesure | Temps |
|---|---|
| Application prête | 77 ms |
| Première liste d'un million de lignes affichée | 210 ms |
| Sauter ailleurs dans cette liste, médiane ; 95 % | 1,2 ms ; 4,8 ms |
| Widgets de cette liste | 38 |
| Créer et placer un `Label` | 25 µs |
| Changer son texte | 1,1 µs |
| Remettre le même texte | 0,6 µs |

Les trois dernières lignes sont mesurées avec `GTK_A11Y=none`. Avec le bus d'accessibilité
de GNOME, GTK annonce chaque création et chaque changement : 340 µs et 180 µs sur cette
machine. C'est le prix d'une interface lisible par Orca, et une raison de plus d'employer
`VirtualListView` plutôt que des milliers de widgets.

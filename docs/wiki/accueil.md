# NativeUI

Une seule description d'interface, les vrais contrôles de chaque système : GTK 4 sous Linux, WinUI 3 sous Windows, AppKit sous macOS, et ceux d'Android et d'iOS. En Rust, et aussi en C, C++, Python, Java, Kotlin, C# et Swift.

![Orbit, l'application d'exemple, sous GNOME](../screenshots/gnome-01-sidebar.png)

## Par où commencer

| Vous voulez… | Lisez |
|---|---|
| écrire votre première application en Rust | [Démarrer](../guides/demarrage.md) |
| la même chose dans un autre langage | [C](../ffi/c.md) · [C++](../ffi/cpp.md) · [Python](../ffi/python.md) · [Java](../ffi/java.md) · [Kotlin](../ffi/kotlin.md) · [C#](../ffi/csharp.md) · [Swift](../ffi/swift.md) |
| relier l'interface à vos données | [État et événements](../guides/etat-et-evenements.md) |
| décrire l'interface dans un fichier | [Vues et styles](../vues-et-styles.md) |
| viser un téléphone | [Couche mobile](../architecture/mobile.md) |
| créer votre propre widget | [Écrire un composant](../guides/composants.md) |
| savoir ce qui marche sur chaque système | [Capacités](../architecture/capacites.md) |
| passer à une nouvelle version | [Changer de version](../guides/migration.md) · [Journal](../../CHANGELOG.md) |

## La référence

{langages}

En Rust, l'essentiel tient en quelques pages :

- **La structure** : [Application](rust/application.md), [Fenêtres et navigation](rust/fenêtres-et-navigation.md), [Dispositions](rust/dispositions.md), [Conteneurs](rust/conteneurs.md)
- **Le contenu** : [Textes](rust/textes.md), [Boutons et menus](rust/boutons-et-menus.md), [Saisie](rust/saisie.md), [Listes et arbres](rust/listes-et-arbres.md), [Images et retours](rust/images-et-retours.md), [Dialogues](rust/dialogues.md)
- **Les données** : [État](rust/état.md), [Threads et canaux](rust/threads-et-canaux.md)
- **Le système** : [Services](rust/services.md), [Capacités et erreurs](rust/capacités-et-erreurs.md), [Accessibilité](rust/accessibilité.md)
- **L'allure** : [Apparence](rust/apparence.md), [Styles et thèmes](rust/styles-et-thèmes.md), [Animations](rust/animations.md), [Dessin](rust/dessin.md)

Les [méthodes communes](rust/méthodes-communes.md) s'appliquent à tous les widgets : la page à garder ouverte.

## Lire une fiche

Chaque élément public a la sienne : son rôle, sa signature, ses méthodes et ses variantes. En Rust, la ligne sous le titre donne le chemin à importer ; `nativeui::prelude::*` veut dire que l'élément vient avec `use nativeui::prelude::*;`.

Une page se corrige dans le [dépôt](https://github.com/IbraxTheKing/nativeui), pas ici : le wiki est refait à chaque changement de `main`.

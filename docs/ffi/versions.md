# Versions de l'interface C

Deux numéros, qui avancent séparément :

- la version de **NativeUI** (`nui_version`), celle des crates ;
- la version de l'**ABI** (`nui_abi_version`, `NUI_ABI_VERSION_MAJOR` et `_MINOR`) :
  ce qu'un programme déjà compilé attend de la bibliothèque.

NativeUI peut changer de version majeure sans que l'ABI bouge, et l'inverse.

## Aujourd'hui : 0.3, provisoire

Tant que la version majeure est **0**, une version mineure peut tout changer. L'ABI
passera à 1.0 quand les liaisons C++ et Python l'auront mise à l'épreuve : un défaut de
conception se corrige avant, pas après.

## À partir de la 1.0

| Changement | Version |
|---|---|
| nouvelle fonction, constante ou type d'événement | mineure |
| nouveau champ **à la fin** de `NuiEvent` | mineure |
| fonction retirée, paramètre ou type changé, constante renumérotée | majeure |
| champ ajouté à une autre structure, ou retiré de n'importe laquelle | majeure |
| comportement contraire à celui que décrit l'en-tête | majeure |

`nativeui.hpp` ne fait pas partie de l'ABI : compilé avec l'application, il suit la
bibliothèque avec laquelle il est livré.

Une fonction remplacée reste jusqu'à la version majeure suivante, et l'en-tête dit par
quoi la remplacer. Les fonctions `nui_test_*` servent aux essais : aucune garantie.

`tools/entete_c.py --abi origin/main` compare l'en-tête à celui d'une révision et refuse
un changement que le numéro n'annonce pas. La CI le lance sur chaque pull request.

## Nom de la bibliothèque

Le nom que demande un programme porte la version majeure de l'ABI, pour que deux
versions puissent vivre côte à côte :

| Système | Pour lier | À livrer |
|---|---|---|
| Linux | `libnativeui_c.so` | `libnativeui_c.so.0` |
| macOS | `libnativeui_c.dylib` | `libnativeui_c.0.dylib` |
| Windows | `nativeui_c.lib` | `nativeui_c.dll`, avec l'application |

## Vérifier au chargement

Un programme C lié normalement n'a rien à faire. Une liaison qui charge la bibliothèque
elle-même compare d'abord les versions :

```c
uint32_t abi = nui_abi_version();
int ok = abi >> 16 == NUI_ABI_VERSION_MAJOR && (abi & 0xFFFF) >= NUI_ABI_VERSION_MINOR;
/* Avec une version majeure 0, exiger l'égalité des deux nombres. */
```

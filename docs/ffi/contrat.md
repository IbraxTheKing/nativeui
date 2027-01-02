# Contrat de l'interface C

NativeUI est écrit en Rust. Les autres langages passent par une interface C, la
seule frontière : `include/nativeui.h` et la bibliothèque `nativeui_c`, produites
par la crate `nativeui-ffi`. Elle traduit, elle ne réimplémente rien.

```
C ──────────────┐
C++ ────────────┤
Python ─────────┤
Java, Kotlin ───┼── nativeui.h ── nativeui-ffi ── nativeui ── backend du système
C# ─────────────┤
Swift ──────────┘
```

Pour s'en servir : [C](c.md), [C++](cpp.md), [Python](python.md), [Java](java.md),
[Kotlin](kotlin.md), [C#](csharp.md), [Swift](swift.md) ; sur téléphone :
[mobile.md](mobile.md). Numéros de version : [versions.md](versions.md).
Essais communs à tous les langages : [conformite.md](conformite.md).

Rien de Rust ne traverse la frontière : ni référence, ni trait, ni type générique,
ni panique. On n'y trouve que des entiers, des flottants, des pointeurs, des
structures simples et des fonctions.

## Handles

Un objet (application, fenêtre, widget, menu, minuteur, abonnement) est désigné par
un handle opaque : `NuiButton *`, `NuiWindow *`…

- **C'est un numéro, pas une adresse.** Le lire à travers le pointeur est interdit.
- Un numéro ne resert jamais. Un handle périmé donne `NUI_ERROR_INVALID_HANDLE`,
  jamais un plantage ni un autre objet.
- Les types distincts laissent le compilateur C voir les confusions. `NUI_WIDGET(x)`
  voit un objet comme un widget, `NUI_OBJECT(x)` comme un objet quelconque ; le vrai
  type est vérifié à chaque appel (`NUI_ERROR_WRONG_TYPE`).

## Qui possède quoi

| Objet | Appartient à | Est détruit |
|---|---|---|
| application | le programme | par `nui_object_destroy`, avec tout ce qui reste |
| fenêtre | l'application | à sa fermeture, ou par `nui_object_destroy` |
| dialogue, bulle | l'application | par `nui_object_destroy`, avec la fenêtre propriétaire, ou une fois masqué s'il a été rendu |
| widget placé | son parent | avec son parent |
| widget sans parent | le programme | par `nui_object_destroy` ou `nui_object_release` |
| page de fenêtre | la fenêtre | avec elle : ni retrait ni destruction à part |
| menu, dessin | le programme | par `nui_object_destroy` ; fenêtres et widgets en ont pris une copie |
| minuteur | le programme | idem ; rendu pendant qu'il bat, il vit jusqu'à son arrêt |
| abonnement | l'objet écouté | avec l'objet, ou par `nui_connection_disconnect` |

Un widget n'a qu'un parent : l'ajouter ailleurs le déplace.

Deux façons de se séparer d'un objet :

- `nui_object_destroy` le détruit **maintenant**, avec son contenu.
- `nui_object_release` dit « **je ne le garde plus** ». L'objet vit tant qu'un parent
  ou l'écran le tient, puis disparaît seul. Elle s'appelle de n'importe quel thread et
  réussit même si l'objet n'existe plus : c'est elle qu'appelle le finaliseur d'un
  langage à ramasse-miettes.

En C, on n'a presque jamais besoin de la seconde : le contenu d'une fenêtre part avec
elle.

## Mémoire

| Ce qui passe | Règle |
|---|---|
| `const char *` reçu par NativeUI | copié pendant l'appel |
| tableau ou structure reçu | lu pendant l'appel |
| `char *` rendu | au programme, à libérer par `nui_string_free` |
| `const char *` rendu (`nui_version`, `nui_last_error_message`) | à NativeUI ; le message vaut jusqu'à la prochaine erreur du même thread |
| `const NuiEvent *` et ce qu'il désigne | valable **pendant le rappel** seulement |
| `user_data` | au programme ; NativeUI ne la lit pas et la rend par `destroy` |

Ne jamais libérer avec `free` ce que NativeUI rend, ni l'inverse : sous Windows, les
deux n'ont pas forcément le même tas.

Les chaînes sont en **UTF-8**, finies par un octet nul. Une chaîne mal formée est
refusée (`NUI_ERROR_INVALID_UTF8`). Les chemins font exception sous Linux et macOS :
leurs octets passent tels quels, comme le système les donne.

## Erreurs

Une fonction rend un `NuiStatus` (`NUI_OK` vaut 0) et écrit son résultat par un
pointeur, ou rend un objet ou une chaîne qui vaut `NULL` en cas d'erreur. Dans tous les
cas, `nui_last_error` donne le code et `nui_last_error_message` une phrase, propres
**au thread** appelant. Un appel réussi n'efface pas l'erreur précédente : ne les lire
qu'après un échec.

| Code | Sens | Que faire |
|---|---|---|
| `NULL_ARGUMENT`, `INVALID_ARGUMENT`, `INVALID_UTF8` | valeur refusée ; rien n'a changé | corriger l'appel |
| `INVALID_HANDLE` | objet détruit, ou jamais créé | oublier le handle |
| `WRONG_TYPE` | l'objet n'est pas de ce type | corriger l'appel |
| `WRONG_THREAD` | pas le thread de l'interface | `nui_application_post` |
| `NOT_INITIALIZED`, `ALREADY_INITIALIZED`, `INVALID_STATE` | pas maintenant | corriger l'ordre des appels |
| `UNSUPPORTED` | ce système ne sait pas le faire | proposer autre chose ; `nui_application_support` le dit d'avance |
| `PLATFORM` | le système a refusé | montrer le message |
| `INTERNAL` | défaut de NativeUI, arrêté à la frontière | enregistrer et fermer ; signaler le défaut |

`NATIVEUI_STRICT=1` écrit chaque erreur sur la sortie d'erreur : à garder pendant le
développement.

## Rappels

Une seule forme, pour les événements comme pour les réponses :

```c
typedef void (*NuiCallback)(const NuiEvent *event, void *user_data);
typedef void (*NuiDestroy)(void *user_data);
```

- Un rappel arrive **toujours sur le thread de l'interface**, et jamais avant que la
  fonction qui l'installe ait rendu la main.
- `destroy` est appelée **exactement une fois**, quand NativeUI n'a plus besoin de
  `user_data` : objet détruit, abonnement retiré, réponse donnée, application fermée.
  Si la fonction échoue, elle l'est tout de suite, sur le thread appelant. Elle peut
  être `NULL`.
- Tout est permis dans un rappel, y compris détruire l'objet qui l'a émis, se
  désabonner ou fermer la fenêtre. Sont refusés : lancer la boucle et détruire
  l'application.
- Changer une valeur par le programme n'émet rien : seul l'utilisateur produit un
  événement. Exceptions : la page d'une fenêtre et la sélection des onglets.
- Un rappel ne doit laisser sortir **ni exception C++, ni `longjmp`**. Chaque liaison
  arrête les siennes et les rapporte à sa façon.
- `NuiEvent.struct_size` permet à la structure de grandir par la fin.

## Threads

Le thread qui crée l'application est celui de l'interface ; sous macOS, ce doit être
le thread principal. Ailleurs, un appel donne `NUI_ERROR_WRONG_THREAD` et ne fait rien.

Ces fonctions s'appellent de partout : `nui_application_post`, `nui_object_release`,
`nui_string_free`, `nui_is_ui_thread`, `nui_last_error`, `nui_last_error_message`,
`nui_version`, `nui_abi_version`.

`nui_application_post` est le seul chemin vers l'interface :

- les tâches s'exécutent dans l'ordre où chaque thread les a confiées, une par tour de
  boucle, donc l'interface garde la main ;
- elle n'attend pas, et réveille une boucle endormie ;
- après la fermeture de l'application, elle échoue et `destroy` est appelée : rien ne
  se perd. Une tâche en attente à ce moment n'est pas exécutée, `destroy` l'est.

## Boucle

`nui_application_run` tourne jusqu'à `nui_application_quit` ou la fermeture de la
dernière fenêtre, **une seule fois** : WinUI ne redémarre pas dans un processus, et la
règle est la même partout. Un second appel donne `NUI_ERROR_INVALID_STATE`. Une
application sans affichage se relance, pour les tests.

Ce qui doit se passer après une erreur, comme la montrer, se fait donc dans la boucle.

**Sous Android et iOS, la boucle est au système** : `nui_application_run` rend la main tout de
suite, et l'application vit jusqu'à ce que le système la termine.
`nui_application_is_running` répond vrai pendant tout ce temps. Le lancement passe par
`NUI_MAIN` ou `nui_launch` ([mobile.md](mobile.md)).

## Fermeture

`nui_object_destroy(app)` détruit tout ce qui reste, abandonne les réponses attendues
et les tâches en file, et appelle chaque `destroy`. Ensuite, un handle quelconque donne
une erreur, et `nui_object_release` réussit sans rien faire : les finaliseurs peuvent
arriver en retard.

L'application du système ne se crée qu'une fois par processus, sauf sous Android, où une
nouvelle activité en crée une nouvelle après la fin de la précédente.

Sous Android et iOS, une fois `nui_application_run` appelée, `nui_object_destroy(app)` réussit
**sans rien détruire** : la fonction de l'application se termine alors que celle-ci commence.
Tout est détruit à la fin de l'activité.

## Écrire une liaison

Une liaison habille ces fonctions des habitudes de son langage. Ce qu'elle doit faire :

1. **Garder le handle, rien d'autre.** Les objets NativeUI n'ont pas d'adresse à
   épingler ni de comptage à refaire.
2. **Donner une fin explicite** : `close`, `with`, `using`, destructeur. Le finaliseur
   ou le `Cleaner` appelle `nui_object_release`, en secours seulement : son moment n'est
   pas garanti.
3. **Tenir les rappels en vie** jusqu'à `destroy` : un `GCHandle` en C#, un `Unmanaged` en Swift, une référence
   globale JNI, un objet gardé par un dictionnaire en Python. `destroy` les libère.
4. **Traduire les erreurs** en exceptions, une par code, avec le message.
5. **Arrêter ses exceptions** dans le rappel, avant de rendre la main au C.
6. **Comparer l'ABI** au chargement : [versions.md](versions.md#vérifier-au-chargement).
7. **Garder les noms** : `nui_label_set_text` devient `label.text`, `label.setText` ou
   `label.Text`, jamais un autre mot. Une fenêtre, un signal ou un minuteur veut dire la
   même chose partout.
8. **Passer les [scénarios communs](conformite.md)**, sous les mêmes noms.

## Pas encore couvert

L'interface C couvre l'essentiel d'une application de bureau. Manquent encore :

- `TreeView`, listes virtualisées et modèles partagés ;
- une partie du dessin : `Canvas` est à l'essai ([composants](composants.md)) ;
- vues `.nuiv`, thèmes, `Markdown`, éditeur de code ;
- impression, partage, raccourcis globaux ;
- navigation, gestes et autorisations des téléphones ([mobile.md](mobile.md#pas-encore-couvert)).

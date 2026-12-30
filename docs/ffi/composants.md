# Composants depuis les autres langages

Écrire son propre widget sans Rust. C'est un **essai** : le protocole existe en C, en
Python, en Java et en Kotlin, et peut encore changer (ABI 0.x). En Rust, rien ne change :
[guide](../guides/composants.md).

## Deux sortes de composants

**Assemblé** : fait d'autres widgets. Rien à apprendre, la bibliothèque n'en sait rien.
En Python, on étend une disposition ; en Java et en Kotlin, `Component` :

```python
class Setting(nui.Row):
    def __init__(self, title, on_changed):
        self.toggle = nui.Switch()
        super().__init__(nui.Label(title), self.toggle)
        self.toggle.on_toggled(on_changed)
```

```kotlin
class Setting private constructor(label: Label, val toggle: Switch) : Component(Row(label, toggle)) {
    constructor(title: String) : this(Label(title), Switch())
}
```

**Dessiné** : quand aucun contrôle du système ne convient. On étend `Canvas` :

```python
class Gauge(nui.Canvas):
    def __init__(self, value):
        super().__init__()
        self.value = value
        self.accessible_role = nui.AccessibleRole.IMAGE
        self.on_pointer_down(lambda e: self.set(e.x / self.size[0]))
        self.update()                          # première taille

    def set(self, value):
        self.value = value
        self.accessible_name = f"{value:.0%}"
        self.update()                          # mesure et redessine

    def measure(self, width):
        return 120, 24

    def paint(self, drawing, width, height):
        drawing.rect(0, 0, width, height, radius=4).paint((224, 224, 224))
        drawing.rect(0, 0, width * self.value, height, radius=4).paint((53, 132, 228))
```

Java et Kotlin ont les mêmes noms : `paint`, `measure`, `update`, `onPointerDown`. Exemple
complet, souris, clavier et thème compris :
[`jauge.py`](../../examples/python/jauge.py).

## Le protocole

Un composant ne rend **jamais** de valeur à NativeUI. Il reçoit des événements et
répond par des appels ordinaires, tout de suite ou plus tard :

```
NativeUI ── NUI_EVENT_RESIZED ─────────────► composant
         ── NUI_EVENT_POINTER_…, SCROLLED ─►
         ── NUI_EVENT_KEY_PRESSED ─────────►
         ── NUI_EVENT_TEXT_INPUT ──────────►
         ── NUI_EVENT_APPEARANCE_CHANGED ──►
         ── NUI_EVENT_DESTROYED ───────────►
         ◄── nui_canvas_set_drawing ────────  ce qu'il montre
         ◄── nui_widget_set_minimum_size ───  la place qu'il lui faut
         ◄── nui_widget_set_accessible_… ───  ce qu'en dit un lecteur d'écran
```

| Question | Réponse |
|---|---|
| Cycle de vie | `nui_canvas_create`, puis celui de tout widget : le parent le détruit, chaque `destroy` est appelée une fois |
| Rendu | un `NuiDrawing` : une liste d'opérations, copiée. Le système la redessine seul, sans rappeler le composant |
| Mesure | une taille minimale. Une hauteur qui dépend de la largeur se règle à `NUI_EVENT_RESIZED` |
| Événements | le rappel de tous les objets ; `NuiEvent` a grandi par la fin (`x`, `y`, `button`, `clicks`) |
| Threads | celui de l'interface, comme partout. Un calcul long se fait ailleurs et revient par `nui_application_post` |
| Erreurs | une exception dans `paint` sort comme de tout rappel ; le dessin précédent reste |

### Pourquoi pas une table de fonctions

L'autre voie était une structure de pointeurs (`draw`, `measure`, `event`…) que NativeUI
appellerait quand il en a besoin. Elle est écartée :

- une fonction qui doit répondre pendant la mise en page peut échouer, être lente ou
  prendre le verrou de Python au milieu d'une image ; une liste d'opérations ne peut rien
  de tout cela ;
- ajouter une fonction à la table casse les composants déjà compilés ; ajouter un
  événement, non ;
- chaque liaison sait déjà recevoir un événement : il n'y a qu'une sorte de rappel à
  écrire, à protéger et à libérer.

Le prix : tout redessiner à chaque changement. Mille rectangles demandent environ 3 ms
en Python sur une machine virtuelle ordinaire. C'est assez
pour une jauge ou un graphique, pas pour une carte animée.

## Limites

| | C | C++ | Python | Java | Kotlin | C# |
|---|---|---|---|---|---|---|
| Composant assemblé | ✅ | ✅ étendre `Row`, `Column`… | ✅ étendre `Row`, `Column`… | ✅ `Component` | ✅ `Component` | ◐ garder le widget dans un objet |
| Composant dessiné | ✅ | ☐ par l'interface C | ✅ `Canvas` | ✅ `Canvas` | ✅ `Canvas` | ☐ |
| Module à part | bibliothèque | bibliothèque | paquet | paquet | paquet | paquet |
| Utilisable d'un autre langage | ◐ voir plus bas | ◐ | ☐ | Kotlin | Java | ☐ |
| Backend, contrôle natif intégré | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |

Pour tous :

- **Dessin** : couleurs unies seulement. Les dégradés, les tirets, les images et la forme du
  pointeur existent en Rust, pas encore ici.
- **Texte** : une ligne, dans la police de l'interface. Rien ne mesure un texte avant de le
  dessiner ; s'aligner sur son milieu ou sa fin. La limite est la même en Rust.
- **Saisie** : `NUI_EVENT_TEXT_INPUT` donne le texte composé, pas la composition en
  cours ; Ctrl et Maj ne sont pas donnés avec la souris.
- **Accent du système** : pas encore lisible.
- **Accessibilité** : un rôle, un nom et un état pour toute la surface. Ses parties ne se
  décrivent pas une à une.
- **Mémoire** : en Python, en Java et en Kotlin, une surface se tient en vie elle-même, par son
  propre rappel. Son parent la détruit, et tout part avec elle ; une surface **jamais
  placée** se détruit par `destroy()`, sinon elle reste jusqu'à la fin de l'application.
- **Mobile** : comme le reste de l'interface C, pas encore.

## Modules

Un module écrit dans un langage est un paquet ordinaire de ce langage, qui dépend de la
liaison. Il n'y a ni registre ni greffon à charger.

Un module **commun à plusieurs langages** demande une seule copie de NativeUI dans le
processus : la table des objets y est unique.

- Une bibliothèque C liée à `nativeui_c`, qui rend un `NuiWidget *`, convient au C, au C++, à
  Python et à C#, qui chargent la même bibliothèque. Il manque aux liaisons de quoi
  adopter un handle venu d'ailleurs : c'est l'étape suivante si le besoin se confirme.
- Java et Kotlin en sont exclus : `nativeui_jni` contient sa propre copie de NativeUI. Il
  faudrait la lier à `nativeui_c`, donc livrer deux bibliothèques.
- Un module Rust (`nativeui-charts`…) n'est pas atteignable non plus : compilé à part, il
  aurait sa copie. Il doit être exposé par `nativeui-ffi` lui-même.

## Avant de stabiliser

1. L'essayer sur un vrai composant : graphique, minuterie, sélecteur.
2. L'ajouter à C++ et à C#. `entete.rs` les en dispense pour l'instant (`drawn`).
3. Dégradés, tirets, accent, touches de modification de la souris : des ajouts, sans rupture.
4. Le figer avec l'[ABI 1.0](versions.md).

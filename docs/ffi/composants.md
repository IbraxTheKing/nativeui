# Composants depuis les autres langages

Écrire son propre widget sans Rust. C'est un **essai** : le protocole existe en C, en
C++, en Python, en Java, en Kotlin, en C# et en Swift, et peut encore changer (ABI 0.x). En Rust, rien ne change :
[guide](../guides/composants.md).

## Deux sortes de composants

**Assemblé** : fait d'autres widgets. Rien à apprendre, la bibliothèque n'en sait rien.
En Python et en C++, on étend une disposition ; en Java, en Kotlin, en C# et en Swift, `Component` :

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

Java et Kotlin ont les mêmes noms : `paint`, `measure`, `update`, `onPointerDown`. C# aussi,
à sa façon :

```csharp
sealed class Gauge : Canvas
{
    private double _value;

    public Gauge(double value)
    {
        PointerDown += e => Value = e.X / Size.Width;
        Value = value;
    }

    public double Value { get => _value; set { _value = value; Update(); } }

    protected override (int Width, int Height)? Measure(int width) => (120, 24);

    protected override void Paint(Drawing drawing, int width, int height) =>
        drawing.Rect(0, 0, width * Value, height, 4).Paint(new Color(53, 132, 228));
}
```

En Swift, la première mesure se fait toute seule :

```swift
final class Gauge: Canvas {
    var value: Double { didSet { update() } }

    init(_ value: Double) {
        self.value = value
        super.init()
        onPointerDown { [unowned self] in self.value = $0.x / Double(size.width) }
    }

    override func measure(width: Int) -> (width: Int, height: Int)? { (120, 24) }

    override func paint(_ drawing: Drawing, width: Int, height: Int) {
        drawing.rect(0, 0, Double(width) * value, Double(height), radius: 4)
            .paint(fill: Color(red: 53, green: 132, blue: 228))
    }
}
```

En C++, un objet est une référence partagée : `paint` et `measure` sont des fonctions
données à la surface, pas des méthodes à redéfinir, et l'état se partage avec elles :

```cpp
class Gauge : public nui::Canvas {
public:
    explicit Gauge(double value) : value_(std::make_shared<double>(value)) {
        on_measure([](int) { return std::pair(120, 24); });
        on_paint([value = value_](nui::Drawing &d, int width, int height) {
            d.rect(0, 0, width * *value, height, 4).paint(nui::Color{53, 132, 228, 255});
        });
        on_pointer_down([me = *this](nui::PointerEvent e) mutable { me.set(e.x / me.size().first); });
    }
    void set(double value) {
        *value_ = value;
        update();
    }

private:
    std::shared_ptr<double> value_;
};
```

Exemple complet, souris, clavier et thème compris :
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

| | C | C++ | Python | Java | Kotlin | C# | Swift |
|---|---|---|---|---|---|---|---|
| Composant assemblé | ✅ | ✅ étendre `Row`, `Column`… | ✅ étendre `Row`, `Column`… | ✅ `Component` | ✅ `Component` | ✅ `Component` | ✅ `Component` |
| Composant dessiné | ✅ | ✅ `Canvas` | ✅ `Canvas` | ✅ `Canvas` | ✅ `Canvas` | ✅ `Canvas` | ✅ `Canvas` |
| Module à part | bibliothèque | bibliothèque | paquet | paquet | paquet | paquet | paquet |
| Utilisable d'un autre langage | ◐ voir plus bas | ◐ | ☐ | Kotlin | Java | ☐ | ☐ |
| Backend, contrôle natif intégré | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |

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
- **Mémoire** : en Python, en Java, en Kotlin, en C# et en Swift, une surface se tient en vie
  elle-même, par son propre rappel. Son parent la détruit, et tout part avec elle ; une
  surface **jamais placée** se détruit par `destroy()` (`Dispose()` en C#), sinon elle reste
  jusqu'à la fin de l'application. En C++, c'est vrai seulement si un de ses rappels la
  capture, comme `me` plus haut : `destroy()` aussi.
- **Mobile** : le dessin et les contacts passent par le même protocole sous Android et iOS, en
  Java, Kotlin, C et C++. Pas encore essayé sur ces systèmes depuis un autre langage que Rust.

## Modules

Un module écrit dans un langage est un paquet ordinaire de ce langage, qui dépend de la
liaison. Il n'y a ni registre ni greffon à charger.

Un module **commun à plusieurs langages** demande une seule copie de NativeUI dans le
processus : la table des objets y est unique.

- Une bibliothèque C liée à `nativeui_c`, qui rend un `NuiWidget *`, convient au C, au C++, à
  Python, à C# et à Swift, qui chargent la même bibliothèque. Il manque aux liaisons de quoi
  adopter un handle venu d'ailleurs : c'est l'étape suivante si le besoin se confirme.
- Java et Kotlin en sont exclus : `nativeui_jni` contient sa propre copie de NativeUI. Il
  faudrait la lier à `nativeui_c`, donc livrer deux bibliothèques.
- Un module Rust (`nativeui-charts`…) n'est pas atteignable non plus : compilé à part, il
  aurait sa copie. Il doit être exposé par `nativeui-ffi` lui-même.

## Avant de stabiliser

1. L'essayer sur un vrai composant : graphique, minuterie, sélecteur.
2. Dégradés, tirets, accent, touches de modification de la souris : des ajouts, sans rupture.
3. Le figer avec l'[ABI 1.0](versions.md).

# Accessibilité

Fiche d'évolution, § 6 (phase 3). Les widgets natifs gardent ce que leur
toolkit expose déjà : un bouton GTK, WinUI ou AppKit a son rôle, son nom et
son état sans rien faire. Le contrat NativeUI **complète** ces informations
et donne une interface sémantique aux composants dessinés (`Canvas`) ou
composés (carte cliquable, ligne de liste personnalisée).

## API

```rust
use nativeui::prelude::*;

icon_button.set_accessible_name("Fermer l'onglet");
field.set_accessible_labelled_by(&label);
field.set_accessible_state(AccessibleState { required: true, invalid: !valid, ..Default::default() });
decoration.set_accessible_hidden(true);

let editor = Canvas::new();
editor.set_accessible_role(AccessibleRole::Document);  // avant l'affichage
editor.set_accessible_name("Éditeur : main.rs");

status.set_accessible_live(Some(Politeness::Polite));  // chaque set_text est annoncé
app.announce("Fichier enregistré", Politeness::Polite)?;
```

| Élément | Type | Rôle |
|---|---|---|
| `AccessibleRole` | enum | `Button`, `Heading(n)`, `List`, `Tree`, `TextInput`, `Document`, `Presentation`… |
| `AccessibleState` | struct | `checked`, `expanded`, `selected` (`None` : état du widget natif), `busy`, `invalid`, `required` |
| `Politeness` | enum | `Polite` (attend la fin de la lecture), `Assertive` (interrompt) |
| `Prop::Accessible*` | propriétés | nom, description, rôle, `LabelledBy`, `Hidden`, état |
| `Backend::announce` | méthode | annonce aux lecteurs d'écran (`Unsupported` par défaut) |
| `Context::set_live_region` | cœur | région vivante : le cœur annonce chaque nouveau `Prop::Text` |

Capacités : `Accessibility` (propriétés) et `AccessibilityAnnouncements`
(annonces).

## Correspondance par plateforme

| Contrat | GTK 4 (AT-SPI) | WinUI 3 (UI Automation) | AppKit (NSAccessibility) |
|---|---|---|---|
| Nom | `GTK_ACCESSIBLE_PROPERTY_LABEL` | `AutomationProperties.Name` | `accessibilityLabel` |
| Description | `…_PROPERTY_DESCRIPTION` | `AutomationProperties.HelpText` | `accessibilityHelp` |
| Rôle | `accessible-role` (avant affichage) + `LEVEL` | `LocalizedControlType`, `HeadingLevel` | `accessibilityRole` (`AX…`) |
| Étiquette | relation `LABELLED_BY` | `AutomationProperties.LabeledBy` | `accessibilityTitleUIElement` |
| Caché | état `HIDDEN` | `AccessibilityView = Raw` | `accessibilityElement = NO` (vue seule) |
| États | `CHECKED`, `EXPANDED`, `SELECTED`, `BUSY`, `INVALID`, `REQUIRED` | `IsRequiredForForm` ; le reste vient des contrôles natifs | `accessibilityValue`, `Expanded`, `Selected`, `Required` |
| Annonce | `gtk_accessible_announce` (GTK 4.14) | `AutomationPeer.RaiseNotificationEvent` | `NSAccessibilityAnnouncementRequestedNotification` |

Ce qu'un backend ne peut pas exprimer est signalé
(`report_unsupported_prop`), jamais ignoré en silence :

- **GTK** fixe le rôle quand l'arbre d'accessibilité est construit : un
  `AccessibleRole` reçu après l'affichage est signalé.
- **WinUI** : sans pair d'automatisation personnalisé, le type de contrôle
  UIA reste celui de la classe XAML ; le rôle est donné par son nom localisé.
  Les états coché/déplié/sélectionné/occupé/invalide d'une vue dessinée sont
  signalés (capacité `Partial`).
- **AppKit** : `AccessibleHidden` ne retire que la vue, pas ses sous-vues ;
  occupé et invalide n'ont pas d'équivalent (capacité `Partial`).

## Préférences du système

`Appearance` donne `reduced_motion` et `high_contrast`, lus dans le
système par chaque backend (GTK `gtk-enable-animations`, réglage
d'animations de Windows, AppKit « Réduire les animations »).

## Reste à faire

Pairs d'automatisation personnalisés WinUI (type de contrôle et états des
vues dessinées), `NSAccessibilityElement` pour les éléments internes d'un
`Canvas` (lignes d'un éditeur), ordre de tabulation explicite.

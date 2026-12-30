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
| Rôle | `accessible-role` (avant affichage) + `LEVEL` | `AutomationControlType`, `HeadingLevel` | `accessibilityRole` (`AX…`) |
| Étiquette | relation `LABELLED_BY` | `AutomationProperties.LabeledBy` | `accessibilityTitleUIElement` |
| Caché | état `HIDDEN` | `AccessibilityView = Raw` | `accessibilityElement = NO` (vue seule) |
| États | `CHECKED`, `EXPANDED`, `SELECTED`, `BUSY`, `INVALID`, `REQUIRED` | `IsRequiredForForm`, `IsDataValidForForm`, le reste en texte dans `ItemStatus` | `accessibilityValue`, `Expanded`, `Selected`, `Required` ; occupé et invalide en texte dans `ValueDescription` |
| Annonce | `gtk_accessible_announce` (GTK 4.14) | `AutomationPeer.RaiseNotificationEvent` | `NSAccessibilityAnnouncementRequestedNotification` |

Ce qu'un backend ne peut pas exprimer est signalé
(`report_unsupported_prop`), jamais ignoré en silence :

- **GTK** fixe le rôle quand l'arbre d'accessibilité est construit : un
  `AccessibleRole` reçu après l'affichage est signalé.
- **WinUI** : une vue dessinée a le vrai type de contrôle, mais pas les motifs
  d'automatisation (`Toggle`, `ExpandCollapse`) : coché ou déplié se lit en texte
  (capacité `Partial`).
- **AppKit** : `AccessibleHidden` ne retire que la vue, pas ses sous-vues
  (capacité `Partial`).
- **UIKit** et **Android** : les états sans champ propre se lisent en texte, dans la
  langue du système.

## Vérifier ce que lit vraiment un lecteur d'écran

Envoyer la bonne propriété ne suffit pas : le toolkit peut la perdre. Deux moyens
relisent l'arbre produit, en CI :

- `Backend::accessible_info` (`WidgetExt::accessible_info`) interroge l'API
  d'accessibilité du système sous Windows, macOS, iOS et Android. Le cas de conformité
  `accessibilite.relue` exige qu'un bouton dessiné se lise comme un bouton natif.
  Sous iOS, les contrôles d'UIKit ne se décrivent que si une aide technique est active ;
  sinon, l'appel rend une erreur. `tools/ios/simulateur.sh` règle le simulateur pour
  la conformité.
- `tests/atspi.rs` lit l'application GTK par le bus AT-SPI, comme Orca. Il a montré que
  GTK oubliait `AccessibleHidden` en affichant le widget : corrigé.

Une application peut s'en servir dans ses tests :
`assert_eq!(rating.accessible_info()?.unwrap().value, "3");`.

L'essai à l'oreille, avec Orca, Narrateur, VoiceOver et TalkBack, reste à faire sur de
vraies machines.

## Préférences du système

`Appearance` donne `reduced_motion` et `high_contrast`, lus dans le
système par chaque backend (GTK `gtk-enable-animations`, réglage
d'animations de Windows, AppKit « Réduire les animations »).

## AccessKit : étudié, pas retenu pour l'instant

[AccessKit](https://github.com/AccessKit/accesskit) décrit un arbre d'accessibilité une
fois pour tous les systèmes, avec un adaptateur pour chacun. Il servirait à exposer
l'**intérieur** d'une vue dessinée : les lignes d'un éditeur, les points d'un graphique.

| | |
|---|---|
| Pour | un seul arbre à écrire ; motifs de texte et d'actions déjà faits |
| Contre, GTK | l'adaptateur Unix inscrit sa propre application sur le bus AT-SPI, à côté de celle de GTK : deux arbres sans lien pour une même fenêtre |
| Contre, WinUI | l'adaptateur Windows répond pour une fenêtre `HWND` ; WinUI répond déjà pour la sienne, et une vue dessinée n'en a pas |
| Contre, partout | une dépendance de plus dans chaque backend, encore en version 0.x |

Il est fait pour les toolkits qui dessinent toute la fenêtre. NativeUI a des widgets
natifs autour de ses vues dessinées, et leur arbre doit rester celui du système.

Décision : garder les propriétés `Accessible*` pour une vue dessinée vue comme un seul
élément. Pour une vue à plusieurs éléments, poser de vrais widgets quand c'est possible,
ou annoncer l'élément courant comme le font les graphiques (`set_accessible_description`
à chaque déplacement du clavier). À revoir si les adaptateurs savent se greffer sous un
élément existant.

## Reste à faire

Motifs d'automatisation WinUI, texte d'un éditeur dessiné exposé ligne à ligne, ordre de
tabulation explicite.

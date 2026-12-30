# Sécurité

## Versions suivies

| Version | Corrections de sécurité |
|---|---|
| dernière version publiée | oui |
| versions plus anciennes | non : mettre à jour |

## Signaler une faille

Ne pas ouvrir d'issue publique. Utiliser le signalement privé de GitHub :
[Security → Report a vulnerability](https://github.com/IbraxTheKing/nativeui/security/advisories/new).

Dire le système, la version, ce qu'un attaquant peut faire, et comment le reproduire. Le
projet est tenu par des bénévoles : une réponse vient dès que possible, sans délai garanti.
La faille est publiée avec sa correction, et votre nom si vous le souhaitez.

## Ce qui compte comme une faille

- Une corruption de mémoire atteignable par l'API sûre de NativeUI.
- Un contenu extérieur (texte collé, fichier déposé, Markdown, vue `.nuiv`, feuille
  `.nuis`, données d'un modèle) qui fait lire ou écrire hors de la mémoire, ou exécuter
  autre chose que prévu.
- Un service qui donne accès à plus que ce que l'utilisateur a accordé.

Une vue `.nuiv`, un thème ou un module viennent du même endroit de confiance que votre
code : NativeUI n'isole pas un module malveillant. Un défaut du toolkit (GTK, WinUI,
AppKit, UIKit, Android) est à signaler à son éditeur ; dites-le-nous aussi si NativeUI
peut l'éviter.

Les blocs `unsafe` et leurs règles : [unsafe.md](docs/architecture/unsafe.md).

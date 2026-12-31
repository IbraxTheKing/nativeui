# nativeui-tooling

Ce dont un éditeur, un concepteur graphique ou une CI a besoin pour travailler sur une
application [NativeUI](https://github.com/IbraxTheKing/nativeui), sans fenêtre ni toolkit :

- le registre des composants, ceux des modules compris ;
- la lecture des vues `.nuiv` sans perte, et leur modification en retouches de texte ;
- la vérification des vues et des styles ;
- un aperçu simulé des vues sur neuf systèmes et appareils ;
- les projets, leurs vues et leurs modules, et la création d'un projet ;
- un serveur de langage.

```sh
cargo run -p nativeui-tooling -- new mon-appli
cargo run -p nativeui-tooling -- check ui/main_window.nuiv
```

Europa nUI, l'édition d'EuropaIDE pour NativeUI, s'en sert. Le protocole est décrit dans
[docs/architecture/outils.md](../../docs/architecture/outils.md).

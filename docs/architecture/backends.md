# Backends officiels et communautaires

Un backend relie NativeUI à un toolkit. Tous suivent le même contrat, le trait `Backend`
de `nativeui-platform` ; NativeUI ne fait aucune différence entre eux à l'exécution.

| | Officiel | Communautaire |
|---|---|---|
| Où | ce dépôt, `crates/nativeui-backend-…` | le dépôt de son auteur |
| Choisi par `Application::new` | oui, selon le système | non : `Application::with_backend` |
| Essayé | en CI, à chaque pull request | par son auteur |
| Suit le contrat | dans la pull request qui le change | par son auteur, version `~1.x` |
| Défauts | à signaler ici | à signaler à son auteur |

Officiels aujourd'hui : GTK 4, WinUI 3, AppKit, Android, UIKit.

## Se présenter comme backend pour NativeUI

- S'appeler `nativeui-backend-<toolkit>` si le nom est libre, et dire dans son README
  qu'il est communautaire.
- Déclarer ses capacités honnêtement : `Partial` et `Unsupported` avec leur raison
  ([capacites.md](capacites.md)).
- Annoncer sa `Validation` réelle. `Conformance` demande que la
  [suite](conformite.md) passe, sans autre cas sauté que ceux des capacités absentes.

Le [guide](../guides/ecrire-un-backend.md) donne l'ordre de travail.

### Backends communautaires

Aucun pour l'instant. Une ligne ici se propose par une pull request.

## Devenir officiel

Un backend entre dans ce dépôt s'il remplit tout ceci :

1. **Utile** : un système ou un toolkit que les officiels ne couvrent pas, avec des
   applications qui s'en servent.
2. **Natif** : il montre les contrôles du toolkit, il ne les imite pas.
3. **Conforme** : la suite passe, et passe en CI sur des machines disponibles pour un
   dépôt public.
4. **Accessible** : rôles, noms et états lisibles par le lecteur d'écran du système.
5. **Sûr** : chaque bloc `unsafe` est expliqué ([unsafe.md](unsafe.md)).
6. **Suivi** : au moins une personne nommée s'engage à traiter les changements du contrat
   et les défauts.
7. **Compatible** : licence MIT ou Apache 2.0, dépendances comprises.

Un backend officiel qui n'est plus suivi le dit dans une version mineure, puis redevient
communautaire à la version majeure suivante.

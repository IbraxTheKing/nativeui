# Essais du backend Android

Le backend tourne ici dans une JVM, sur le **vrai framework Android 15**
(Robolectric : `android-all`, avec le moteur graphique Skia natif). La
bibliothèque Rust est compilée pour la machine de développement et chargée par
JNI : tout le chemin Rust → JNI → vues Android → événements est exécuté.

```sh
crates/nativeui-backend-android/essais/lancer.sh                  # tout
crates/nativeui-backend-android/essais/lancer.sh ConformiteTest   # la suite commune
crates/nativeui-backend-android/essais/lancer.sh CarnetTest       # demos/carnet, de bout en bout
```

Il faut Rust, un JDK 17 ou plus récent et Maven (premier lancement : environ
300 Mo téléchargés de Maven Central). Ni SDK, ni NDK, ni émulateur. Les images
de `CarnetTest` sont dans `target/essais-android/captures`.

Ce que ces essais **ne** montrent pas : la bibliothèque compilée pour ARM sous
ART, le clavier virtuel, les fenêtres de permission, les constructeurs de
téléphones, les performances. Cela demande un émulateur puis un appareil.

- `src/lib.rs` : lance la suite de conformité ;
- `java/` : l'activité pilotée au doigt (`Essai`) et les tests ;
- `doublures/` : le strict nécessaire d'`androidx.test`, dont Robolectric a
  besoin et qui n'est publié que sur le dépôt Maven de Google.

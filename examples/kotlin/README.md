# Exemples en Kotlin

- `Bonjour.kt` : une fenêtre, un bouton, un compteur.
- `Taches.kt` : pages, liste, dialogue et calcul avec des coroutines.

```sh
cargo build -p nativeui-jni
export NATIVEUI_JNI=$PWD/target/debug/libnativeui_jni.so   # .dylib sous macOS, nativeui_jni.dll sous Windows
gradle -p bindings/jvm :kotlin:exemple -Pnom=Taches
```

Guide : [docs/ffi/kotlin.md](../../docs/ffi/kotlin.md).

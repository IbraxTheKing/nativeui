# Exemples en Java

- `Bonjour.java` : une fenêtre, un bouton, un compteur.
- `Taches.java` : pages, liste, dialogue, calcul dans un autre thread.

```sh
cargo build -p nativeui-jni
export NATIVEUI_JNI=$PWD/target/debug/libnativeui_jni.so   # .dylib sous macOS, nativeui_jni.dll sous Windows
gradle -p bindings/jvm :java:exemple -Pnom=Taches
```

Guide : [docs/ffi/java.md](../../docs/ffi/java.md).

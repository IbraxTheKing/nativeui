#!/usr/bin/env bash
# Lance le backend Android dans une JVM, sur le vrai framework Android 15
# (Robolectric). Sans SDK, NDK ni émulateur. Voir LISEZMOI.md.
#
#   essais/lancer.sh [ConformiteTest|FichiersTest|CarnetTest|java|kotlin|cpp|c|erreurs …]
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
out=${CARGO_TARGET_DIR:-$root/target}/essais-android
libs=$out/libs
tests=("$@")
[ ${#tests[@]} -gt 0 ] || tests=(ConformiteTest FichiersTest CarnetTest java kotlin cpp c erreurs)

if ! ls "$libs"/android-all-15-*.jar "$libs"/kotlin-compiler-*.jar >/dev/null 2>&1; then
    # Maven Central limite parfois le débit (HTTP 429) : nouvel essai après une pause.
    for wait in 30 90 180 0; do
        if mvn -q -B -f "$here/pom.xml" dependency:copy-dependencies -DoutputDirectory="$libs"; then break; fi
        [ "$wait" -gt 0 ] || exit 1
        echo "téléchargement refusé, nouvel essai dans $wait s" >&2
        sleep "$wait"
    done
fi
android=$(ls "$libs"/android-all-15-*.jar)
# Compilation contre le framework d'origine, exécution avec sa version instrumentée.
plain=$(ls "$libs"/*.jar | grep -v '/android-all-' | tr '\n' ':')
others=$(ls "$libs"/*.jar | grep -v '/android-all-15-' | tr '\n' ':')

# `android-hote` remplace GTK : cibles séparées du reste de l'espace de travail.
(cd "$here" && cargo build --target-dir "$out/cargo")
(cd "$root" && cargo build -p carnet -p nativeui-ffi -p nativeui-jni --lib --target-dir "$out/cargo" \
    --features carnet/android-hote,nativeui-ffi/android-hote,nativeui-jni/android-hote)

# Les programmes C et C++, comme pour un téléphone, avec le compilateur du poste.
natif=$out/natif
mkdir -p "$natif"
options=(-DNUI_ANDROID -shared -fPIC -fvisibility=hidden -Wall -Wextra -Werror -pthread
    "-I$root/crates/nativeui-ffi/include" "-I$root/bindings/cpp/include" "-L$out/cargo/debug" "-Wl,-rpath,$natif")
ln -sf "$out/cargo/debug/libnativeui_c.so" "$natif/libnativeui_c.so.0"
"${CC:-cc}" -std=gnu99 -o "$natif/libmobile.so" "$root/crates/nativeui-ffi/tests/c/mobile.c" "${options[@]}" -lnativeui_c
"${CXX:-c++}" -std=c++17 -o "$natif/libcourses.so" "$root/examples/mobile/courses.cpp" "${options[@]}" -lnativeui_c

rm -rf "$out/classes"
mkdir -p "$out/classes" "$out/captures"
jvm=$root/bindings/jvm
# android-all en dernier : il contient d'anciennes copies de JUnit.
find "$here/doublures" "$here/java" "$here/../java" "$jvm/java/src/main" "$root/examples/android/java" -name '*.java' >"$out/sources"
javac --release 11 -Xlint:-options -nowarn -d "$out/classes" -cp "$plain:$android" "@$out/sources"
java -cp "$plain" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -nowarn -jvm-target 11 -d "$out/classes" \
    -cp "$out/classes:$plain$android" "$jvm/kotlin/src/main" "$jvm/coroutines/src/main" "$root/examples/android/kotlin/src"

essayer() {
    local classe reglages=()
    case $1 in
        java) classe=CoursesTest reglages=(-Dnativeui.activite=ax.ibr.nativeui.courses.Courses) ;;
        kotlin) classe=CoursesTest reglages=(-Dnativeui.activite=ax.ibr.nativeui.courses.kotlin.Courses) ;;
        cpp) classe=CoursesTest reglages=("-Dnativeui.library=$natif/libcourses.so") ;;
        c) classe=InterfaceCTest reglages=("-Dnativeui.library=$natif/libmobile.so") ;;
        erreurs) classe=ErreursTest ;;
        CarnetTest) classe=$1 reglages=("-Dnativeui.library=$out/cargo/debug/libcarnet.so") ;;
        *) classe=$1 reglages=("-Dnativeui.library=$out/cargo/debug/libessais_android.so") ;;
    esac
    # La même bibliothèque ouvre une autre fenêtre pour ces essais.
    [ "$1" != FichiersTest ] || export NATIVEUI_ESSAI_FICHIERS=1
    # Java et Kotlin chargent `nativeui_jni` par son nom, comme sur un téléphone.
    java --add-opens java.base/java.io=ALL-UNNAMED -Dfile.encoding=UTF-8 -Dstdout.encoding=UTF-8 -Dsun.stdout.encoding=UTF-8 -Drobolectric.offline=true -Drobolectric.dependency.dir="$libs" \
        -Djava.library.path="$out/cargo/debug" -Dnativeui.langage="$1" "${reglages[@]}" -Dnativeui.captures="$out/captures" \
        -cp "$out/classes:$others$android" org.junit.runner.JUnitCore "ax.ibr.nativeui.$classe"
}

# Un processus par essai, autant à la fois que de processeurs.
unset NATIVEUI_ESSAI_FICHIERS
mkdir -p "$out/journaux"
for t in "${tests[@]}"; do
    while [ "$(jobs -rp | wc -l)" -ge "$(getconf _NPROCESSORS_ONLN)" ]; do sleep 0.2; done
    rm -f "$out/journaux/$t.ok"
    (essayer "$t" && touch "$out/journaux/$t.ok") >"$out/journaux/$t" 2>&1 &
done
wait
status=0
for t in "${tests[@]}"; do
    printf '\n── %s\n' "$t"
    cat "$out/journaux/$t"
    [ -f "$out/journaux/$t.ok" ] || status=1
done
exit $status

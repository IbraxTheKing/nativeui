#!/usr/bin/env bash
# Lance le backend Android dans une JVM, sur le vrai framework Android 15
# (Robolectric). Sans SDK, NDK ni émulateur. Voir LISEZMOI.md.
#
#   essais/lancer.sh [ConformiteTest|FichiersTest|CarnetTest …]
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
out=${CARGO_TARGET_DIR:-$root/target}/essais-android
libs=$out/libs
tests=("$@")
[ ${#tests[@]} -gt 0 ] || tests=(ConformiteTest FichiersTest CarnetTest)

if ! ls "$libs"/android-all-15-*.jar >/dev/null 2>&1; then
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
(cd "$root" && cargo build -p carnet --lib --features android-hote --target-dir "$out/cargo")

rm -rf "$out/classes"
mkdir -p "$out/classes" "$out/captures"
# android-all en dernier : il contient d'anciennes copies de JUnit.
find "$here/doublures" "$here/java" "$here/../java" -name '*.java' >"$out/sources"
javac --release 11 -Xlint:-options -nowarn -d "$out/classes" -cp "$plain:$android" "@$out/sources"

status=0
for t in "${tests[@]}"; do
    case $t in
        CarnetTest) lib=$out/cargo/debug/libcarnet.so ;;
        *) lib=$out/cargo/debug/libessais_android.so ;;
    esac
    # La même bibliothèque ouvre une autre fenêtre pour ces essais.
    unset NATIVEUI_ESSAI_FICHIERS
    [ "$t" != FichiersTest ] || export NATIVEUI_ESSAI_FICHIERS=1
    java --add-opens java.base/java.io=ALL-UNNAMED -Dfile.encoding=UTF-8 -Dstdout.encoding=UTF-8 -Dsun.stdout.encoding=UTF-8 -Drobolectric.offline=true -Drobolectric.dependency.dir="$libs" \
        -Dnativeui.library="$lib" -Dnativeui.captures="$out/captures" \
        -cp "$out/classes:$others$android" org.junit.runner.JUnitCore "ax.ibr.nativeui.$t" || status=1
done
exit $status

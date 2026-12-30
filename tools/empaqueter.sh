#!/usr/bin/env bash
# Fabrique les fichiers d'une release dans un dossier, à partir de son étiquette.
#
#   tools/empaqueter.sh 1.0-rc.1 /tmp/release
#
# Modifie Cargo.toml et Cargo.lock (la version) : à lancer sur une copie propre.
# Appelé par .github/workflows/release.yml.
set -euo pipefail

outils="$(cd "$(dirname "$0")" && pwd)"
etiquette="$1"
mkdir -p "$2"
sortie="$(cd "$2" && pwd)"
cible="${CARGO_TARGET_DIR:-target}"

version="$(python3 "$outils/versionner.py" "$etiquette")"
cargo update --workspace

# Les crates, vérifiées : chacune est recompilée depuis son paquet.
crates=()
for manifeste in crates/*/Cargo.toml; do
    grep -q '^publish = false' "$manifeste" || crates+=(-p "$(basename "$(dirname "$manifeste")")")
done
rm -rf "$cible/package"
cargo package --allow-dirty "${crates[@]}"
(cd "$cible/package" && zip -q "$sortie/nativeui-$version-crates.zip" ./*.crate)

# Les sources, à la bonne version, à utiliser avec une dépendance `path`.
dossier="nativeui-$version"
temporaire="$(mktemp -d)"
trap 'rm -rf "$temporaire"' EXIT
mkdir "$temporaire/$dossier"
git ls-files -z | tar --null -T - -c | tar -x -C "$temporaire/$dossier"
tar -czf "$sortie/$dossier.tar.gz" -C "$temporaire" "$dossier"
(cd "$temporaire" && zip -qr "$sortie/$dossier.zip" "$dossier")

# La référence de l'API ; `index.html` y ouvre la crate principale.
rm -rf "$cible/doc"
cargo doc --no-deps -p nativeui -p nativeui-mobile -p nativeui-data -p nativeui-charts -p nativeui-workspace -p nativeui-core -p nativeui-platform -p nativeui-editor
echo '<meta charset="utf-8"><meta http-equiv="refresh" content="0; url=nativeui/index.html">' > "$cible/doc/index.html"
cp -r "$cible/doc" "$temporaire/$dossier-documentation"
(cd "$temporaire" && zip -qr "$sortie/$dossier-documentation.zip" "$dossier-documentation")

(cd "$sortie" && sha256sum "$dossier"* > SHA256SUMS)
echo "NativeUI $version :"
ls -l "$sortie"

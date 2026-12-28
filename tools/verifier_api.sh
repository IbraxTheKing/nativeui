#!/usr/bin/env bash
# Compare l'API publique à une version de référence (cargo-semver-checks).
#
#   tools/verifier_api.sh                 # dernière version publiée (étiquette 1.2.3 ou v1.2.3), sinon origin/main
#   tools/verifier_api.sh origin/main     # une référence au choix
#
# Une rupture n'est admise que si le numéro majeur change ; voir
# docs/architecture/stabilite-api.md.
set -euo pipefail
cd "$(dirname "$0")/.."

reference="${1:-$(git describe --tags --abbrev=0 --match 'v[0-9]*' --match '[0-9]*' 2>/dev/null || echo origin/main)}"

majeure() { sed -n 's/^version = "\([0-9]*\)\..*/\1/p' | head -1; }
avant="$(git show "$reference:Cargo.toml" | majeure)"
apres="$(majeure < Cargo.toml)"
if [ "$avant" != "$apres" ]; then
    echo "Version majeure $avant → $apres : ruptures admises, à noter dans CHANGELOG.md."
    exit 0
fi

# Les backends n'ont pas d'API pour les applications ; le moteur d'édition est
# expérimental. `nativeui` réexporte `platform` et `core` : les trois comptent.
# Le contrat des backends (Mutation, Prop…) peut grandir dans une version
# mineure : ces règles sont réglées dans crates/nativeui-platform/Cargo.toml.
cargo semver-checks --baseline-rev "$reference" --release-type minor \
    -p nativeui-platform -p nativeui-core -p nativeui -p nativeui-mobile

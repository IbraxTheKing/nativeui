#!/usr/bin/env bash
# Lance un programme NativeUI, ou une application « .app », dans le simulateur iOS. Appelé par cargo (voir
# .cargo/config.toml) :
#
#   cargo run -p carnet --target aarch64-apple-ios-sim
#
# - NATIVEUI_INFO_PLIST : Info.plist à utiliser (défaut : celui d'à côté) ;
# - les variables NATIVEUI_* sont transmises au programme ;
# - une ligne « NATIVEUI_SORTIE=n » du programme donne le code de sortie :
#   `simctl` ne rend pas celui de l'application.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
binary=$1
shift
# cargo ajoute une empreinte au nom des tests : conformite-0a1b2c3d4e5f6a7b.
name=$(basename "$binary" | sed -E 's/-[0-9a-f]{16}$//')
bundle=ax.ibr.nativeui.${name//_/-}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app=$work/$name.app
if [ -d "$binary" ]; then
    # Déjà une application, faite et signée par un autre outil (.NET).
    app=$binary
    bundle=$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")
else
    mkdir "$app"
    cp "$binary" "$app/$name"
    sed -e "s/@NOM@/$name/g" -e "s/@IDENTIFIANT@/$bundle/g" "${NATIVEUI_INFO_PLIST:-$here/Info.plist}" >"$app/Info.plist"
    codesign --force --sign - "$app" >/dev/null 2>&1
fi

if ! xcrun simctl list devices booted | grep -q '(Booted)'; then
    device=$(xcrun simctl list devices available | sed -nE 's/^ +iPhone.*\(([0-9A-F-]{36})\).*/\1/p' | head -1)
    [ -n "$device" ] || { echo "aucun simulateur d'iPhone installé (Xcode > Settings > Components)" >&2; exit 1; }
    xcrun simctl boot "$device"
    xcrun simctl bootstatus "$device" -b >/dev/null
    open -a Simulator 2>/dev/null || true
    echo "simulateur démarré en $SECONDS s" >&2
fi
if [ -n "${NATIVEUI_CONFORMANCE:-}" ]; then
    # UIKit ne décrit ses contrôles aux lecteurs d'écran que si l'un d'eux est
    # annoncé : ces réglages, lus au lancement, suffisent, sans VoiceOver.
    for key in AccessibilityEnabled ApplicationAccessibilityEnabled AutomationEnabled; do
        xcrun simctl spawn booted defaults write com.apple.Accessibility "$key" -bool true
    done
fi
xcrun simctl install booted "$app"

for v in $(env | sed -nE 's/^(NATIVEUI_[A-Z_]+)=.*/\1/p'); do
    export "SIMCTL_CHILD_$v=${!v}"
done
status=0
xcrun simctl launch --console-pty --terminate-running-process booted "$bundle" "$@" | tee "$work/sortie" || status=$?
said=$(tr -d '\r' <"$work/sortie" | sed -nE 's/^NATIVEUI_SORTIE=([0-9]+)$/\1/p' | tail -1)
exit "${said:-$status}"

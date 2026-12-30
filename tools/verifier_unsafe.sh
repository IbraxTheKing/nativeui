#!/usr/bin/env bash
# Chaque bloc `unsafe` des backends et de l'interface C dit pourquoi il est correct
# (`// SAFETY: …`), liaisons générées exceptées. Les autres crates
# l'interdisent (`#![forbid(unsafe_code)]`).
#
# Une vérification de types suffit : Windows, macOS et iOS sont lus depuis
# Linux, une fois leur cible installée (rustup target add …).
set -euo pipefail
cd "$(dirname "$0")/.."

lire() {
    echo "── $*"
    cargo clippy --quiet --lib "$@" -- -A clippy::all -D clippy::undocumented_unsafe_blocks
}
lire -p nativeui-backend-gtk -p nativeui-backend-android -p nativeui-ffi -p nativeui-jni
lire -p nativeui-backend-winui -p nativeui-ffi --target x86_64-pc-windows-msvc
lire -p nativeui-backend-appkit --target aarch64-apple-darwin
lire -p nativeui-backend-uikit --target aarch64-apple-ios-sim
echo "Blocs unsafe : tous expliqués."

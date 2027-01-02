#!/usr/bin/env python3
"""Fabrique le paquet des applications iOS en Swift, C et C++. Sur un Mac.

    tools/empaqueter_ios.py /tmp/release [version] [--essai]

Il faut Xcode et les cibles Rust `aarch64-apple-ios` et `aarch64-apple-ios-sim`. Avec
`--essai`, l'archive est ouverte ailleurs ; en C++ comme en Swift, un programme qui se vérifie
lui-même et l'exemple « Courses » sont compilés avec elle seule, pour l'iPhone et pour le
simulateur, puis lancés dans le simulateur. NATIVEUI_CAPTURE donne le dossier des images. La version est celle de
Cargo.toml si elle n'est pas donnée.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
IPHONE, SIMULATEUR = "aarch64-apple-ios", "aarch64-apple-ios-sim"
MINIMUM = "17.0"

LISEZMOI = """# NativeUI {version} pour iOS, en Swift, C et C++

iOS {minimum} ou plus récent ; iPhone, iPad et simulateur d'un Mac Apple Silicon.

## En Swift

Dans Xcode, « Add Package Dependencies… », « Add Local… », puis le dossier `NativeUI`. Dans le
`main.swift` de l'application :

```swift
import NativeUI

try Application.run(id: "org.exemple.bonjour") {{ _ in
    Window("Bonjour").child(Label("Bonjour !")).show()
}}
```

## En C et en C++

Glisser `NativeUI/NativeUI.xcframework` dans le projet Xcode, puis écrire l'application :

```cpp
#include <nativeui.hpp>

void app() {{ /* fenêtres, puis application.run() */ }}
NATIVEUI_MAIN(app);
```

Sans modules (« Enable Modules (C and Objective-C) »), ajouter à « Other Linker Flags » :

```text
{liens}
```

`exemples/` contient une application complète dans les deux langages, et l'`Info.plist` à
reprendre.

Guide : https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/mobile.md

Licence MIT ou Apache-2.0, au choix.
"""


def lancer(*commande: object, **options: object) -> None:
    subprocess.run([str(c) for c in commande], check=True, **options)


def compiler(cible: str) -> tuple[Path, list[str]]:
    """La bibliothèque statique, et ce qu'elle demande de lier."""
    r = subprocess.run(
        ["cargo", "rustc", "-p", "nativeui-ffi", "--lib", "--crate-type", "staticlib", "--release", "--target", cible, "--", "--print", "native-static-libs"],
        cwd=RACINE, stderr=subprocess.PIPE, text=True, encoding="utf-8",
        env=os.environ | {"IPHONEOS_DEPLOYMENT_TARGET": MINIMUM, "CARGO_TERM_COLOR": "never"},
    )
    sys.stderr.write(r.stderr)
    if r.returncode:
        sys.exit(r.returncode)
    # Cargo redonne le message d'une compilation déjà faite.
    liens = re.search(r"native-static-libs: (.+)", r.stderr) or sys.exit("rustc n'a pas dit quoi lier")
    return RACINE / "target" / cible / "release/libnativeui_c.a", liens[1].split()


def bibliotheques(liens: list[str]) -> tuple[list[str], list[str]]:
    """Frameworks et bibliothèques, une fois chacun ; clang lie déjà celles du système."""
    frameworks = sorted({nom for option, nom in zip(liens, liens[1:]) if option == "-framework"})
    simples = sorted({o[2:] for o in liens if o.startswith("-l")} - {"System", "c", "m"})
    return frameworks, simples


def module(frameworks: list[str], simples: list[str]) -> str:
    """Le module que voient clang et Swift : il fait lier ce qu'il faut sans réglage."""
    lignes = ['header "nativeui.h"', "export *", *(f'link framework "{f}"' for f in frameworks), *(f'link "{s}"' for s in simples)]
    return "module CNativeUI {\n" + "".join(f"    {ligne}\n" for ligne in lignes) + "}\n"


def essayer(paquet: Path, drapeaux: list[str], travail: Path) -> None:
    cadre = paquet / "NativeUI/NativeUI.xcframework"
    sources = paquet / "NativeUI/Sources"
    courses = paquet / "exemples/courses.cpp"
    for sdk, tranche, cible in (("iphoneos", "ios-arm64", f"arm64-apple-ios{MINIMUM}"), ("iphonesimulator", "ios-arm64-simulator", f"arm64-apple-ios{MINIMUM}-simulator")):
        dossier = travail / sdk
        dossier.mkdir()
        entetes = ["-I", cadre / tranche / "Headers"]
        commun = ["-target", cible, "-Wall", "-Wextra", "-Werror", *entetes]
        clang = ["xcrun", "--sdk", sdk]
        # Le premier par le module, sans dire quoi lier ; le second par les drapeaux.
        lancer(*clang, "clang", *commun, "-std=c11", "-fmodules", f"-fmodules-cache-path={travail / 'modules'}",
               RACINE / "crates/nativeui-ffi/tests/c/mobile.c", cadre / tranche / "libnativeui_c.a", "-o", dossier / "mobile")
        lancer(*clang, "clang++", *commun, "-std=c++17", courses, cadre / tranche / "libnativeui_c.a", *drapeaux, "-o", dossier / "courses")
        swift = [*clang, "swiftc", "-target", cible, "-swift-version", "6", "-warnings-as-errors", "-I", cadre / tranche / "Headers", "-I", dossier]
        for nom in ("NativeUI", "NativeUITesting"):
            lancer(*swift, "-package-name", "nativeui", "-parse-as-library", "-emit-module", "-emit-library", "-static", "-module-name", nom,
                   *sorted((sources / nom).glob("*.swift")), "-o", dossier / f"lib{nom}.a", cwd=dossier)
        for nom, source in (("courses-swift", paquet / "exemples/swift/main.swift"), ("essai-swift", RACINE / "bindings/swift/ios/essai/main.swift")):
            lancer(*swift, source, dossier / "libNativeUITesting.a", dossier / "libNativeUI.a", cadre / tranche / "libnativeui_c.a", "-o", dossier / nom, cwd=dossier)
    # Le même, par le paquet, comme le ferait un projet Xcode.
    for destination in ("iOS", "iOS Simulator"):
        lancer("xcodebuild", "-quiet", "-scheme", "NativeUI-Package", "-destination", f"generic/platform={destination}", "-derivedDataPath", travail / "xcode", "build",
               *(["ARCHS=arm64"] if destination != "iOS" else []), cwd=paquet / "NativeUI")
    simulateur = RACINE / "tools/ios/simulateur.sh"
    # Démarrer un simulateur prend plusieurs minutes sur une machine de CI.
    lancer(simulateur, travail / "iphonesimulator/mobile", timeout=600)
    lancer(simulateur, travail / "iphonesimulator/essai-swift", timeout=180)
    for nom in ("courses", "courses-swift"):
        with subprocess.Popen([simulateur, travail / "iphonesimulator" / nom]) as application:
            time.sleep(15)
            en_vie = application.poll() is None
            if images := os.environ.get("NATIVEUI_CAPTURE"):
                lancer("xcrun", "simctl", "io", "booted", "screenshot", Path(images) / f"{nom}.png")
            subprocess.run(["xcrun", "simctl", "terminate", "booted", f"ax.ibr.nativeui.{nom}"], check=False)
        if not en_vie:
            sys.exit(f"{nom} s'est arrêtée toute seule")


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("sortie", type=Path)
    a.add_argument("version", nargs="?")
    a.add_argument("--essai", action="store_true")
    o = a.parse_args()
    if sys.platform != "darwin":
        sys.exit("À lancer sur un Mac, avec Xcode.")
    version = o.version or re.search(r'^version = "([^"]+)"', (RACINE / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    sortie = o.sortie.resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    nom = f"nativeui-ios-{version}"
    with tempfile.TemporaryDirectory() as t:
        travail = Path(t)
        paquet, entetes = travail / nom, travail / "entetes"
        (paquet / "exemples/swift").mkdir(parents=True)
        entetes.mkdir()
        shutil.copy2(RACINE / "crates/nativeui-ffi/include/nativeui.h", entetes)
        shutil.copy2(RACINE / "bindings/cpp/include/nativeui.hpp", entetes)
        construites = [compiler(cible) for cible in (IPHONE, SIMULATEUR)]
        frameworks, simples = bibliotheques([lien for _, liens in construites for lien in liens])
        (entetes / "module.modulemap").write_text(module(frameworks, simples), encoding="utf-8")
        tranches = [x for bibliotheque, _ in construites for x in ("-library", bibliotheque, "-headers", entetes)]
        lancer("xcodebuild", "-create-xcframework", *tranches, "-output", paquet / "NativeUI/NativeUI.xcframework")
        for cible in ("NativeUI", "NativeUITesting"):
            shutil.copytree(RACINE / "bindings/swift/NativeUI/Sources" / cible, paquet / "NativeUI/Sources" / cible)
        shutil.copy2(RACINE / "bindings/swift/ios/Package.swift", paquet / "NativeUI")
        shutil.copy2(RACINE / "examples/mobile/courses.cpp", paquet / "exemples")
        shutil.copy2(RACINE / "examples/mobile/swift/main.swift", paquet / "exemples/swift")
        shutil.copy2(RACINE / "tools/ios/Info.plist", paquet / "exemples")
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, paquet)
        drapeaux = [d for f in frameworks for d in ("-framework", f)] + [f"-l{s}" for s in simples]
        (paquet / "LISEZMOI.md").write_text(LISEZMOI.format(version=version, minimum=MINIMUM, liens=" ".join(drapeaux)), encoding="utf-8")
        archive = Path(shutil.make_archive(str(sortie / nom), "zip", travail, nom))
        if o.essai:
            ailleurs = travail / "essai"
            shutil.unpack_archive(archive, ailleurs)
            essayer(ailleurs / nom, drapeaux, ailleurs)
    print(f"{archive} : {archive.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

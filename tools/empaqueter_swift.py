#!/usr/bin/env python3
"""Fabrique le paquet Swift, avec la bibliothèque de la machine courante.

    tools/empaqueter_swift.py /tmp/release [version]
    tools/empaqueter_swift.py --sur-place

Le premier rend une archive : un paquet SwiftPM à déballer, avec ses sources et la
bibliothèque. Il est essayé avant d'être rendu, par les exemples et la conformité. Le
second pose la bibliothèque de développement là où le dépôt la cherche
(`bindings/swift/NativeUI/lib`). Il faut Swift 6 ou plus récent.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from empaqueter_c import AMORCE, CRATE, PROCESSEUR, RACINE, SYSTEME, bibliotheque

SWIFT = RACINE / "bindings/swift"
SOURCES = shutil.ignore_patterns(".build", "lib", "Package.resolved")
LISEZMOI = """# NativeUI {version} pour Swift

Paquet SwiftPM pour {systeme} {processeur}, avec la bibliothèque native dans `NativeUI/lib`.
Dans le `Package.swift` de l'application :

```swift
dependencies: [.package(path: "<ce dossier>/NativeUI")],
targets: [
    .executableTarget(name: "Application", dependencies: [.product(name: "NativeUI", package: "NativeUI")])
]
```

`examples/` contient `Bonjour` et `Taches` : `swift run --package-path examples Taches`.

Guide : https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/swift.md

Licence MIT ou Apache-2.0, au choix.
"""


def swift(*arguments: str, env=None) -> str:
    programme = shutil.which("swift") or sys.exit("Swift est introuvable")
    r = subprocess.run([programme, *arguments], check=True, env=env, stdout=subprocess.PIPE if "--show-bin-path" in arguments else None, encoding="utf-8")
    return (r.stdout or "").strip()


def abi() -> str:
    return re.search(r"^#define NUI_ABI_VERSION_MAJOR (\d+)$", (CRATE / "include/nativeui.h").read_text(encoding="utf-8"), re.M)[1]


def sur_place() -> None:
    """La bibliothèque de `target/debug`, sous les noms que demandent l'éditeur de liens et le programme."""
    subprocess.run(["cargo", "build", "-p", "nativeui-ffi"], cwd=RACINE, check=True)
    lib, debug = SWIFT / "NativeUI/lib", RACINE / "target/debug"
    shutil.rmtree(lib, ignore_errors=True)
    lib.mkdir()
    fichiers = {
        "linux": {"libnativeui_c.so": ["libnativeui_c.so", f"libnativeui_c.so.{abi()}"]},
        "macos": {"libnativeui_c.dylib": ["libnativeui_c.dylib", f"libnativeui_c.{abi()}.dylib"]},
        "windows": {"nativeui_c.dll": ["nativeui_c.dll"], "nativeui_c.dll.lib": ["nativeui_c.lib"], AMORCE: [AMORCE]},
    }[SYSTEME]
    for source, noms in fichiers.items():
        for nom in noms:
            shutil.copy2(debug / source, lib / nom)
    print(lib)


def relier(projet: Path, paquet: str) -> None:
    """Fait dépendre un projet du paquet donné."""
    manifeste = (projet / "Package.swift").read_text(encoding="utf-8")
    manifeste, n = re.subn(r'\.package\(path: "[^"]*"\)', f'.package(path: "{paquet}")', manifeste)
    assert n == 1, "Package.swift a changé de forme"
    (projet / "Package.swift").write_text(manifeste, encoding="utf-8", newline="\n")


def essayer(archive: Path, nom: str) -> None:
    with tempfile.TemporaryDirectory() as t:
        shutil.unpack_archive(archive, t)
        paquet = Path(t) / nom / "NativeUI"
        env = {k: v for k, v in os.environ.items() if k != "NATIVEUI_LIB"}
        if SYSTEME == "windows":
            env["PATH"] = f"{paquet / 'lib'}{os.pathsep}{env['PATH']}"
        for source in (paquet.parent / "examples", SWIFT / "Conformite"):
            projet = Path(t) / "essais" / source.name
            shutil.copytree(source, projet, ignore=SOURCES)
            relier(projet, paquet.as_posix())
            swift("build", "--package-path", str(projet), env=env)
        programmes = Path(swift("build", "--package-path", str(projet), "--show-bin-path", env=env))
        subprocess.run([str(programmes / ("Conformite.exe" if SYSTEME == "windows" else "Conformite"))], check=True, env=env)


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    if sys.argv[1] == "--sur-place":
        return sur_place()
    sortie = Path(sys.argv[1]).resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    manifeste = (RACINE / "Cargo.toml").read_text(encoding="utf-8")
    version = sys.argv[2] if len(sys.argv) == 3 else re.search(r'^version = "([^"]+)"', manifeste, re.M)[1]
    nom = f"nativeui-swift-{version}-{SYSTEME}-{PROCESSEUR}"
    with tempfile.TemporaryDirectory() as t:
        dossier = Path(t) / nom
        paquet = dossier / "NativeUI"
        shutil.copytree(SWIFT / "NativeUI", paquet, ignore=SOURCES)
        bibliotheque(paquet / "lib", abi())
        # Hors du dépôt, l'en-tête C est à côté de celui qui l'inclut.
        module = paquet / "Sources/CNativeUI"
        shutil.copy2(CRATE / "include/nativeui.h", module)
        entete, n = re.subn(r'/\*.*?\*/\n#include "[^"]*/nativeui\.h"', '#include "nativeui.h"', (module / "CNativeUI.h").read_text(encoding="utf-8"), count=1, flags=re.S)
        assert n == 1, "CNativeUI.h a changé de forme"
        (module / "CNativeUI.h").write_text(entete, encoding="utf-8", newline="\n")
        shutil.copytree(RACINE / "examples/swift", dossier / "examples", ignore=shutil.ignore_patterns(".build", "Package.resolved", "*.md"))
        relier(dossier / "examples", "../NativeUI")
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, dossier)
        (dossier / "LISEZMOI.md").write_text(LISEZMOI.format(version=version, systeme=SYSTEME, processeur=PROCESSEUR), encoding="utf-8", newline="\n")
        # zip suivrait le lien de la bibliothèque, et la livrerait deux fois.
        archive = Path(shutil.make_archive(str(sortie / nom), "zip" if SYSTEME == "windows" else "gztar", t, nom))
    essayer(archive, nom)
    print(f"{archive} : {archive.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

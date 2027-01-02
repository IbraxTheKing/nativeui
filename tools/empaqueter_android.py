#!/usr/bin/env python3
"""Fabrique les paquets Android pour Java, Kotlin, C et C++, en un dépôt Maven.

    tools/empaqueter_android.py /tmp/release [version] [--abis arm64-v8a,x86_64] [--essai]

Il faut Java 17, Gradle 8.11, les cibles Rust `aarch64-linux-android` et
`x86_64-linux-android`, et dans ANDROID_HOME : `platforms;android-35`, `platforms;android-30`,
`ndk;27.2.12479018` ; avec `--essai`, qui en compile les exemples (examples/android) comme un
projet extérieur, `cmake;3.22.1` aussi. Rien n'est publié. La version est celle de Cargo.toml
si elle n'est pas donnée.
"""

import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent

LISEZMOI = """# NativeUI {version} pour Android

Ce dossier est un dépôt Maven. Android 11 ou plus récent ; architectures : {abis}.

```kotlin
repositories {{
    maven(url = uri("<ce dossier>/depot"))
    google()
    mavenCentral()
}}
dependencies {{
    implementation("ax.ibr:nativeui-android:{version}")
    implementation("ax.ibr:nativeui-kotlin:{version}")            // en Kotlin
    implementation("ax.ibr:nativeui-kotlin-coroutines:{version}") // au besoin
}}
```

Guide : https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/mobile.md

Licence MIT ou Apache-2.0, au choix.
"""


def gradle(projet: str, *arguments: str) -> None:
    programme = shutil.which("gradle") or sys.exit("Gradle est introuvable")
    subprocess.run([programme, "--quiet", "--console=plain", "-p", str(RACINE / projet), *arguments], check=True)


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("sortie", type=Path)
    a.add_argument("version", nargs="?")
    a.add_argument("--abis", default="arm64-v8a,x86_64")
    a.add_argument("--essai", action="store_true")
    o = a.parse_args()
    version = o.version or re.search(r'^version = "([^"]+)"', (RACINE / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    sortie = o.sortie.resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    nom = f"nativeui-android-{version}"
    with tempfile.TemporaryDirectory() as t:
        paquet = Path(t) / nom
        reglages = [f"-PnativeuiVersion={version}", f"-Pdepot={paquet / 'depot'}"]
        gradle("bindings/jvm", "publishAllPublicationsToDossierRepository", *reglages)
        gradle("bindings/android", "publishAllPublicationsToDossierRepository", f"-Pabis={o.abis}", *reglages)
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, paquet)
        (paquet / "LISEZMOI.md").write_text(LISEZMOI.format(version=version, abis=o.abis.replace(",", ", ")), encoding="utf-8", newline="\n")
        if o.essai:
            gradle("examples/android", "assembleDebug", "assembleRelease", f"-Pabis={o.abis}", *reglages)
        archive = Path(shutil.make_archive(str(sortie / nom), "zip", t, nom))
    print(f"{archive} : {archive.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

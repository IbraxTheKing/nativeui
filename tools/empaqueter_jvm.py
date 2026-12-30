#!/usr/bin/env python3
"""Fabrique les paquets Maven pour Java et Kotlin, avec la bibliothèque de la machine courante.

    tools/empaqueter_jvm.py /tmp/release [version]

Le résultat est un dépôt Maven dans une archive. Deux projets Gradle neufs, un par
langage, l'essaient avant qu'il soit rendu. Rien n'est publié. Il faut Java 17 et Gradle 8, ou plus récents. La
version est celle de Cargo.toml si elle n'est pas donnée.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from empaqueter_c import AMORCE, PROCESSEUR, RACINE, SYSTEME, construire, trouver

JVM = RACINE / "bindings/jvm"
MACHINE = f"{SYSTEME}-{PROCESSEUR}"
GROUPE = "io.github.ibraxtheking"

PROJET = """plugins { %(greffon)s }
repositories {
    maven(url = uri("%(depot)s"))
    mavenCentral()
}
dependencies {
%(paquets)s
    runtimeOnly("%(groupe)s:nativeui:%(version)s:natives-%(machine)s")
}
tasks.withType<JavaCompile>().configureEach { options.encoding = "UTF-8" }
tasks.register<JavaExec>("conformite") {
    mainClass = "%(classe)s"
    classpath = sourceSets.main.get().runtimeClasspath
    if (System.getProperty("os.name") == "Linux") environment("LC_ALL", "C.UTF-8")
}
"""

LANGAGES = {
    "java": {"greffon": "`java-library`", "paquets": ["nativeui"], "classe": "Conformite"},
    "kotlin": {"greffon": 'kotlin("jvm") version "2.2.21"', "paquets": ["nativeui-kotlin", "nativeui-kotlin-coroutines"], "classe": "ConformiteKt"},
}

LISEZMOI = """# NativeUI {version} pour Java et Kotlin

Ce dossier est un dépôt Maven, avec la bibliothèque native pour {machine}.

```kotlin
repositories {{
    maven(url = uri("<ce dossier>/depot"))
    mavenCentral()
}}
dependencies {{
    implementation("{groupe}:nativeui:{version}")        // Java
    implementation("{groupe}:nativeui-kotlin:{version}") // Kotlin
    runtimeOnly("{groupe}:nativeui:{version}:natives-{machine}")
}}
```

Guides : https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/java.md et
https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/kotlin.md

Licence MIT ou Apache-2.0, au choix.
"""


def gradle(projet: Path, *arguments: str) -> None:
    programme = shutil.which("gradle") or sys.exit("Gradle est introuvable")
    env = {k: v for k, v in os.environ.items() if k != "NATIVEUI_JNI"}
    subprocess.run([programme, "--quiet", "--console=plain", "-p", str(projet), *arguments], check=True, env=env)


def natives(dossier: Path) -> None:
    dossier.mkdir(parents=True)
    fichiers = construire("nativeui-jni", "nativeui_jni")
    nom = {"linux": "libnativeui_jni.so", "macos": "libnativeui_jni.dylib", "windows": "nativeui_jni.dll"}[SYSTEME]
    shutil.copy2(trouver(fichiers, nom), dossier)
    if SYSTEME == "windows":
        shutil.copy2(trouver(fichiers, AMORCE), dossier)


def essayer(archive: Path, nom: str, version: str) -> None:
    with tempfile.TemporaryDirectory() as t:
        shutil.unpack_archive(archive, t)
        depot = (Path(t) / nom / "depot").as_posix()
        for langage, reglages in LANGAGES.items():
            projet = Path(t) / langage
            sources = projet / "src/main" / langage
            sources.mkdir(parents=True)
            fichiers = [*(JVM / langage / "src/test" / langage).iterdir(), *(RACINE / "examples" / langage).iterdir()]
            for fichier in fichiers:
                if fichier.suffix in (".java", ".kt"):
                    shutil.copy2(fichier, sources)
            paquets = "\n".join(f'    implementation("{GROUPE}:{p}:{version}")' for p in reglages["paquets"])
            texte = PROJET % {**reglages, "paquets": paquets, "depot": depot, "groupe": GROUPE, "version": version, "machine": MACHINE}
            (projet / "settings.gradle.kts").write_text('rootProject.name = "essai"\n', encoding="utf-8")
            (projet / "build.gradle.kts").write_text(texte, encoding="utf-8")
            gradle(projet, "conformite")


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    sortie = Path(sys.argv[1]).resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    manifeste = (RACINE / "Cargo.toml").read_text(encoding="utf-8")
    version = sys.argv[2] if len(sys.argv) == 3 else re.search(r'^version = "([^"]+)"', manifeste, re.M)[1]
    nom = f"nativeui-jvm-{version}-{MACHINE}"
    with tempfile.TemporaryDirectory() as t:
        paquet = Path(t) / "paquet" / nom
        paquet.mkdir(parents=True)
        natives(Path(t) / "natives" / MACHINE)
        gradle(JVM, "publishAllPublicationsToDossierRepository", f"-PnativeuiVersion={version}", f"-Pnatives={Path(t) / 'natives'}", f"-Pdepot={paquet / 'depot'}")
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, paquet)
        (paquet / "LISEZMOI.md").write_text(LISEZMOI.format(version=version, machine=MACHINE, groupe=GROUPE), encoding="utf-8", newline="\n")
        archive = Path(shutil.make_archive(str(sortie / nom), "zip", paquet.parent, nom))
    essayer(archive, nom, version)
    print(f"{archive} : {archive.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

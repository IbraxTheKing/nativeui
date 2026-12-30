#!/usr/bin/env python3
"""Fabrique le paquet C de la machine courante, prêt à l'emploi sans Rust.

    tools/empaqueter_c.py /tmp/release [version]

Le paquet contient l'en-tête, la bibliothèque et les exemples. Il est essayé
avant d'être rendu : les programmes de conformité et les exemples sont compilés
avec lui seul, par `$CC` (par défaut `cc`, ou `clang` sous Windows). La version
est celle de Cargo.toml si elle n'est pas donnée.
"""

import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
CRATE = RACINE / "crates/nativeui-ffi"
SYSTEMES = {"Linux": "linux", "Windows": "windows", "Darwin": "macos"}
SYSTEME = SYSTEMES[platform.system()]
PROCESSEUR = {"amd64": "x86_64", "arm64": "aarch64"}.get(platform.machine().lower(), platform.machine().lower())
AMORCE = "Microsoft.WindowsAppRuntime.Bootstrap.dll"

LISEZMOI = """# NativeUI {version}, interface C

Interface C de NativeUI, ABI {abi}, pour {systeme} {processeur}.

- `include/nativeui.h` : toute l'interface, documentée.
- `lib/` : la bibliothèque à lier et à livrer avec l'application.
- `examples/` : `bonjour.c`, puis `taches.c`, plus complet.

{construire}

Guide, règles de mémoire et de threads :
https://github.com/IbraxTheKing/nativeui/tree/main/docs/ffi

Licence MIT ou Apache-2.0, au choix.
"""

CONSTRUIRE = {
    "linux": """```sh
cc -std=c99 examples/bonjour.c -Iinclude -Llib -lnativeui_c -Wl,-rpath,'$ORIGIN/lib' -o bonjour
./bonjour
```

Il faut GTK 4.14 et libadwaita 1.5, ou plus récents (Ubuntu 24.04 :
`libgtk-4-1 libadwaita-1-0`). `libnativeui_c.so.{majeure}` se livre avec l'application.""",
    "macos": """```sh
cc -std=c99 examples/bonjour.c -Iinclude -Llib -lnativeui_c -Wl,-rpath,@executable_path/lib -o bonjour
./bonjour
```

`libnativeui_c.{majeure}.dylib` se livre avec l'application.""",
    "windows": """Dans une « Invite de commandes développeur » de Visual Studio :

```bat
cl /utf-8 /std:c11 examples\\\\bonjour.c /Iinclude /link lib\\\\nativeui_c.lib
copy lib\\\\*.dll .
bonjour.exe
```

Les deux DLL de `lib` se livrent à côté de l'application. L'utilisateur doit
avoir le Windows App Runtime 2.7 (https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-x64.exe).""",
}


def construire() -> list[Path]:
    """Compile en version finale ; rend les fichiers produits par la crate."""
    r = subprocess.run(
        ["cargo", "build", "--release", "-p", "nativeui-ffi", "--message-format=json-render-diagnostics"],
        cwd=RACINE,
        check=True,
        stdout=subprocess.PIPE,
        encoding="utf-8",
        env={**os.environ, "CARGO_PROFILE_RELEASE_STRIP": "symbols"},
    )
    for ligne in r.stdout.splitlines():
        m = json.loads(ligne)
        if m["reason"] == "compiler-artifact" and m["target"]["name"] == "nativeui_c":
            return [Path(f) for f in m["filenames"]]
    sys.exit("cargo n'a pas annoncé la bibliothèque")


def trouver(fichiers: list[Path], nom: str) -> Path:
    """Un fichier produit, ou posé par la compilation dans un dossier voisin."""
    for f in fichiers:
        for dossier in list(f.parents)[:5]:
            if (dossier / nom).is_file():
                return dossier / nom
    sys.exit(f"{nom} introuvable après la compilation")


def bibliotheque(lib: Path, majeure: str) -> None:
    fichiers = construire()
    lib.mkdir()
    if SYSTEME == "windows":
        shutil.copy2(trouver(fichiers, "nativeui_c.dll"), lib)
        shutil.copy2(trouver(fichiers, "nativeui_c.dll.lib"), lib / "nativeui_c.lib")
        shutil.copy2(trouver(fichiers, AMORCE), lib)
        return
    # Les programmes demandent le nom qui porte la version de l'ABI ; l'autre
    # ne sert qu'à lier.
    ext = "so" if SYSTEME == "linux" else "dylib"
    simple = f"libnativeui_c.{ext}"
    versionne = f"{simple}.{majeure}" if SYSTEME == "linux" else f"libnativeui_c.{majeure}.{ext}"
    shutil.copy2(trouver(fichiers, simple), lib / versionne)
    (lib / simple).symlink_to(versionne)


def pkgconfig(lib: Path, version: str) -> None:
    (lib / "pkgconfig").mkdir()
    (lib / "pkgconfig/nativeui_c.pc").write_text(
        "prefix=${pcfiledir}/../..\n\nName: nativeui_c\nDescription: NativeUI, interface C\n"
        f"Version: {version}\nCflags: -I${{prefix}}/include\nLibs: -L${{prefix}}/lib -lnativeui_c\n",
        encoding="utf-8",
        newline="\n",
    )


def essayer(archive: Path, dossier: str) -> None:
    """Déballe le paquet ailleurs, et s'en sert comme le ferait un développeur."""
    with tempfile.TemporaryDirectory() as t:
        shutil.unpack_archive(archive, t)
        paquet = Path(t) / dossier
        cc = os.environ.get("CC") or ("clang" if SYSTEME == "windows" else "cc")
        if SYSTEME == "windows":
            for dll in (paquet / "lib").glob("*.dll"):
                shutil.copy2(dll, t)
            options = ["-D_CRT_SECURE_NO_WARNINGS", str(paquet / "lib/nativeui_c.lib")]
        else:
            options = [f"-L{paquet / 'lib'}", "-lnativeui_c", f"-Wl,-rpath,{paquet / 'lib'}", "-pthread"]
        sources = [CRATE / "tests/c/conformite.c", *sorted((paquet / "examples").glob("*.c"))]
        for source in sources:
            programme = Path(t) / f"{source.stem}.exe"
            subprocess.run([cc, "-std=c99", "-Wall", "-Werror", f"-I{paquet / 'include'}", str(source), "-o", str(programme), *options], check=True)
        subprocess.run([str(Path(t) / "conformite.exe")], check=True, cwd=t)


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    sortie = Path(sys.argv[1]).resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    manifeste = (RACINE / "Cargo.toml").read_text(encoding="utf-8")
    version = sys.argv[2] if len(sys.argv) == 3 else re.search(r'^version = "([^"]+)"', manifeste, re.M)[1]
    entete = (CRATE / "include/nativeui.h").read_text(encoding="utf-8")
    majeure, mineure = (re.search(rf"^#define NUI_ABI_VERSION_{p} (\d+)$", entete, re.M)[1] for p in ("MAJOR", "MINOR"))

    nom = f"nativeui-c-{version}-{SYSTEME}-{PROCESSEUR}"
    with tempfile.TemporaryDirectory() as t:
        paquet = Path(t) / nom
        (paquet / "include").mkdir(parents=True)
        shutil.copy2(CRATE / "include/nativeui.h", paquet / "include")
        shutil.copytree(RACINE / "examples/c", paquet / "examples", ignore=shutil.ignore_patterns("*.md"))
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, paquet)
        bibliotheque(paquet / "lib", majeure)
        if SYSTEME != "windows":
            pkgconfig(paquet / "lib", version)
        texte = LISEZMOI.format(
            version=version, abi=f"{majeure}.{mineure}", systeme=SYSTEME, processeur=PROCESSEUR,
            construire=CONSTRUIRE[SYSTEME].replace("{majeure}", majeure).replace("\\\\", "\\"),
        )
        (paquet / "LISEZMOI.md").write_text(texte, encoding="utf-8", newline="\n")
        if SYSTEME == "windows":
            archive = sortie / f"{nom}.zip"
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
                for f in sorted(paquet.rglob("*")):
                    z.write(f, f.relative_to(t))
        else:
            archive = sortie / f"{nom}.tar.gz"
            with tarfile.open(archive, "w:gz") as tar:
                tar.add(paquet, nom)
    essayer(archive, nom)
    print(f"{archive} : {archive.stat().st_size / 1e6:.1f} Mo")


main()

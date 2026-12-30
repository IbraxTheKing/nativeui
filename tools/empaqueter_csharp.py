#!/usr/bin/env python3
"""Fabrique les paquets NuGet pour .NET, avec la bibliothèque de la machine courante.

    tools/empaqueter_csharp.py /tmp/release [version]

Le résultat est une archive avec deux paquets : les classes, et la bibliothèque de ce
système. Un projet neuf les essaie avant qu'ils soient rendus. Rien n'est publié. Il faut
le SDK .NET 8, ou plus récent. La version est celle de Cargo.toml si elle n'est pas donnée.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from empaqueter_c import AMORCE, PROCESSEUR, RACINE, SYSTEME, construire, trouver

CSHARP = RACINE / "bindings/csharp"
RID = {"linux": "linux", "windows": "win", "macos": "osx"}[SYSTEME] + "-" + {"x86_64": "x64", "aarch64": "arm64"}[PROCESSEUR]
SOURCES = """<configuration>
  <packageSources>
    <clear />
    <add key="essai" value="{dossier}" />
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" />
  </packageSources>
</configuration>
"""
REFERENCES = f"""  <ItemGroup>
    <PackageReference Include="IbraxTheKing.NativeUI" Version="{{version}}" />
    <PackageReference Include="IbraxTheKing.NativeUI.Runtime.{RID}" Version="{{version}}" />
  </ItemGroup>"""
LISEZMOI = """# NativeUI {version} pour .NET

Ce dossier est une source NuGet, avec la bibliothèque native pour {rid}.

```sh
dotnet nuget add source <ce dossier> --name nativeui
dotnet add package IbraxTheKing.NativeUI --version {version}
dotnet add package IbraxTheKing.NativeUI.Runtime.{rid} --version {version}
```

Guide : https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/csharp.md

Licence MIT ou Apache-2.0, au choix.
"""


def dotnet(*arguments: str, env=None) -> None:
    programme = shutil.which("dotnet") or sys.exit("Le SDK .NET est introuvable")
    subprocess.run([programme, *arguments], check=True, env=env)


def essayer(archive: Path, nom: str, version: str) -> None:
    with tempfile.TemporaryDirectory() as t:
        shutil.unpack_archive(archive, t)
        # Un cache neuf : sinon, un paquet de même version essayé plus tôt servirait.
        env = {k: v for k, v in os.environ.items() if k != "NATIVEUI_LIBRARY"} | {"NUGET_PACKAGES": str(Path(t) / "cache")}
        (Path(t) / "nuget.config").write_text(SOURCES.format(dossier=(Path(t) / nom).as_posix()), encoding="utf-8")
        modele = (CSHARP / "Conformite/Conformite.csproj").read_text(encoding="utf-8")
        projet, n = re.subn(r"  <ItemGroup>.*</ItemGroup>", REFERENCES.format(version=version), modele, flags=re.S)
        assert n == 1, "Conformite.csproj a changé de forme"
        programmes = {"Conformite": CSHARP / "Conformite", **{e: RACINE / "examples/csharp" / e for e in ("Bonjour", "Taches")}}
        for programme, source in programmes.items():
            dossier = Path(t) / programme
            dossier.mkdir()
            shutil.copy2(source / "Program.cs", dossier)
            (dossier / f"{programme}.csproj").write_text(projet, encoding="utf-8")
            dotnet("build", str(dossier), "--nologo", "-v", "quiet", env=env)
        dotnet("run", "--no-build", "--project", str(Path(t) / "Conformite"), env=env)


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    sortie = Path(sys.argv[1]).resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    manifeste = (RACINE / "Cargo.toml").read_text(encoding="utf-8")
    version = sys.argv[2] if len(sys.argv) == 3 else re.search(r'^version = "([^"]+)"', manifeste, re.M)[1]
    nom = f"nativeui-dotnet-{version}-{SYSTEME}-{PROCESSEUR}"
    with tempfile.TemporaryDirectory() as t:
        paquet, natives = Path(t) / "paquet" / nom, Path(t) / "natives"
        paquet.mkdir(parents=True)
        natives.mkdir()
        fichiers = construire()
        bibliotheque = {"linux": "libnativeui_c.so", "macos": "libnativeui_c.dylib", "windows": "nativeui_c.dll"}[SYSTEME]
        shutil.copy2(trouver(fichiers, bibliotheque), natives)
        if SYSTEME == "windows":
            shutil.copy2(trouver(fichiers, AMORCE), natives)
        commun = ("-c", "Release", "-o", str(paquet), "--nologo", "-v", "quiet", f"-p:Version={version}")
        dotnet("pack", str(CSHARP / "NativeUI"), *commun)
        dotnet("pack", str(CSHARP / "Runtime"), *commun, f"-p:Rid={RID}", f"-p:Natives={natives.as_posix()}")
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, paquet)
        (paquet / "LISEZMOI.md").write_text(LISEZMOI.format(version=version, rid=RID), encoding="utf-8", newline="\n")
        archive = Path(shutil.make_archive(str(sortie / nom), "zip", paquet.parent, nom))
    essayer(archive, nom, version)
    print(f"{archive} : {archive.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

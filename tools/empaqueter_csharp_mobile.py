#!/usr/bin/env python3
"""Fabrique les paquets NuGet des applications Android ou iOS en C#.

    tools/empaqueter_csharp_mobile.py android /tmp/release [version] [--paquet nativeui-android-….zip] [--essai]
    tools/empaqueter_csharp_mobile.py ios /tmp/release [version] [--essai]

Le résultat est une archive avec deux paquets : les classes, et ce qu'il faut pour ce système.
Rien n'est publié. Il faut le SDK .NET 10 et sa charge de travail, `dotnet workload install
android` ou `ios`.

- Android : ANDROID_HOME, et l'archive de tools/empaqueter_android.py, cherchée dans le
  dossier du résultat si `--paquet` ne la donne pas.
- iOS : un Mac, Xcode, et les cibles Rust `aarch64-apple-ios` et `aarch64-apple-ios-sim`.

Avec `--essai`, l'exemple « Courses » et un programme qui se vérifie lui-même sont construits
avec ces paquets seuls ; sur iOS, ils sont aussi lancés dans le simulateur. NATIVEUI_CAPTURE
donne le dossier des images. Sous Android, `--garder` donne un dossier où copier les APK.
"""

import argparse
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

from empaqueter_csharp import CSHARP, RACINE, SOURCES, dotnet

IOS = {"ios-arm64": "aarch64-apple-ios", "ios-arm64-simulator": "aarch64-apple-ios-sim"}
MINIMUM = "17.0"
NOMS = {"android": "Android", "ios": "iOS"}
LISEZMOI = """# NativeUI {version} pour {systeme}, en C#

Ce dossier est une source NuGet.

```sh
dotnet nuget add source <ce dossier> --name nativeui-{cle}
dotnet add package ax.ibr.NativeUI.{systeme} --version {version}
```

Guide : https://github.com/IbraxTheKing/nativeui/blob/main/docs/ffi/mobile.md

Licence MIT ou Apache-2.0, au choix.
"""


def lancer(*commande: object, **options: object) -> None:
    subprocess.run([str(c) for c in commande], check=True, **options)


def aar(archive: Path, dossier: Path) -> Path:
    """L'AAR du dépôt Maven, sans ce qui ne sert qu'à C et C++ : une seconde copie de la bibliothèque."""
    with zipfile.ZipFile(archive) as z:
        (nom,) = [n for n in z.namelist() if re.search(r"/nativeui-android-[^/]+\.aar$", n)]
        complet = Path(z.extract(nom, dossier))
    resultat = dossier / "nativeui-android.aar"
    with zipfile.ZipFile(complet) as source, zipfile.ZipFile(resultat, "w", zipfile.ZIP_DEFLATED) as z:
        for element in source.infolist():
            if not element.filename.startswith("prefab/"):
                z.writestr(element, source.read(element))
    return resultat


def xcframework(dossier: Path, version: str) -> Path:
    """La bibliothèque en framework dynamique : .NET la charge par son nom, et la signe avec l'application."""
    cadres = []
    for tranche, cible in IOS.items():
        lancer("cargo", "rustc", "-p", "nativeui-ffi", "--lib", "--crate-type", "cdylib", "--release", "--target", cible, "--",
               "-C", "strip=symbols", "-C", "link-arg=-Wl,-install_name,@rpath/nativeui_c.framework/nativeui_c",
               cwd=RACINE, env=os.environ | {"IPHONEOS_DEPLOYMENT_TARGET": MINIMUM})
        cadre = dossier / tranche / "nativeui_c.framework"
        cadre.mkdir(parents=True)
        shutil.copy2(RACINE / "target" / cible / "release/libnativeui_c.dylib", cadre / "nativeui_c")
        numero = re.sub(r"[^0-9.].*", "", version)
        with (cadre / "Info.plist").open("wb") as f:
            plistlib.dump({
                "CFBundleDevelopmentRegion": "fr",
                "CFBundleExecutable": "nativeui_c",
                "CFBundleIdentifier": "ax.ibr.nativeui.c",
                "CFBundleInfoDictionaryVersion": "6.0",
                "CFBundleName": "nativeui_c",
                "CFBundlePackageType": "FMWK",
                "CFBundleShortVersionString": numero,
                "CFBundleVersion": numero,
                "CFBundleSupportedPlatforms": ["iPhoneSimulator" if "simulator" in tranche else "iPhoneOS"],
                "MinimumOSVersion": MINIMUM,
            }, f)
        cadres += ["-framework", cadre]
    resultat = dossier / "NativeUI.xcframework"
    lancer("xcodebuild", "-create-xcframework", *cadres, "-output", resultat)
    return resultat


def essayer(systeme: str, paquets: Path, version: str, travail: Path, garder: Path | None) -> None:
    # Un cache neuf : sinon, un paquet de même version essayé plus tôt servirait.
    env = os.environ | {"NUGET_PACKAGES": str(travail / "cache")}
    (travail / "nuget.config").write_text(SOURCES.format(dossier=paquets.as_posix()), encoding="utf-8")
    applications = {"courses": travail / "courses", "essai": travail / "essai"}
    for dossier in applications.values():
        shutil.copytree(RACINE / "examples/mobile/csharp", dossier, ignore=shutil.ignore_patterns("bin", "obj"))
    shutil.copy2(CSHARP / "EssaiMobile.cs", applications["essai"] / "ShoppingList.cs")

    def construire(nom: str, configuration: str, *reglages: str) -> Path:
        dotnet("build", str(applications[nom]), "-c", configuration, "--nologo", "-v", "quiet", "-warnaserror",
               f"-p:TargetFrameworks=net10.0-{systeme}", f"-p:NativeUIVersion={version}", f"-p:ApplicationId=ax.ibr.nativeui.{nom}.csharp", *reglages, env=env)
        return applications[nom] / "bin" / configuration / f"net10.0-{systeme}"

    if systeme == "android":
        for nom in applications:
            sortie = construire(nom, "Release", f"-p:AndroidSdkDirectory={os.environ['ANDROID_HOME']}")
            (apk,) = sortie.glob("*-Signed.apk")
            bibliotheques = {n for n in zipfile.ZipFile(apk).namelist() if n.endswith("/libnativeui_jni.so")}
            if bibliotheques != {f"lib/{a}/libnativeui_jni.so" for a in ("arm64-v8a", "x86_64")}:
                sys.exit(f"{apk.name} : bibliothèques {bibliotheques}")
            if garder:
                garder.mkdir(parents=True, exist_ok=True)
                shutil.copy2(apk, garder / f"{nom}-csharp.apk")
        return

    # Pour un iPhone : compilé d'avance, comme pour l'App Store, mais sans signature.
    construire("courses", "Release", "-p:RuntimeIdentifier=ios-arm64", "-p:EnableCodeSigning=false")
    bundles = {nom: next((construire(nom, "Debug", "-p:RuntimeIdentifier=iossimulator-arm64")).glob("**/*.app")) for nom in applications}
    for bundle in bundles.values():
        # .NET ne démarre pas sans elle, et la réduction retire ce que l'application n'appelle pas.
        if not any(bundle.rglob("Microsoft.iOS.dll")):
            sys.exit(f"{bundle} : Microsoft.iOS.dll manque")
    simulateur = RACINE / "tools/ios/simulateur.sh"
    lancer(simulateur, bundles["essai"], timeout=600)
    with subprocess.Popen([simulateur, bundles["courses"]]) as application:
        time.sleep(20)
        en_vie = application.poll() is None
        if images := os.environ.get("NATIVEUI_CAPTURE"):
            lancer("xcrun", "simctl", "io", "booted", "screenshot", Path(images) / "courses-csharp.png")
        subprocess.run(["xcrun", "simctl", "terminate", "booted", "ax.ibr.nativeui.courses.csharp"], check=False)
    if not en_vie:
        sys.exit("courses s'est arrêtée toute seule")


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("systeme", choices=NOMS)
    a.add_argument("sortie", type=Path)
    a.add_argument("version", nargs="?")
    a.add_argument("--paquet", type=Path)
    a.add_argument("--garder", type=Path)
    a.add_argument("--essai", action="store_true")
    o = a.parse_args()
    version = o.version or re.search(r'^version = "([^"]+)"', (RACINE / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    sortie = o.sortie.resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    nom = f"nativeui-dotnet-{version}-{o.systeme}"
    with tempfile.TemporaryDirectory() as t:
        travail = Path(t).resolve()
        paquet, natif = travail / nom, travail / "natif"
        paquet.mkdir()
        natif.mkdir()
        # Une copie : `dotnet` laisserait ses fichiers dans le dépôt, et lit le nuget.config d'au-dessus.
        sources = travail / "sources/csharp"
        shutil.copytree(CSHARP, sources, ignore=shutil.ignore_patterns("bin", "obj"))
        (travail / "sources/nuget.config").write_text(SOURCES.format(dossier=paquet.as_posix()), encoding="utf-8")
        env = os.environ | {"NUGET_PACKAGES": str(travail / "cache")}
        commun = ("-c", "Release", "-o", str(paquet), "--nologo", "-v", "quiet", f"-p:Version={version}")
        dotnet("pack", str(sources / "NativeUI"), *commun, env=env)
        if o.systeme == "android":
            archive = o.paquet or sortie / f"nativeui-android-{version}.zip"
            dotnet("pack", str(sources / "Android"), *commun, f"-p:Aar={aar(archive, natif)}", f"-p:AndroidSdkDirectory={os.environ['ANDROID_HOME']}", env=env)
        else:
            dotnet("pack", str(sources / "iOS"), *commun, f"-p:Cadre={xcframework(natif, version)}", env=env)
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, paquet)
        (paquet / "LISEZMOI.md").write_text(LISEZMOI.format(version=version, systeme=NOMS[o.systeme], cle=o.systeme), encoding="utf-8")
        resultat = Path(shutil.make_archive(str(sortie / nom), "zip", travail, nom))
        if o.essai:
            essayer(o.systeme, paquet, version, travail, o.garder)
    print(f"{resultat} : {resultat.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

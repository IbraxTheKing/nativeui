#!/usr/bin/env python3
"""Rend une application NativeUI autonome sous Windows : WinUI 3 à côté d'elle.

L'application n'a alors plus besoin du Windows App Runtime (plus de 100 Mo à
installer sur le PC) : seules les DLL dont NativeUI se sert l'accompagnent,
environ 50 Mo sur le disque et 15 dans un installateur compressé. C'est le mode
« self-contained » de Microsoft (Microsoft.WindowsAppSDK.SelfContained.targets),
sans MSBuild.

    python tools/windows/autonome.py target/release/app.exe sortie/ --langues fr-FR,en-US

`sortie/` reçoit une copie de l'exécutable, dont le manifeste déclare les classes
de WinUI, et tout ce qu'il faut livrer avec lui. Demande le SDK Windows (mt.exe,
makepri.exe), présent avec Visual Studio. Les programmes ainsi livrés tournent à
partir de Windows 10 1903.
"""
import argparse
import glob
import io
import os
import pathlib
import shutil
import subprocess
import tempfile
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

# La même version que crates/nativeui-backend-winui/build.rs
VERSION = "2.7.2"
PACKAGES = ["winui", "foundation", "interactiveexperiences", "dwrite"]
# Outils de conception, notifications poussées et agents : sans usage ici.
USELESS = {"microsoft.ui.designer.dll", "pushnotificationslongrunningtask.proxystub.dll", "deploymentagent.exe", "restartagent.exe"}
NS = {"m": "http://schemas.microsoft.com/appx/manifest/foundation/windows10"}


def package(name, cache):
    pid = f"microsoft.windowsappsdk.{name}"
    base = f"https://api.nuget.org/v3-flatcontainer/{pid}"
    version = VERSION
    path = cache / f"{pid}.{version}.nupkg"
    if not path.exists():
        cache.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(f"{base}/{version}/{pid}.{version}.nupkg", timeout=120) as r:
            data = r.read()
        zipfile.ZipFile(io.BytesIO(data)).testzip()
        path.write_bytes(data)
    return zipfile.ZipFile(path)


def tool(name):
    """mt.exe et makepri.exe du SDK Windows le plus récent."""
    found = shutil.which(name)
    if found:
        return found
    root = os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")
    paths = sorted(glob.glob(rf"{root}\Windows Kits\10\bin\10.*\x64\{name}"))
    if not paths:
        raise SystemExit(f"{name} introuvable : installez le SDK Windows")
    return paths[-1]


def registrations(fragments, present):
    """Le manifeste SxS : quelle DLL fournit chaque classe WinRT."""
    out = [
        "<?xml version='1.0' encoding='utf-8' standalone='yes'?>",
        "<assembly manifestVersion='1.0' xmlns:asmv3='urn:schemas-microsoft-com:asm.v3'"
        " xmlns:winrtv1='urn:schemas-microsoft-com:winrt.v1' xmlns='urn:schemas-microsoft-com:asm.v1'>",
    ]
    for f in fragments:
        root = ET.fromstring(f)
        for server in root.findall(".//m:InProcessServer", NS):
            dll = server.find("m:Path", NS).text
            if dll.lower() not in present:
                continue
            out.append(f"  <asmv3:file name='{dll}'>")
            out += [f"    <winrtv1:activatableClass name='{c.get('ActivatableClassId')}' threadingModel='both'/>" for c in server.findall("m:ActivatableClass", NS)]
            out.append("  </asmv3:file>")
        for stub in root.findall(".//m:ProxyStub", NS):
            dll = stub.find("m:Path", NS).text
            if dll.lower() not in present:
                continue
            out.append(f"  <asmv3:file name='{dll}'>")
            out.append(f"    <asmv3:comClass clsid='{{{stub.get('ClassId')}}}'/>")
            out += [f"    <asmv3:comInterfaceProxyStub name='{i.get('Name')}' iid='{{{i.get('InterfaceId')}}}'/>" for i in stub.findall("m:Interface", NS)]
            out.append("  </asmv3:file>")
    out.append("</assembly>")
    return "\n".join(out)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("exe", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--arch", default="x64", choices=["x64", "arm64"])
    p.add_argument("--langues", default="en-US,fr-FR", help="textes de WinUI à garder (défaut : %(default)s)")
    p.add_argument("--cache", type=pathlib.Path, default=pathlib.Path(tempfile.gettempdir()) / "nativeui-winappsdk")
    a = p.parse_args()
    keep = {l.strip().lower() for l in a.langues.split(",")}
    a.out.mkdir(parents=True, exist_ok=True)

    work = pathlib.Path(tempfile.mkdtemp())
    pri = work / "pri"
    pri.mkdir()
    fragments, present, size = [], set(), 0
    prefix = f"runtimes-framework/win-{a.arch}/native/"
    for name in PACKAGES:
        z = package(name, a.cache)
        if "runtimes-framework/package.appxfragment" in z.namelist():
            fragments.append(z.read("runtimes-framework/package.appxfragment"))
        for n in z.namelist():
            if not n.startswith(prefix) or n.endswith("/"):
                continue
            rel = pathlib.PurePosixPath(n[len(prefix):])
            low = rel.name.lower()
            if low in USELESS:
                continue
            if low.endswith(".pri"):
                (pri / rel.name).write_bytes(z.read(n))
                continue
            if low.endswith(".mui") and rel.parts[0].lower() not in keep:
                continue
            if not low.endswith((".dll", ".mui", ".png")):
                continue
            to = a.out / rel
            to.parent.mkdir(parents=True, exist_ok=True)
            data = z.read(n)
            to.write_bytes(data)
            size += len(data)
            if low.endswith(".dll"):
                present.add(low)

    # Les ressources de WinUI (styles des contrôles) sont lues dans resources.pri.
    makepri, config = tool("makepri.exe"), work / "priconfig.xml"
    subprocess.run([makepri, "createconfig", "/cf", str(config), "/dq", "en-US", "/o"], check=True, stdout=subprocess.DEVNULL)
    # Sans découpage par langue ou par échelle : un seul fichier.
    tree = ET.parse(config)
    for e in tree.getroot().findall("packaging"):
        tree.getroot().remove(e)
    tree.write(config, encoding="utf-8", xml_declaration=True)
    subprocess.run([makepri, "new", "/pr", str(pri), "/cf", str(config), "/in", "Application", "/of", str(a.out / "resources.pri"), "/o"], check=True, stdout=subprocess.DEVNULL)

    exe = a.out / a.exe.name
    shutil.copy2(a.exe, exe)
    manifest = work / "winui.manifest"
    manifest.write_text(registrations(fragments, present), encoding="utf-8")
    mt = tool("mt.exe")
    own, merged = work / "app.manifest", work / "merged.manifest"
    inputs = [str(manifest)]
    if subprocess.run([mt, "-nologo", f"-inputresource:{exe};#1", f"-out:{own}"], stdout=subprocess.DEVNULL).returncode == 0:
        inputs.append(str(own))
    subprocess.run([mt, "-nologo", "-manifest", *inputs, f"-out:{merged}"], check=True)
    subprocess.run([mt, "-nologo", "-manifest", str(merged), f"-outputresource:{exe};#1"], check=True)
    shutil.rmtree(work, ignore_errors=True)
    print(f"{exe} : autonome, {len(present)} DLL de WinUI ({size / 1e6:.0f} Mo)")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Télécharge les métadonnées (.winmd) du Windows App SDK depuis NuGet.

Les .winmd ne sont pas redistribuables avec le dépôt (licence Microsoft) :
ce script les place dans `target/winmd/<version>/`, où le générateur
`tools/bindgen` vient les lire.

    python3 crates/nativeui-backend-winui/tools/fetch_winmd.py [version]
"""
import io
import os
import sys
import urllib.request
import zipfile

VERSION = sys.argv[1] if len(sys.argv) > 1 else "2.7.2"
PACKAGES = {
    "microsoft.windowsappsdk.winui": ["metadata/Microsoft.UI.Xaml.winmd", "metadata/Microsoft.UI.Text.winmd"],
    "microsoft.windowsappsdk.interactiveexperiences": [
        "metadata/10.0.18362.0/Microsoft.UI.winmd",
        "metadata/10.0.18362.0/Microsoft.Foundation.winmd",
        "metadata/10.0.18362.0/Microsoft.Graphics.winmd",
    ],
    "microsoft.windowsappsdk.foundation": ["metadata/Microsoft.Windows.ApplicationModel.Resources.winmd"],
}

root = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
out = os.path.join(root, "target", "winmd", VERSION)
os.makedirs(out, exist_ok=True)
for package, files in PACKAGES.items():
    url = f"https://api.nuget.org/v3-flatcontainer/{package}/{VERSION}/{package}.{VERSION}.nupkg"
    print("↓", url)
    with urllib.request.urlopen(url) as r:
        archive = zipfile.ZipFile(io.BytesIO(r.read()))
    for name in files:
        target = os.path.join(out, os.path.basename(name))
        with open(target, "wb") as f:
            f.write(archive.read(name))
        print("  →", os.path.relpath(target, root))
print(out)

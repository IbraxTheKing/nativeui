#!/usr/bin/env python3
"""Fabrique le paquet Python (wheel) de la machine courante.

    tools/empaqueter_python.py /tmp/release [version]

Il contient la bibliothèque native et sert à toutes les versions de Python. Il est
installé dans un environnement neuf et essayé avant d'être rendu. Rien n'est publié.
La version est celle de Cargo.toml si elle n'est pas donnée.
"""

import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import venv
from pathlib import Path

from empaqueter_c import CRATE, PROCESSEUR, RACINE, SYSTEME, bibliotheque

SOURCES = RACINE / "bindings/python"


def plateforme() -> str:
    """Où le paquet s'installe, d'après la machine qui le compile."""
    if SYSTEME == "windows":
        return {"x86_64": "win_amd64", "aarch64": "win_arm64"}[PROCESSEUR]
    if SYSTEME == "macos":
        # Les minimums de Rust.
        return {"x86_64": "macosx_10_12_x86_64", "aarch64": "macosx_11_0_arm64"}[PROCESSEUR]
    # GTK reste celui du système : seule la glibc est promise.
    return f"manylinux_{platform.libc_ver()[1].replace('.', '_')}_{PROCESSEUR}"


def essayer(wheel: Path) -> None:
    """Installé seul dans un environnement neuf, loin des sources."""
    with tempfile.TemporaryDirectory() as t:
        venv.create(t, with_pip=True)
        python = Path(t) / ("Scripts/python.exe" if SYSTEME == "windows" else "bin/python")
        env = {k: v for k, v in os.environ.items() if k not in ("PYTHONPATH", "NATIVEUI_LIBRARY")}
        subprocess.run([python, "-m", "pip", "install", "--quiet", "--no-index", wheel], check=True, env=env)
        essai = shutil.copy2(SOURCES / "tests/conformite.py", t)
        subprocess.run([python, essai], check=True, cwd=t, env=env)


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    sortie = Path(sys.argv[1]).resolve()
    sortie.mkdir(parents=True, exist_ok=True)
    manifeste = (RACINE / "Cargo.toml").read_text(encoding="utf-8")
    version = sys.argv[2] if len(sys.argv) == 3 else re.search(r'^version = "([^"]+)"', manifeste, re.M)[1]
    # « 1.0.0-rc.2 » s'écrit « 1.0.0rc2 » pour Python.
    # Un autre suffixe, celui des essais de la CI par exemple, devient « .dev ».
    version = re.sub(r"-(\w+)\.?", lambda m: {"alpha": "a", "beta": "b", "rc": "rc"}.get(m[1], ".dev"), version)
    entete = (CRATE / "include/nativeui.h").read_text(encoding="utf-8")
    majeure = re.search(r"^#define NUI_ABI_VERSION_MAJOR (\d+)$", entete, re.M)[1]

    with tempfile.TemporaryDirectory() as t:
        projet = Path(t) / "projet"
        shutil.copytree(SOURCES, projet, ignore=shutil.ignore_patterns("tests", "__pycache__", "build", "*.egg-info"))
        for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
            shutil.copy2(RACINE / licence, projet)
        bibliotheque(Path(t) / "lib", majeure)
        for f in (Path(t) / "lib").iterdir():
            # Ni le lien ni le fichier qui ne servent qu'à lier.
            if not f.is_symlink() and f.suffix != ".lib":
                shutil.copy2(f, projet / "src/nativeui")
        pyproject = projet / "pyproject.toml"
        texte = pyproject.read_text(encoding="utf-8")
        assert 'version = "0"' in texte
        pyproject.write_text(texte.replace('version = "0"', f'version = "{version}"'), encoding="utf-8")
        (projet / "setup.cfg").write_text(f"[bdist_wheel]\nplat_name = {plateforme()}\n", encoding="utf-8")
        subprocess.run([sys.executable, "-m", "pip", "wheel", "--quiet", "--no-deps", "-w", t, projet], check=True)
        [wheel] = Path(t).glob("*.whl")
        wheel = Path(shutil.copy2(wheel, sortie))
    essayer(wheel)
    print(f"{wheel} : {wheel.stat().st_size / 1e6:.1f} Mo")


if __name__ == "__main__":
    main()

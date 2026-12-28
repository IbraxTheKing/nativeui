#!/usr/bin/env python3
"""Règle la version de l'espace de travail d'après l'étiquette d'une release.

    tools/versionner.py 1.0-rc.1          # écrit 1.0.0-rc.1 dans Cargo.toml
    tools/versionner.py --lire v1.2       # affiche 1.2.0, ne change rien

Cargo exige trois nombres : ceux qui manquent valent zéro, et un « v » au début
est ignoré. Le dossier courant doit être la racine du dépôt.
"""

import re
import sys

ETIQUETTE = re.compile(
    r"v?(0|[1-9]\d*)(?:\.(0|[1-9]\d*))?(?:\.(0|[1-9]\d*))?"
    r"(-(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*)?"
)


def version(etiquette: str) -> str:
    m = ETIQUETTE.fullmatch(etiquette)
    if not m:
        sys.exit(
            f"« {etiquette} » ne donne pas une version valide pour Cargo. "
            "Exemples : 1.0.0, v1.2, 1.0-rc.1 (trois nombres au plus)."
        )
    return ".".join(n or "0" for n in m.group(1, 2, 3)) + (m[4] or "")


def main() -> None:
    args = sys.argv[1:]
    lire = args[:1] == ["--lire"]
    if len(args) != 1 + lire:
        sys.exit(__doc__)
    v = version(args[-1])
    if not lire:
        with open("Cargo.toml", encoding="utf-8", newline="") as f:
            texte = f.read()
        ancienne = re.search(r'^version = "([^"]+)"', texte, re.M)
        if not ancienne:
            sys.exit("Cargo.toml : version de l'espace de travail introuvable")
        # La version du paquet, et celle qu'exigent les crates entre elles.
        texte = re.sub(r'^version = "[^"]+"', f'version = "{v}"', texte, count=1, flags=re.M)
        texte = re.sub(r'^(nativeui[\w-]* = \{ version = )"[^"]+"', rf'\1"{v}"', texte, flags=re.M)
        with open("Cargo.toml", "w", encoding="utf-8", newline="") as f:
            f.write(texte)
        if ancienne[1] != v:
            print(f"Cargo.toml : {ancienne[1]} → {v}", file=sys.stderr)
    print(v)


main()

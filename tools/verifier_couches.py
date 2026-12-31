#!/usr/bin/env python3
"""Vérifie qu'aucune crate ne dépend d'une couche plus haute que la sienne.

    tools/verifier_couches.py

Les règles sont celles de docs/architecture/couches.md : les changer ici, c'est
changer l'architecture. Bibliothèque standard seulement ; lancé en CI.
"""

import json
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
BACKENDS = {f"nativeui-backend-{b}" for b in ("gtk", "winui", "appkit", "android", "uikit")}

# Crate → crates NativeUI dont elle peut dépendre. Tout le reste est refusé.
AUTORISEES = {
    "nativeui-platform": set(),
    "nativeui-core": {"nativeui-platform"},
    "nativeui-editor": {"nativeui-platform"},
    **{b: {"nativeui-platform"} for b in BACKENDS},
    "nativeui": {"nativeui-platform", "nativeui-core", "nativeui-editor", "nativeui-devtools"} | BACKENDS,
    "nativeui-mobile": {"nativeui-platform", "nativeui-core", "nativeui"} | BACKENDS,
    # Modules : comme ceux de tiers, ils ne connaissent que l'API publique.
    **{m: {"nativeui"} for m in ("nativeui-data", "nativeui-charts", "nativeui-workspace")},
    "nativeui-conformance": {"nativeui-platform"},
    # Frontière des autres langages : elle traduit, sans rien ajouter.
    "nativeui-ffi": {"nativeui", "nativeui-core", "nativeui-platform"},
    "nativeui-jni": {"nativeui-ffi"},
    # Développement : jamais dans une application publiée (feature `devtools`).
    "nativeui-devtools": {"nativeui-platform", "nativeui-backend-uikit", "nativeui-backend-android"},
    # Outils : ni fenêtre ni toolkit ; `nativeui` n'est lue que par leurs tests.
    # La mise en page de l'aperçu est celle, en Rust pur, du backend UIKit.
    "nativeui-tooling": {"nativeui-platform", "nativeui-core", "nativeui-backend-uikit", "nativeui-devtools"},
}
# Crates extérieures admises hors des backends, qui choisissent les leurs.
EXTERIEURES = {"nativeui-editor": {"unicode-segmentation", "unicode-width"}, "nativeui-tooling": {"serde_json"}, "nativeui-devtools": {"serde_json"}, "nativeui-jni": {"jni"}}
# Applications : elles peuvent dépendre de tout.
APPLICATIONS = {"carnet"}


def main() -> int:
    brut = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=RACINE, check=True, capture_output=True, text=True
    ).stdout
    erreurs = []
    for paquet in json.loads(brut)["packages"]:
        nom = paquet["name"]
        if nom in APPLICATIONS:
            continue
        if nom not in AUTORISEES:
            erreurs.append(f"{nom} : crate inconnue ; lui donner une couche ici et dans docs/architecture/couches.md")
            continue
        for d in paquet["dependencies"]:
            # Les tests peuvent regarder plus haut ou à côté (conformité).
            if d["kind"] == "dev":
                continue
            cible = d["name"]
            if cible.startswith("nativeui"):
                if cible not in AUTORISEES[nom]:
                    erreurs.append(f"{nom} → {cible} : dépendance interdite entre couches")
            elif nom not in BACKENDS and cible not in EXTERIEURES.get(nom, set()):
                erreurs.append(f"{nom} → {cible} : dépendance extérieure à ajouter ici si elle est voulue")
    for e in erreurs:
        print(e, file=sys.stderr)
    if not erreurs:
        print("Couches respectées.")
    return 1 if erreurs else 0


if __name__ == "__main__":
    sys.exit(main())

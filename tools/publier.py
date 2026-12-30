#!/usr/bin/env python3
"""Publie sur crates.io les crates de l'espace de travail qui n'y sont pas encore.

    tools/publier.py            # liste, puis essai à blanc : rien n'est envoyé
    tools/publier.py --publier  # publication, irréversible

À relancer après un arrêt en cours de route : ce qui est publié est sauté.
crates.io limite le nombre de crates créées d'affilée ; la première fois,
attendre le délai qu'il donne et relancer. Voir docs/publication.md.
"""

import json
import subprocess
import sys
import urllib.error
import urllib.request


def index(nom: str) -> str:
    """Chemin d'une crate dans l'index de crates.io (noms de 4 lettres et plus)."""
    return f"https://index.crates.io/{nom[:2]}/{nom[2:4]}/{nom}"


def versions(nom: str) -> set[str]:
    demande = urllib.request.Request(index(nom), headers={"User-Agent": "nativeui-publier"})
    try:
        with urllib.request.urlopen(demande, timeout=30) as r:
            return {json.loads(ligne)["vers"] for ligne in r.read().decode().splitlines() if ligne}
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return set()
        raise


def main() -> int:
    pour_de_bon = sys.argv[1:] == ["--publier"]
    if sys.argv[1:] and not pour_de_bon:
        sys.exit(__doc__)
    brut = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], check=True, capture_output=True, text=True)
    reste = []
    for c in json.loads(brut.stdout)["packages"]:
        if c["publish"] == []:
            continue
        deja = c["version"] in versions(c["name"])
        print(f"{c['name']} {c['version']} : {'déjà publiée' if deja else 'à publier'}")
        if not deja:
            reste += ["-p", c["name"]]
    if not reste:
        print("Tout est publié.")
        return 0
    sys.stdout.flush()
    # Cargo publie dans l'ordre des dépendances. `--allow-dirty` : la version
    # vient d'être écrite d'après l'étiquette.
    return subprocess.run(["cargo", "publish", "--allow-dirty", *([] if pour_de_bon else ["--dry-run"]), *reste]).returncode


if __name__ == "__main__":
    sys.exit(main())

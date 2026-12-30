#!/usr/bin/env python3
"""En-tête C de NativeUI, et compatibilité de son ABI.

    tools/entete_c.py                 génère crates/nativeui-ffi/include/nativeui.h
    tools/entete_c.py --verifier      échoue si l'en-tête n'est plus à jour
    tools/entete_c.py --abi <ref>     compare l'ABI à celle d'une révision Git

Les deux premières demandent `cbindgen` (`cargo install cbindgen --version
0.29.4 --locked`). Règles de version : docs/ffi/versions.md.
"""

import re
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
CRATE = RACINE / "crates/nativeui-ffi"
ENTETE = CRATE / "include/nativeui.h"
# Sans garantie : aides aux essais.
HORS_ABI = re.compile(r"\bnui_test_\w+")


def generer() -> str:
    brut = subprocess.run(
        ["cbindgen", "--quiet", "--config", str(CRATE / "cbindgen.toml"), str(CRATE)], check=True, capture_output=True, text=True, encoding="utf-8"
    ).stdout
    # Une constante négative reste une seule valeur dans une expression.
    return re.sub(r"^(#define NUI_\w+) (-\d+)$", r"\1 (\2)", brut.replace("\r\n", "\n"), flags=re.M)


def declarations(source: str) -> dict[str, str]:
    """Nom → déclaration normalisée : fonctions, types et constantes."""
    source = re.sub(r"/\*.*?\*/", " ", source, flags=re.S)
    source = re.sub(r"//[^\n]*", " ", source)
    trouvees = {}
    for nom, valeur in re.findall(r"^#define\s+(NUI_\w+)\s+(.+)$", source, flags=re.M):
        trouvees[nom] = f"#define {nom} {valeur.strip()}"
    source = re.sub(r"^#[^\n]*$", " ", source, flags=re.M)
    plat = re.sub(r"\s+", " ", source)
    for corps, nom in re.findall(r"typedef struct (?:\w+ )?\{([^}]*)\} (\w+);", plat):
        trouvees[nom] = f"struct {nom} {{{corps.strip()}}}"
    plat = re.sub(r"typedef struct (?:\w+ )?\{[^}]*\} \w+;", " ", plat)
    for d in plat.split(";"):
        d = re.sub(r'extern "C" \{', "", d).strip()
        nom = re.search(r"\b(nui_\w+)\s*\(", d) or re.search(r"\(\*(\w+)\)", d) or re.search(r"\b(Nui\w+)$", d)
        if nom:
            # Le nom d'un paramètre ne fait pas partie de l'ABI.
            trouvees[nom.group(1)] = re.sub(r"(?<=[\s*])[a-z_]+(?=[,)])", "", d) if nom.group(1).startswith("nui_") else d
    return {n: d for n, d in trouvees.items() if not HORS_ABI.match(n)}


def version(d: dict[str, str]) -> tuple[int, int]:
    return tuple(int(d[f"NUI_ABI_VERSION_{p}"].split()[-1]) for p in ("MAJOR", "MINOR"))


def comparer(avant: dict[str, str], apres: dict[str, str]) -> list[str]:
    """Ce que la version annoncée ne permet pas."""
    va, vb = version(avant), version(apres)
    ruptures, ajouts = [], [n for n in apres if n not in avant]
    for nom, d in avant.items():
        if nom.startswith("NUI_ABI_VERSION_"):
            continue
        if nom not in apres:
            ruptures.append(f"{nom} : retiré")
        elif apres[nom] != d:
            champs = re.fullmatch(r"struct \w+ \{(.*)\}", d)
            # NuiEvent annonce sa taille : elle peut grandir par la fin.
            if nom == "NuiEvent" and champs and apres[nom].startswith(d[:-1]):
                ajouts.append(nom)
            else:
                ruptures.append(f"{nom} : modifié\n    avant : {d}\n    après : {apres[nom]}")
    if ruptures and not (vb[0] > va[0] or (va[0] == vb[0] == 0 and vb[1] > va[1])):
        return ruptures + [f"rupture de l'ABI sans nouvelle version ({va[0]}.{va[1]} → {vb[0]}.{vb[1]})"]
    if ajouts and vb <= va:
        return [f"{n} : ajouté" for n in ajouts] + [f"ajout sans nouvelle version mineure ({va[0]}.{va[1]})"]
    return []


def main(args: list[str]) -> int:
    if not args:
        ENTETE.parent.mkdir(exist_ok=True)
        ENTETE.write_text(generer(), encoding="utf-8", newline="\n")
        print(f"{ENTETE.relative_to(RACINE)} : {len(declarations(ENTETE.read_text(encoding='utf-8')))} déclarations")
        return 0
    if args == ["--verifier"]:
        if generer() != ENTETE.read_text(encoding="utf-8"):
            print("L'en-tête C n'est plus à jour : lancer tools/entete_c.py", file=sys.stderr)
            return 1
        print("En-tête C à jour.")
        return 0
    if len(args) == 2 and args[0] == "--abi":
        r = subprocess.run(
            ["git", "show", f"{args[1]}:{ENTETE.relative_to(RACINE).as_posix()}"], cwd=RACINE, capture_output=True, text=True, encoding="utf-8"
        )
        if r.returncode:
            print(f"Pas d'en-tête dans {args[1]} : rien à comparer.")
            return 0
        erreurs = comparer(declarations(r.stdout), declarations(ENTETE.read_text(encoding="utf-8")))
        for e in erreurs:
            print(e, file=sys.stderr)
        print("ABI incompatible." if erreurs else "ABI compatible.")
        return 1 if erreurs else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

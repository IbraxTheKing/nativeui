#!/usr/bin/env python3
"""Génère ce que les liaisons tirent mot pour mot de l'en-tête C.

    tools/liaisons.py               écrit les fichiers
    tools/liaisons.py --verifier    échoue si l'un d'eux n'est plus à jour

Signatures, constantes et énumérations seulement : l'interface de chaque langage
s'écrit à la main. Bibliothèque standard seulement ; lancé en CI.
"""

import re
import sys
from dataclasses import dataclass
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
ENTETE = RACINE / "crates/nativeui-ffi/include/nativeui.h"
AVIS = "Généré par tools/liaisons.py depuis nativeui.h : ne pas modifier."

# Énumération → préfixe des constantes C et rôle.
ENUMERATIONS = {
    "Align": ("NUI_ALIGN_", "Placement d'un widget dans la place qu'on lui donne."),
    "Orientation": (("NUI_HORIZONTAL", "NUI_VERTICAL"), "Direction d'une disposition ou de volets."),
    "TextStyle": ("NUI_TEXT_", "Rôle typographique d'un texte."),
    "Tone": ("NUI_TONE_", "Ton d'un texte, d'une icône ou d'un message."),
    "ButtonStyle": ("NUI_BUTTON_", "Apparence d'un bouton."),
    "ButtonRole": ("NUI_ROLE_", "Rôle d'un bouton de dialogue."),
    "DialogKind": ("NUI_DIALOG_", "Gravité d'un message."),
    "FileDialogMode": ("NUI_FILE_", "Ce que choisit un sélecteur de fichiers."),
    "ColorScheme": ("NUI_SCHEME_", "Apparence claire ou sombre."),
    "Material": ("NUI_MATERIAL_", "Matériau voulu ; le système donne celui qu'il a."),
    "AccessibleRole": ("NUI_ACCESSIBLE_", "Rôle lu par les lecteurs d'écran."),
    "Politeness": (("NUI_POLITE", "NUI_ASSERTIVE"), "Une annonce attend, ou interrompt."),
    "Platform": ("NUI_PLATFORM_", "Système."),
    "Support": ("NUI_SUPPORT_", "Niveau de prise en charge."),
    "Capability": ("NUI_CAPABILITY_", "Ce qu'un système sait faire ou non."),
    "LineEditKind": ("NUI_LINE_EDIT_", "Sorte de champ de saisie."),
    "ChoiceKind": ("NUI_CHOICE_", "Forme d'un choix."),
}


@dataclass
class Fonction:
    nom: str
    retour: str
    parametres: list  # (type, nom)


@dataclass
class Entete:
    constantes: dict  # nom → (valeur, documentation)
    fonctions: list

    def membres(self, enumeration: str):
        """(nom court, constante C, valeur, documentation)."""
        prefixe, _ = ENUMERATIONS[enumeration]
        for nom, (valeur, doc) in self.constantes.items():
            if isinstance(prefixe, tuple):
                if nom in prefixe:
                    yield nom.removeprefix("NUI_"), nom, valeur, doc
            elif nom.startswith(prefixe):
                court = nom.removeprefix(prefixe)
                yield ("UNSUPPORTED" if (enumeration, court) == ("Support", "NONE") else court), nom, valeur, doc


def lire() -> Entete:
    source = re.sub(r"/\*.*?\*/", "", ENTETE.read_text(encoding="utf-8"), flags=re.S)
    constantes = {}
    for doc, nom, valeur in re.findall(r"((?:^//[^\n]*\n)*)^#define (NUI_\w+) \(?(-?\d+)\)?$", source, flags=re.M):
        constantes[nom] = (int(valeur), " ".join(l.lstrip("/ ") for l in doc.splitlines()))
    plat = re.sub(r"//[^\n]*|^#[^\n]*$", " ", source, flags=re.M)
    fonctions = []
    for retour, nom, liste in re.findall(r"([\w \*]+?)\s*\b(nui_\w+)\(([^)]*)\);", plat):
        parametres = []
        for p in "" if liste.strip() == "void" else filter(None, map(str.strip, liste.split(","))):
            t, n = re.fullmatch(r"(.*?)(\w+)", " ".join(p.split())).groups()
            parametres.append((t.strip().replace(" *", "*"), n))
        fonctions.append(Fonction(nom, " ".join(retour.split()).replace(" *", "*"), parametres))
    assert len(fonctions) > 200, len(fonctions)
    return Entete(constantes, fonctions)


# ── Python ──────────────────────────────────────────────────────────────

CTYPES = {
    "void": "None",
    "char*": "c_void_p",
    "const char*": "c_char_p",
    "const char*const*": "POINTER(c_char_p)",
    "void*": "c_void_p",
    "size_t": "c_size_t",
    "size_t*": "POINTER(c_size_t)",
    "double": "c_double",
    "double*": "POINTER(c_double)",
    "uint32_t": "c_uint32",
    "int32_t": "c_int32",
    "int64_t": "c_int64",
    "int64_t*": "POINTER(c_int64)",
    "int32_t*": "POINTER(c_int32)",
    "const uint8_t*": "c_char_p",
    "const NuiColor*": "POINTER(NuiColor)",
    "NuiRect*": "POINTER(NuiRect)",
    "const NuiFileFilter*": "POINTER(NuiFileFilter)",
    "const NuiButtonRole*": "POINTER(c_int32)",
    "NuiMenu*const*": "POINTER(c_void_p)",
    "NuiCallback": "NuiCallback",
    "NuiDestroy": "NuiDestroy",
}
ENTIERS = {"NuiStatus", "NuiBool", "NuiEventType"} | {f"Nui{e}" for e in ENUMERATIONS}


def ctypes_de(t: str) -> str:
    if t in CTYPES:
        return CTYPES[t]
    if t in ENTIERS:
        return "c_int32"
    if t.endswith("*") and t[:-1] in ENTIERS:
        return "POINTER(c_int32)"
    # Un handle est un numéro.
    assert re.fullmatch(r"Nui\w+\*", t), t
    return "c_void_p"


def python(e: Entete) -> dict:
    abi = [f'"""Signatures de l\'interface C. {AVIS}"""', "", "from ctypes import POINTER, c_char_p, c_double, c_int32, c_int64, c_size_t, c_uint32, c_void_p", ""]
    abi += ["from ._structs import NuiCallback, NuiColor, NuiDestroy, NuiFileFilter, NuiRect", ""]
    enumerees = {c for n in ENUMERATIONS for _, c, _, _ in e.membres(n)}
    abi += [f"{n.removeprefix('NUI_')} = {v}" for n, (v, _) in e.constantes.items() if n not in enumerees]
    abi += ["", "# Retour, arguments, et ce que vérifie l'appel.", "FUNCTIONS = {"]
    for f in e.fonctions:
        arguments = "".join(ctypes_de(t) + ", " for t, _ in f.parametres).rstrip(" ")
        genre = "status" if f.retour == "NuiStatus" and f.nom != "nui_last_error" else "string" if f.retour == "char*" else ""
        if re.fullmatch(r"Nui\w+\*", f.retour):
            genre = "handle"
        abi.append(f'    "{f.nom}": ({ctypes_de(f.retour)}, ({arguments}), "{genre}"),')
    abi += ["}", ""]
    enums = [f'"""Énumérations. {AVIS}"""', "", "from enum import IntEnum", "", f"__all__ = {[*ENUMERATIONS]!r}".replace("'", '"')]
    for nom, (_, role) in ENUMERATIONS.items():
        enums += ["", "", f"class {nom}(IntEnum):", f'    """{role}"""', ""]
        for court, _, valeur, doc in e.membres(nom):
            enums += [f"    #: {doc}"] * bool(doc) + [f"    {court} = {valeur}"]
    enums.append("")
    base = "bindings/python/src/nativeui/"
    return {base + "_abi.py": "\n".join(abi), base + "_enums.py": "\n".join(enums)}


LANGAGES = [python]


def main(args: list) -> int:
    if args not in ([], ["--verifier"]):
        print(__doc__, file=sys.stderr)
        return 2
    entete, perimes = lire(), []
    for langage in LANGAGES:
        for chemin, texte in langage(entete).items():
            f = RACINE / chemin
            if args:
                if not f.exists() or f.read_text(encoding="utf-8") != texte:
                    perimes.append(chemin)
            else:
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_text(texte, encoding="utf-8", newline="\n")
    for p in perimes:
        print(f"{p} n'est plus à jour : lancer tools/liaisons.py", file=sys.stderr)
    if args and not perimes:
        print("Liaisons à jour.")
    return 1 if perimes else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

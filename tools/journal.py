#!/usr/bin/env python3
"""Le journal des changements, lu et tenu à jour par la machine.

    tools/journal.py verifier                       # forme du journal, pour la CI
    tools/journal.py notes 1.0.0-rc.4               # la section, prête pour une release
    tools/journal.py publier 1.1.0 --date 2027-01-15

`publier` donne à « Non publié » le numéro et la date de la version, rouvre une section
vide et met ce numéro dans les guides qui le citent. Rien ne change si la version a déjà sa
section. Le dossier courant n'a pas d'importance.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
JOURNAL, MIGRATION = RACINE / "CHANGELOG.md", RACINE / "docs/guides/migration.md"
STABILITE = RACINE / "docs/architecture/stabilite-api.md"
DEPOT = "https://github.com/IbraxTheKing/nativeui"
ATTENTE = "Non publié"
PARTIES = ["Rupture", "Ajouté", "Modifié", "Déprécié", "Retiré", "Corrigé", "Sécurité"]
TITRE = re.compile(r"^## (?:Non publié|(?P<v>\d+\.\d+\.\d+(?:-[\w.]+)?) \((?P<d>\d{4}-\d\d-\d\d)\))$")


class Erreur(Exception):
    pass


def sections(texte: str) -> tuple[str, dict[str, tuple[str, str]]]:
    """Le début du journal, puis chaque version : son titre et son texte."""
    debut, *reste = re.split(r"^(?=## )", texte, flags=re.M)
    s = {}
    for bloc in reste:
        titre, _, corps = bloc.partition("\n")
        m = TITRE.match(titre)
        if not m:
            raise Erreur(f"titre « {titre} » : écrire « ## {ATTENTE} » ou « ## 1.2.3 (2027-01-31) »")
        nom = m["v"] or ATTENTE
        if nom in s:
            raise Erreur(f"{nom} : deux sections")
        s[nom] = (titre, corps.strip("\n"))
    return debut, s


def rang(v: str) -> tuple:
    """Ordre des versions : 1.0.0-rc.2 < 1.0.0-rc.10 < 1.0.0."""
    n, _, essai = v.partition("-")
    return (*map(int, n.split(".")), not essai, [(not p.isdigit(), int(p) if p.isdigit() else 0, p) for p in essai.split(".")])


def verifier(texte: str) -> None:
    _, s = sections(texte)
    noms = list(s)
    if noms[:1] != [ATTENTE]:
        raise Erreur(f"la première section doit être « ## {ATTENTE} »")
    if noms[1:] != sorted(noms[1:], key=rang, reverse=True):
        raise Erreur("les versions ne vont pas de la plus récente à la plus ancienne")
    for nom, (_, corps) in s.items():
        parties = re.findall(r"^### (.+)$", corps, re.M)
        if inconnues := [p for p in parties if p not in PARTIES]:
            raise Erreur(f"{nom} : partie « {inconnues[0]} » inconnue ; prendre {', '.join(PARTIES)}")
        if parties != sorted(set(parties), key=PARTIES.index):
            raise Erreur(f"{nom} : une seule fois chaque partie, dans l'ordre {', '.join(PARTIES)}")


def existe(revision: str, chemin: str) -> bool:
    return subprocess.run(["git", "cat-file", "-e", f"{revision}:{chemin}"], cwd=RACINE, capture_output=True).returncode == 0


def notes(texte: str, version: str, etiquette: str) -> str:
    """Le texte d'une version, liens du dépôt rendus complets."""
    s = sections(texte)[1]
    if version not in s:
        raise Erreur(f"{version} n'est pas au journal")

    def lien(m: re.Match) -> str:
        if re.match(r"[a-z]+:|#", m[2]):
            return m[0]
        # Un document écrit après la version se lit sur main.
        r = etiquette if existe(etiquette, m[2].partition("#")[0]) else "main"
        return f"{m[1]}({DEPOT}/blob/{r}/{m[2]})"

    corps = re.sub(r"(\[(?:[^\[\]]|\[[^\]]*\])*\])\(([^)\s]+)\)", lien, s[version][1])
    # GitHub garde les retours à la ligne d'une release : une phrase tient sur une ligne.
    return re.sub(r"(?<=[^\n|])\n[ ]*(?=[^\s\-#|`*]|`[^`]|\*\*)", " ", corps)


def sans(corps: str, deja: str) -> str:
    """`corps` sans les points que `deja` contient."""
    def points(t: str) -> list[str]:
        return re.split(r"\n+(?=- |#|\S)", "\n" + t.strip("\n"))
    # Un point occupe plusieurs lignes, en retrait : seul un début de ligne en ouvre un autre.
    vus = {p.strip() for p in points(deja) if not p.lstrip().startswith("#")}
    garde: list[str] = []
    for p in points(corps):
        p = p.strip("\n")
        if p and p.strip() not in vus:
            niveau = len(p) - len(p.lstrip("#"))
            while niveau and garde and garde[-1].startswith("#") and len(garde[-1]) - len(garde[-1].lstrip("#")) >= niveau:
                garde.pop()
            garde.append(p)
    while garde and garde[-1].startswith("#"):
        garde.pop()
    r = ""
    for p in garde:
        r += ("\n" if p.startswith("#") or r.rstrip("\n").rpartition("\n")[2].startswith("#") else "") + p + "\n"
    return r.strip("\n")


def publier(version: str, date: str, etiquette: str | None) -> bool:
    texte = JOURNAL.read_text(encoding="utf-8")
    debut, s = sections(texte)
    if version in s:
        print(f"{version} est déjà au journal", file=sys.stderr)
        return False
    contenu, attente = s[ATTENTE][1], ""
    if etiquette:
        # Ce que main a reçu depuis l'étiquette n'est pas dans cette version.
        r = subprocess.run(["git", "show", f"{etiquette}:CHANGELOG.md"], capture_output=True, encoding="utf-8", cwd=RACINE)
        if r.returncode:
            raise Erreur(f"{etiquette} : {r.stderr.strip()}")
        publie = sections(r.stdout)[1].get(ATTENTE, ("", ""))[1]
        if publie != contenu:
            contenu, attente = publie, sans(contenu, publie)
    if not contenu.strip():
        contenu = f"Les changements sont dans la [release]({DEPOT}/releases/tag/{etiquette or version})."
    # Un correctif d'une ancienne série se range à sa place, pas en tête.
    ordre = [ATTENTE, *sorted([version, *(n for n in s if n != ATTENTE)], key=rang, reverse=True)]
    s[ATTENTE] = (f"## {ATTENTE}", attente)
    s[version] = (f"## {version} ({date})", contenu)
    nouveau = debut + "\n".join(f"{s[n][0]}\n" + (f"\n{s[n][1]}\n" if s[n][1] else "") for n in ordre)
    verifier(nouveau)
    JOURNAL.write_text(nouveau, encoding="utf-8", newline="\n")

    m = MIGRATION.read_text(encoding="utf-8")
    m = re.sub(r"^(## De \S+ à) la suivante$", rf"\1 {version}", m, flags=re.M)
    m = re.sub(r'(nativeui\.git"|nativeui", tag = )"[^"]+"', rf'\1"{etiquette or version}"', m)
    MIGRATION.write_text(m, encoding="utf-8", newline="\n")
    st = re.sub(r'"=1\.0\.0-[\w.]+"', f'"={version}"', STABILITE.read_text(encoding="utf-8"))
    STABILITE.write_text(st, encoding="utf-8", newline="\n")
    return True


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    c = a.add_subparsers(dest="commande", required=True)
    c.add_parser("verifier")
    n = c.add_parser("notes")
    n.add_argument("version")
    p = c.add_parser("publier")
    p.add_argument("version")
    p.add_argument("--date", required=True)
    for x in (n, p):
        x.add_argument("--etiquette", help="étiquette git de la version, si elle existe")
    o = a.parse_args()
    try:
        if o.commande == "verifier":
            verifier(JOURNAL.read_text(encoding="utf-8"))
        elif o.commande == "notes":
            print(notes(JOURNAL.read_text(encoding="utf-8"), o.version, o.etiquette or o.version))
        else:
            publier(o.version, o.date, o.etiquette)
    except Erreur as e:
        print(f"erreur : CHANGELOG.md : {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

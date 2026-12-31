#!/usr/bin/env python3
"""Fabrique le wiki GitHub depuis la documentation et les sources du dépôt.

    tools/wiki/generer.py --rustdoc           relit d'abord l'API Rust (une à trois minutes)
    tools/wiki/generer.py --sortie /tmp/wiki  écrit les pages ailleurs que dans target/wiki

Rien ne s'écrit à la main dans le wiki : chaque publication remplace ses pages. Le plan
est dans docs/wiki/sommaire.toml. Demande Python 3.12 et, pour `--rustdoc`, GTK 4,
libadwaita et les cibles de CIBLES. Lancé par .github/workflows/wiki.yml.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import autres
from commun import DEPOT, RACINE, Erreur, Wiki, adresse, ancre, cellule, puce
from rust import CRATES, GENRES, NATIFS, Rust, genre

DOC = RACINE / "docs/wiki"
SYNTAXES = {"c": "c", "cpp": "cpp", "python": "python", "java": "java", "kotlin": "kotlin", "csharp": "csharp", "swift": "swift"}
ETIQUETTES = {"cpp": "C++", "python": "Python", "java": "Java, Kotlin", "csharp": "C#", "swift": "Swift"}

# Classes de la page « Application et fenêtres », quel que soit leur nom dans le langage.
APPLICATION = {
    "Application", "HeadlessApplication", "Window", "Dialog", "Dialogs", "Dialogs.Answer", "DialogButton", "MessageButton", "FileFilter", "FileDialogOptions",
    "Popover", "Menu", "Timer", "UiTimer", "UITimer", "Connection", "ScopedConnection", "Object", "NativeObject", "Fonctions générales", "Essais sans affichage",
    "nativeui.aio", "nativeui.testing",
}


def rustdoc() -> None:
    """Écrit le JSON de rustdoc, réservé aux versions d'essai de Rust sans cette variable."""
    env = {**os.environ, "RUSTC_BOOTSTRAP": "1"}
    suite = ["--lib", "--", "-Z", "unstable-options", "--output-format", "json"]
    for c in CRATES:
        subprocess.run(["cargo", "rustdoc", "-q", "-p", c.replace("_", "-"), *suite], check=True, env=env, cwd=RACINE)
    for cible in NATIFS:
        subprocess.run(["cargo", "rustdoc", "-q", "-p", "nativeui", "--target", cible, *suite], check=True, env=env, cwd=RACINE)


def groupe(k: autres.Classe) -> str:
    if k.nom.removeprefix("Nui") in APPLICATION:
        return "application"
    if k.genre in ("Énumération", "Structure", "Exception", "Type", "Rappel") or k.nom in ("Constantes", "Error", "NativeUIError", "Color", "Rect", "Size", "Date", "ListItem", "Margins", "PointerEvent") or k.nom.endswith("Exception"):
        return "valeurs"
    return "widgets"


# ── Vues ────────────────────────────────────────────────────────────────


def _propriete(p: dict, registre: dict) -> str:
    t = {"text": "texte", "bool": "`true` ou `false`", "integer": "entier", "number": "nombre", "icon": "icône", "color": "couleur", "sides": "1 à 4 nombres",
         "name": "nom", "names": "noms", "style": "déclarations"}.get(p["type"], p["type"])
    if p["type"] == "enum":
        t = ", ".join(f"`{v if isinstance(v, str) else v.get('name', v.get('value'))}`" for v in p["values"])
    if "min" in p or "max" in p:
        t += f" ({'≥ ' + str(p['min']) if 'max' not in p else '≤ ' + str(p['max']) if 'min' not in p else str(p['min']) + ' à ' + str(p['max'])})"
    d = p["description"]
    if p.get("appliesTo"):
        d += " Sur : " + ", ".join(f"`{x}`" for x in p["appliesTo"]) + "."
    if p.get("platforms"):
        d += " Seulement : " + ", ".join(p["platforms"]) + "."
    if p.get("bindable"):
        d += " Se lie avec `bind:" + p["name"] + "`."
    return f"| `{p['name']}` | {cellule(t)} | {'`' + str(p['default']) + '`' if p.get('default') not in (None, '') else ''} | {cellule(d)} |"


ENTETE = ["| Attribut | Valeur | Par défaut | Rôle |", "|---|---|---|---|"]


def elements(registre: dict, wiki: Wiki) -> str:
    r = [
        f"Ce que chaque élément d'une vue `.nuiv` accepte. La syntaxe, les liaisons et les évènements sont expliqués dans [Vues et styles]({adresse('Vues-et-styles')}).",
        "", "## Attributs communs", "", "Tous les éléments les acceptent.", "", *ENTETE, *(_propriete(p, registre) for p in registre["commonProperties"]), "",
    ]
    for cat in registre["categories"]:
        ici = [c for c in registre["components"] if c["category"] == cat["id"]]
        if not ici:
            continue
        r += [f"## {cat['title']}", ""]
        for c in ici:
            enfants = {"none": "Pas d'enfant.", "one": "Un seul enfant.", "many": "Plusieurs enfants.", "text": "Contient du texte."}.get(c.get("children", "none"), "")
            r += [f"### `<{c['name']}>`", "", f"{c['description']} {enfants}".strip(), ""]
            if c.get("template"):
                r += ["```xml", c["template"], "```", ""]
            if c.get("properties"):
                r += [*ENTETE, *(_propriete(p, registre) for p in c["properties"]), ""]
            if c.get("events"):
                r += ["Évènements : " + ", ".join(f"`on:{e['name']}`" + (f" ({e['description'].rstrip('.')})" if e.get("description") else "") for e in c["events"]) + ".", ""]
    return "\n".join(r)


def styles(registre: dict, wiki: Wiki) -> str:
    r = [
        f"Les propriétés d'une feuille `.nuis`, d'un attribut `style` ou de `set_inline_style`. Sélecteurs, blocs `@platform` et variables : [Vues et styles]({adresse('Vues-et-styles')}).", "",
    ]
    for g in registre["groups"]:
        ici = [p for p in registre["styleProperties"] if p["group"] == g["id"]]
        if ici:
            r += [f"## {g['title']}", "", *[l.replace("Attribut", "Propriété") for l in ENTETE], *(_propriete(p, registre).replace(" Se lie avec", " Se lie, dans une vue, avec") for p in ici), ""]
    return "\n".join(r)


# ── Pages générales ─────────────────────────────────────────────────────


def index(r: Rust) -> str:
    lettres: dict[str, list[str]] = {}
    for e in sorted(r.elements, key=lambda e: (e.titre.lower(), e.cle)):
        premier = re.split(r"(?<=[.;:])\s", re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", r.doc(e.item, e)).split("\n\n")[0].replace("\n", " "))[0]
        l = e.nom[0].upper()
        lettres.setdefault(l, []).append(f"| [`{e.titre}`]({r.lien(e)}) | {GENRES[genre(e.item)]} | {cellule(premier.rstrip(' :;'))} |")
    t = [f"Les {len(r.elements)} noms publics des crates de NativeUI. Les méthodes sont sur la page de leur type.", ""]
    for l in sorted(lettres):
        t += [f"## {l}", "", "| Nom | Sorte | Rôle |", "|---|---|---|", *lettres[l], ""]
    return "\n".join(t)


def references(sections: list[dict]) -> str:
    """Les pages de référence de chaque langage, pour l'accueil."""
    def lien(p: dict, texte: str) -> str:
        return f"[{texte}]({adresse(p['nom'])})"
    r = ["| Langage | Référence |", "|---|---|"]
    for s in sections:
        ici = [p for p in s["pages"] if "langage" in p]
        if ici:
            r.append(f"| {s['titre']} | " + " · ".join(lien(p, p.get("titre", p["nom"])) for p in ici) + " |")
    rust = [p for s in sections for p in s["pages"] if "rust" in p]
    r.insert(2, f"| Rust | {len(rust)} pages, ci-dessous, et l'{lien(next(p for s in sections for p in s['pages'] if p.get('genere') == 'index'), 'index alphabétique')} |")
    ponts = [p for s in sections for p in s["pages"] if p.get("genere") in ("correspondance", "elements", "styles")]
    return "\n".join([*r, "| D'un langage à l'autre, vues et styles | " + " · ".join(lien(p, p.get("titre", p["nom"])) for p in ponts) + " |"])


def lateral(sections: list[dict]) -> str:
    r = [f"**[NativeUI]({adresse('Home')})**", ""]
    for s in sections:
        r += [f"<details{' open' if s.get('ouverte') else ''}><summary><b>{s['titre']}</b></summary>", ""]
        r += [f"- [{p.get('titre', p['nom'])}]({adresse(p['nom'])})" for p in s["pages"]]
        r += ["", "</details>", ""]
    return "\n".join(r)


def git(*args: str) -> str:
    return subprocess.run(["git", *args], capture_output=True, text=True, cwd=RACINE).stdout.strip()


def construire(sortie: Path) -> None:
    plan = tomllib.loads((DOC / "sommaire.toml").read_text(encoding="utf-8"))
    pages = [p for s in plan["section"] for p in s["pages"]]
    wiki = Wiki()
    wiki.sources = {RACINE / p["source"]: p["nom"] for p in pages if "source" in p} | {DOC / "accueil.md": "Home", RACINE / "README.md": "Home"}
    connus = {str(f.relative_to(RACINE)) for f in wiki.sources} | set(plan["hors_wiki"])
    oublies = [str(f.relative_to(RACINE)) for f in sorted((RACINE / "docs").rglob("*.md")) if DOC not in f.parents and str(f.relative_to(RACINE)) not in connus]
    if oublies:
        raise Erreur("docs/wiki/sommaire.toml : documents sans page, à placer ou à ranger dans hors_wiki :\n  " + "\n  ".join(oublies))

    version = git("describe", "--tags", "--abbrev=0")
    if not version:
        raise Erreur("aucune étiquette de version : cloner avec l'historique (git fetch --tags --unshallow)")

    # Rust : chaque élément reçoit d'abord sa place, puis les pages s'écrivent.
    r = Rust(RACINE / "target")
    r.documents = {p["source"]: (p["nom"], p.get("titre", p["nom"])) for p in pages if "source" in p}
    contenus = r.repartir([{"page": p["nom"], "elements": p["rust"]} for p in pages if "rust" in p])
    intros = {}
    for p in pages:
        if "rust" in p:
            f = DOC / "rust" / f"{p['nom'].removeprefix('Rust-').lower()}.md"
            if not f.exists():
                raise Erreur(f"{f.relative_to(RACINE)} manque : présenter la page « {p['nom']} », avec un exemple")
            wiki.sources[f] = p["nom"]
            intros[p["nom"]] = f
    for nom, f in intros.items():
        # Les exemples sont compilés par rustdoc : les lignes cachées et les options restent ici.
        texte = f.read_text(encoding="utf-8").replace("{version}", version)
        texte = re.sub(r"^```rust[^\n]*$", "```rust", texte, flags=re.M)
        texte = re.sub(r"(?ms)^```rust\n.*?^```", lambda m: "\n".join(l for l in m[0].splitlines() if not re.match(r"#( |$)", l)), texte)
        intros[nom] = wiki.importer(texte, f)
        r.ancrer(nom, contenus[nom], intros[nom] + "\n## Sur cette page\n")
    # Un nom de l'API entre accents graves dans une présentation mène à sa fiche.
    for p in pages:
        if "rust" in p:
            ici = contenus[p["nom"]]
            plan_page = ["## Sur cette page", "", " · ".join(f"[`{e.titre}`](#{e.ancre})" for e in ici), ""] if len(ici) > 1 else ["## Sur cette page", ""]
            wiki.ajouter(p["nom"], "\n".join([intros[p["nom"]], "", *plan_page, *(r.fiche(e) for e in ici)]))

    c = autres.C()
    java = autres.completer(autres.java(c))
    langages = {"c": c.classes(), "cpp": autres.cpp(c), "python": autres.python(c), "java": java, "csharp": autres.csharp(c), "swift": autres.swift(c), "kotlin": autres.kotlin(c, java)}
    for l in langages.values():
        autres.completer(l)
    noms = {l: {} for l in langages}
    for p in pages:
        if "langage" in p:
            noms[p["langage"]] |= {k.nom: p["nom"] for k in langages[p["langage"]] if p["groupe"] in ("tout", groupe(k))}

    registre = json.loads((RACINE / "crates/nativeui-tooling/src/components.json").read_text(encoding="utf-8"))
    for p in pages:
        if "source" in p:
            f = RACINE / p["source"]
            wiki.ajouter(p["nom"], wiki.importer(f.read_text(encoding="utf-8"), f))
        elif "langage" in p:
            classes = [k for k in langages[p["langage"]] if noms[p["langage"]].get(k.nom) == p["nom"]]
            liste = " · ".join(f"[{'`' + k.nom + '`' if k.genre else k.nom}](#{ancre(k.nom)})" for k in classes)
            guide = next(x["nom"] for s in plan["section"] for x in s["pages"] if x.get("source") == f"docs/ffi/{p['langage']}.md")
            wiki.ajouter(p["nom"], f"Installer, commencer, exemples : [guide]({adresse(guide)}).\n\n{liste}\n\n" + autres.page(p["langage"], classes, noms[p["langage"]], SYNTAXES[p["langage"]]))
        elif p.get("genere") == "correspondance":
            texte = "\n".join([
                "Le même objet et la même action, dans chaque langage. Les noms suivent les usages de chacun ; le comportement est celui de la fonction C, qui les relie tous.",
                "", "« — » : pas d'équivalent direct ; le langage le fait autrement, ou n'en a pas besoin. En Kotlin, une paire `getX`, `setX` de Java s'écrit `x`.", "",
            ])
            wiki.ajouter(p["nom"], texte + autres.correspondance(c, {l: langages[l] for l in ETIQUETTES}, ETIQUETTES))
        elif p.get("genere") == "elements":
            wiki.ajouter(p["nom"], elements(registre, wiki))
        elif p.get("genere") == "styles":
            wiki.ajouter(p["nom"], styles(registre, wiki))
        elif p.get("genere") == "index":
            wiki.ajouter(p["nom"], index(r))

    accueil = DOC / "accueil.md"
    wiki.ajouter("Home", wiki.importer(accueil.read_text(encoding="utf-8").replace("{langages}", references(plan["section"])), accueil))
    wiki.ajouter("_Sidebar", lateral(plan["section"]))
    commit = git("rev-parse", "--short", "HEAD")
    wiki.ajouter("_Footer", f"Wiki fabriqué depuis [`{commit}`]({DEPOT}/commit/{commit}), après la version [{version}]({DEPOT}/releases/tag/{version}). "
                 f"Une page se corrige dans le dépôt, pas ici : [`docs/`]({DEPOT}/tree/main/docs) ou le commentaire du code.")

    if fautes := wiki.verifier():
        raise Erreur("liens du wiki :\n  " + "\n  ".join(fautes))
    shutil.rmtree(sortie, ignore_errors=True)
    sortie.mkdir(parents=True)
    for nom, texte in wiki.pages.items():
        (sortie / f"{nom}.md").write_text(texte, encoding="utf-8", newline="\n")
    print(f"{len(wiki.pages)} pages, {sum(map(len, wiki.pages.values())) // 1000} ko, dans {sortie}")


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--rustdoc", action="store_true", help="relire l'API Rust avant d'écrire")
    a.add_argument("--sortie", type=Path, default=RACINE / "target/wiki")
    o = a.parse_args()
    try:
        if o.rustdoc:
            rustdoc()
        construire(o.sortie)
    except Erreur as e:
        print(f"erreur : {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Ce que partagent les parties du générateur : pages, ancres, liens."""

import re
import unicodedata
from pathlib import Path
from urllib.parse import quote, unquote

RACINE = Path(__file__).resolve().parents[2]
DEPOT = "https://github.com/IbraxTheKing/nativeui"
WIKI = f"{DEPOT}/wiki"

BLOC = re.compile(r"^(?P<b>[ \t]*(```|~~~))[^\n]*\n.*?^(?P=b)[ \t]*$", re.M | re.S)


class Erreur(Exception):
    """Un défaut de la documentation : le message dit quoi corriger."""


def ancre(titre: str) -> str:
    """L'ancre que GitHub donne à un titre."""
    t = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", titre).replace("`", "").strip().lower()
    return "".join("-" if c == " " else c for c in t if c in " -_" or unicodedata.category(c)[0] in "LNM")


def adresse(page: str, ancre_: str = "") -> str:
    """Adresse complète : sur l'accueil d'un wiki, un lien relatif sort du wiki."""
    return f"{WIKI}/{quote(page)}" + (f"#{quote(ancre_)}" if ancre_ else "")


def hors_blocs(texte: str, f) -> str:
    """Applique `f` au texte, sans toucher aux blocs de code."""
    r, fin = [], 0
    for m in BLOC.finditer(texte):
        r += [f(texte[fin : m.start()]), m[0]]
        fin = m.end()
    return "".join([*r, f(texte[fin:])])


def titres(texte: str) -> list[str]:
    """Ancres d'une page, dans l'ordre ; GitHub numérote celles qui se répètent."""
    vues: dict[str, int] = {}
    r = []
    for m in re.finditer(r"^#{1,6} +(.+?) *$", BLOC.sub("", texte), re.M):
        a = ancre(m[1])
        n = vues.get(a, 0)
        vues[a] = n + 1
        r.append(f"{a}-{n}" if n else a)
    return r


def cellule(texte: str) -> str:
    """Un texte dans une case de tableau."""
    return re.sub(r"\s*\n\s*", " ", texte.strip()).replace("|", "\\|")


def puce(tete: str, doc: str) -> str:
    """Un élément de liste : la première phrase à côté du code, la suite en retrait."""
    premier, _, suite = doc.strip().partition("\n\n")
    ligne = f"- {tete}" + (f"  \n  {re.sub(r'\s*\n\s*', ' ', premier)}" if premier and not premier.startswith("```") else "")
    if premier.startswith("```"):
        suite = doc.strip()
    if suite:
        ligne += "\n\n" + "\n".join(f"  {l}" if l else "" for l in suite.splitlines()) + "\n"
    return ligne


class Wiki:
    """Les pages, par nom de fichier sans extension."""

    def __init__(self) -> None:
        self.pages: dict[str, str] = {}
        # Fichier du dépôt → page.
        self.sources: dict[Path, str] = {}

    def ajouter(self, nom: str, texte: str) -> None:
        if nom in self.pages:
            raise Erreur(f"deux pages s'appellent « {nom} »")
        if re.search(r'[\\/:*?"<>|]', nom):
            raise Erreur(f"« {nom} » n'est pas un nom de fichier partout")
        self.pages[nom] = re.sub(r"\n{3,}", "\n\n", texte).strip() + "\n"

    def importer(self, texte: str, source: Path) -> str:
        """Texte d'un document du dépôt, liens adaptés au wiki, sans son titre."""
        texte = re.sub(r"\A\s*# [^\n]*\n", "", texte)

        def lien(m: re.Match) -> str:
            cible = m[2]
            if re.match(r"[a-z]+:|#", cible):
                return m[0]
            chemin, _, a = cible.partition("#")
            fichier = (source.parent / unquote(chemin)).resolve()
            if not fichier.exists():
                raise Erreur(f"{source.relative_to(RACINE)} : lien vers {cible}, qui n'existe pas")
            if fichier in self.sources:
                return f"{m[1]}({adresse(self.sources[fichier], unquote(a))})"
            vers = quote(str(fichier.relative_to(RACINE)))
            if m[1].startswith("!"):
                return f"{m[1]}({DEPOT.replace('github.com', 'raw.githubusercontent.com')}/main/{vers})"
            return f"{m[1]}({DEPOT}/{'tree' if fichier.is_dir() else 'blob'}/main/{vers}{'#' + a if a else ''})"

        return hors_blocs(texte, lambda t: re.sub(r"(!?\[(?:[^\[\]]|\[[^\]]*\])*\])\(([^)\s]+)\)", lien, t))

    def verifier(self) -> list[str]:
        """Liens internes sans page ou sans titre."""
        ancres = {n: set(titres(t)) for n, t in self.pages.items()}
        fautes = []
        for nom, texte in self.pages.items():
            ici = BLOC.sub("", texte)
            liens = [(unquote(p), unquote(a)) for p, a in re.findall(re.escape(WIKI) + r"/([^)#\s\"]+)(?:#([^)\s\"]+))?", ici)]
            liens += [(nom, unquote(a)) for a in re.findall(r"\]\(#([^)]+)\)", ici)]
            for page, a in liens:
                if page not in self.pages:
                    fautes.append(f"{nom} : la page « {page} » n'existe pas")
                elif a and a not in ancres[page]:
                    fautes.append(f"{nom} : « {page} » n'a pas de titre #{a}")
        return sorted(set(fautes))

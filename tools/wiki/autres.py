"""Référence de l'API en C, C++, Python, Java, Kotlin, C# et Swift, depuis leurs sources.

Un membre sans commentaire prend celui de la fonction C qu'il appelle.
"""

import ast
import re
from collections import OrderedDict
from dataclasses import dataclass, field

from commun import RACINE, Erreur, adresse, ancre, cellule, puce


@dataclass
class Membre:
    signature: str
    doc: str = ""
    genre: str = "Méthodes"  # Créer, Propriétés, Méthodes, Événements, ou Valeurs
    nom: str = ""
    c: list = field(default_factory=list)  # fonctions C appelées


@dataclass
class Classe:
    nom: str
    doc: str = ""
    base: str = ""
    membres: list = field(default_factory=list)
    genre: str = "Classe"
    declaration: str = ""


def lire(chemin: str) -> str:
    return (RACINE / chemin).read_text(encoding="utf-8")


def simple(nom: str) -> str:
    """`nui_label_set_text`, `LabelSetText` et `labelSetText` : le même nom."""
    return nom.removeprefix("nui_").replace("_", "").lower()


def sans_c(texte: str) -> str:
    """Un commentaire de l'en-tête, sans les règles propres au C (libérer, NULL, constantes)."""
    r = []
    for phrase in re.split(r"(?<=[.!?])\s+", " ".join(texte.split())):
        parties = re.split(r"( ; | : |, )", phrase)
        garde = []
        for i in range(0, len(parties), 2):
            if re.search(r"nui_\w|NUI_\w|NULL|user_data|callback|struct_size", parties[i]):
                break
            garde += parties[max(i - 1, 0) : i + 1]
        t = "".join(garde).strip()
        if t:
            r.append(t if t[-1] in ".!?" else t + ".")
    return " ".join(r)


# Ce que disent d'eux-mêmes les champs des petites structures.
CHAMPS = {
    "x": "Position horizontale.", "y": "Position verticale.", "width": "Largeur.", "height": "Hauteur.",
    "button": "Bouton concerné.", "clicks": "2 pour un double-clic.", "title": "Titre.", "subtitle": "Seconde ligne, plus discrète.",
    "icon": "Nom commun d'une icône, comme « folder ».", "year": "Année.", "month": "Mois, de 1 à 12.", "day": "Jour, de 1 à 31.",
    "label": "Texte du bouton.", "role": "Rôle du bouton.", "name": "Nom affiché : « Images ».", "extensions": "Extensions sans point, séparées par `;` : « png;jpg ».",
    "directory": "Dossier ouvert au départ.", "file_name": "Nom proposé pour enregistrer.", "filters": "Types de fichiers proposés.",
    "code": "Le `NuiStatus` de l'interface C.", "canvas": "La surface.",
}


def completer(classes: list) -> list:
    """Dernier recours pour un membre sans commentaire ; une erreur s'il n'y en a pas."""
    manque = []
    for k in classes:
        for m in k.membres:
            if m.doc or m.genre == "Créer" or k.nom == "Constructeurs à bloc":
                continue
            if re.match(r"Nui\w+ \*", m.signature):
                m.doc = "Le handle C, pour ce que cette interface ne couvre pas."
            elif m.genre in ("Champs", "Propriétés") and m.nom in CHAMPS:
                m.doc = CHAMPS[m.nom]
            else:
                m.doc = next((x.doc for x in k.membres if x.nom == m.nom and x.doc), "")
            if not m.doc:
                manque.append(f"{k.nom} : {m.signature}")
    if manque:
        raise Erreur("sans commentaire, ni dans la source ni dans nativeui.h :\n  " + "\n  ".join(manque))
    return classes


# ── C ───────────────────────────────────────────────────────────────────


class C:
    def __init__(self) -> None:
        source = lire("crates/nativeui-ffi/include/nativeui.h")
        source = re.sub(r"^#(if|endif|ifndef|ifdef|include|else)[^\n]*$|^extern \"C\" \{$|^\}[^\n]*__cplusplus[^\n]*$", "", source, flags=re.M)
        com = r"((?:^//[^\n]*\n)+)"

        def doc(t: str) -> str:
            return "\n".join(l.removeprefix("//").removeprefix(" ") for l in t.splitlines()).strip()

        self.types = OrderedDict((n, doc(t)) for t, n in re.findall(com + r"^typedef struct (\w+) \1?\w*;$", source, re.M))
        self.constantes = OrderedDict((n, (v, doc(t))) for t, n, v in re.findall(com + r"^#define (NUI_\w+) (\S+)$", source, re.M))
        self.structures = [(n, doc(t), c) for t, c, n in re.findall(com + r"^typedef struct \{\n(.*?)^\} (\w+);", source, re.M | re.S)]
        self.rappels = [(n, doc(t), " ".join(s.split())) for t, s, n in re.findall(com + r"^(typedef [^;{]*?\(\*(\w+)\)\([^;]*\);)", source, re.M)]
        self.alias = [(n, doc(t), a) for t, a, n in re.findall(com + r"^typedef (\w+) (\w+);$", source, re.M)]
        self.fonctions = OrderedDict()
        for t, sig in re.findall(com + r"^((?!typedef|#)[^;/{]*?\bnui_\w+\([^;]*\);)", source, re.M):
            self.fonctions[re.search(r"\b(nui_\w+)\(", sig)[1]] = (" ".join(sig.split()), doc(t))
        declarees = set(re.findall(r"\b(nui_\w+)\([^;]*\);", re.sub(r"//[^\n]*", "", source)))
        if manque := declarees - set(self.fonctions):
            raise Erreur(f"nativeui.h : fonctions sans commentaire, ou mal lues : {', '.join(sorted(manque))}")
        self.par_simple = {simple(n): n for n in self.fonctions}
        self.valeurs = {simple(n.removeprefix("NUI_")): t for n, (_, t) in self.constantes.items()}

    def nom_c(self, nom: str) -> str | None:
        return self.par_simple.get(simple(nom))

    def doc(self, noms: list) -> str:
        """Le commentaire de la fonction C, si elle seule est appelée."""
        noms = [n for n in noms if n in self.fonctions]
        # Un accesseur appelle parfois celle qui lit et celle qui écrit : la première suffit.
        if not noms:
            return ""
        return sans_c(self.fonctions[noms[0]][1])

    def evenement(self, texte: str) -> str:
        """Le commentaire de l'événement auquel ce code s'abonne."""
        m = re.search(r"(?:EVENT_|Event)([A-Z]\w+)", texte)
        t = self.valeurs.get(simple("EVENT_" + m[1]), "") if m else ""
        # Entre parenthèses, l'en-tête dit qui l'émet et quel champ le porte.
        return re.sub(r"\s*\([^()]*\)", "", " ".join(t.split()))

    def classe(self, nom: str) -> str:
        """Le commentaire du type C de même nom."""
        return next((d for n, d in [*self.types.items(), *((n, d) for n, d, _ in self.structures)] if n == "Nui" + nom), "")

    def champ(self, classe: str, nom: str) -> str:
        for n, _, corps in self.structures:
            if n == "Nui" + classe and (m := re.search(r"((?:^ *//[^\n]*\n)+) *\w+ \**" + nom.lower() + ";", corps, re.M)):
                return " ".join(l.strip(" /") for l in m[1].splitlines())
        return ""

    def classes(self) -> list[Classe]:
        """Fonctions par objet : `nui_label_…` pour NuiLabel."""
        prefixes = {re.sub(r"(?<!^)(?=[A-Z])", "_", n.removeprefix("Nui")).lower(): n for n in self.types}
        r = OrderedDict((n, Classe(n, d, genre="Objet")) for n, d in self.types.items())
        libres = Classe("Fonctions générales", genre="")
        essais = Classe("Essais sans affichage", "Pour les tests, sans garantie de stabilité.", genre="")
        for nom, (sig, doc) in self.fonctions.items():
            court = nom.removeprefix("nui_")
            p = max((p for p in prefixes if court.startswith(p + "_")), key=len, default=None)
            c = essais if court.startswith("test_") else r[prefixes[p]] if p else libres
            genre = "Créer" if re.search(r"_create(_|$)", nom) else "Méthodes"
            c.membres.append(Membre(sig.rstrip(";"), doc, genre, nom, [nom]))
        for c in (libres, essais):
            if c.membres:
                r[c.nom] = c
        for nom, doc, corps in self.structures:
            m = []
            for t, d in re.findall(r"((?:^ *//[^\n]*\n)*)^ *([^/\n][^;]*);", corps, re.M):
                m.append(Membre(" ".join(d.split()), " ".join(l.strip(" /") for l in t.splitlines()), "Champs", d.split()[-1].strip("*")))
            r[nom] = Classe(nom, doc, membres=m, genre="Structure")
        for nom, doc, sig in self.rappels:
            r[nom] = Classe(nom, doc, genre="Rappel", declaration=sig)
        groupes = [
            ("NuiStatus", "NUI_OK|NUI_ERROR_"), ("NuiEventType", "NUI_EVENT_"), ("NuiAlign", "NUI_ALIGN_"), ("NuiOrientation", "NUI_HORIZONTAL|NUI_VERTICAL"),
            ("NuiTextStyle", "NUI_TEXT_"), ("NuiTone", "NUI_TONE_"), ("NuiButtonStyle", "NUI_BUTTON_"), ("NuiButtonRole", "NUI_ROLE_"),
            ("NuiDialogKind", "NUI_DIALOG_"), ("NuiFileDialogMode", "NUI_FILE_"), ("NuiColorScheme", "NUI_SCHEME_"), ("NuiMaterial", "NUI_MATERIAL_"),
            ("NuiAccessibleRole", "NUI_ACCESSIBLE_"), ("NuiPoliteness", "NUI_POLITE|NUI_ASSERTIVE"), ("NuiPlatform", "NUI_PLATFORM_"),
            ("NuiSupport", "NUI_SUPPORT_"), ("NuiCapability", "NUI_CAPABILITY_"), ("NuiLineEditKind", "NUI_LINE_EDIT_"), ("NuiChoiceKind", "NUI_CHOICE_"),
            ("NuiPointerButton", "NUI_POINTER_BUTTON_"),
        ]
        docs = {n: (d, a) for n, d, a in self.alias}
        restent = OrderedDict(self.constantes)
        for nom, motif in groupes:
            m = [Membre(f"{n} = {v.strip('()')}", d, "Valeurs", n) for n, (v, d) in self.constantes.items() if re.match(motif, n)]
            if not m or nom not in docs:
                raise Erreur(f"nativeui.h : l'énumération {nom} a changé, adapter tools/wiki/autres.py")
            for x in m:
                restent.pop(x.nom, None)
            r[nom] = Classe(nom, docs.pop(nom)[0], membres=m, genre="Énumération")
        for nom, (doc, a) in docs.items():
            r[nom] = Classe(nom, doc, genre="Type", declaration=f"typedef {a} {nom};")
        r["Constantes"] = Classe("Constantes", genre="", membres=[Membre(f"{n} = {v.strip('()')}", d, "Valeurs", n) for n, (v, d) in restent.items()])
        return list(r.values())


# ── Langages à accolades ────────────────────────────────────────────────


@dataclass
class Bloc:
    doc: str
    tete: str
    corps: str | None


def decouper(source: str) -> list[Bloc]:
    """Déclarations d'un corps de classe ou d'un fichier, avec leur commentaire."""
    r, i, n, doc = [], 0, len(source), ""

    def sauter(j: int) -> int:
        """Après la chaîne, le caractère ou le commentaire qui commence en j ; sinon j."""
        if source.startswith("//", j):
            f = source.find("\n", j)
            return n if f < 0 else f
        if source.startswith("/*", j):
            return source.index("*/", j) + 2
        if source[j] == '"' or source[j] == "'" and re.match(r"'(\\.[^']*|[^'\\])'", source[j : j + 12]):
            f = source[j]
            k = j + 1
            while source[k] != f:
                k += 2 if source[k] == "\\" else 1
            return k + 1
        return j

    while i < n:
        if source[i].isspace() or source[i] == ";":
            i += 1
        elif source.startswith("///", i):
            lignes = []
            while m := re.compile(r"[ \t]*///[ ]?([^\n]*)\n?").match(source, i):
                lignes.append(m[1])
                i = m.end()
            doc = "\n".join(lignes)
        elif source.startswith("/**", i):
            f = source.index("*/", i)
            doc = "\n".join(re.sub(r"^\s*\* ?", "", l) for l in source[i + 3 : f].splitlines()).strip()
            i = f + 2
        elif source.startswith(("//", "/*"), i):
            i, doc = sauter(i), ""
        elif source[i] == "#":
            while True:
                f = source.find("\n", i)
                f = n if f < 0 else f
                i = f + 1
                if source[f - 1] != "\\":
                    break
            doc = ""
        else:
            debut, creux, corps = i, 0, None
            while i < n:
                j = sauter(i)
                if j != i:
                    i = j
                    continue
                c = source[i]
                if c in "([":
                    creux += 1
                elif c in ")]":
                    creux -= 1
                elif c == ";" and creux == 0:
                    break
                elif c == "{" and creux == 0:
                    k, p = i + 1, 1
                    while p:
                        j = sauter(k)
                        if j != k:
                            k = j
                            continue
                        p += {"{": 1, "}": -1}.get(source[k], 0)
                        k += 1
                    corps = source[i + 1 : k - 1]
                    tete, i = source[debut:i], k
                    break
                i += 1
            else:
                tete = source[debut:i]
            if corps is None:
                tete = source[debut:i]
            r.append(Bloc(doc, " ".join(re.sub(r"//[^\n]*", "", tete).split()), corps))
            doc = ""
    return r


def appels(texte: str, c: C, motif: str) -> list[str]:
    """Fonctions C appelées, une fois chacune."""
    r = []
    for nom in re.findall(motif, texte):
        if (x := c.nom_c(nom)) and x not in r:
            r.append(x)
    return r


def cpp(c: C) -> list[Classe]:
    source = lire("bindings/cpp/include/nativeui.hpp")
    r: list[Classe] = []
    libres = Classe("Fonctions générales", "Dans l'espace de noms `nui`.", genre="")

    def corps(b: Bloc) -> None:
        tete = re.sub(r"^template <[^{]*?> (?=class |struct )", "", b.tete)
        if re.match(r"namespace (?!detail)", tete) and b.corps is not None:
            for x in decouper(b.corps):
                corps(x)
        elif m := re.match(r"enum class (\w+)", tete):
            membres = []
            for x in re.finditer(r"(\w+) = (NUI_\w+)", b.corps):
                membres.append(Membre(x[1], c.constantes[x[2]][1], "Valeurs", x[1]))
            r.append(Classe(m[1], b.doc, membres=membres, genre="Énumération"))
        elif (m := re.match(r"(?:class|struct) (\w+)(?: final)?(?: : (?:public )?([\w:]+))?", tete)) and b.corps is not None:
            k = Classe(m[1], b.doc or c.classe(m[1]), (m[2] or "").split("::")[-1], genre="Classe")
            texte = b.corps
            if tete.startswith("class"):
                parties = re.split(r"^(public|protected|private):$", texte, flags=re.M)
                texte = "".join(parties[i + 1] for i in range(1, len(parties), 2) if parties[i] == "public")
            for x in decouper(texte):
                if x.tete.startswith(("friend", "using", "public:")) or "= delete" in x.tete:
                    continue
                gabarit = re.match(r"template <class F> ", x.tete)
                sig = re.sub(r"^template <class F> |^explicit |^inline ", "", x.tete)
                # Ni la liste d'initialisation, ni la valeur d'un champ.
                sig = re.split(r"(?<=\)) : ", re.sub(r"\) (const )?noexcept", lambda m: ")" + (" const" if m[1] else ""), sig))[0]
                nom = (re.search(r"([~\w]+|operator\S+)\s*\(", sig) or re.search(r"(\w+)\s*(?:=|$)", sig))[1]
                if nom.startswith(("~", "operator")) or re.fullmatch(rf"{k.nom}\((?:const )?{k.nom} &&?\w*\)", sig):
                    continue
                champ = "(" not in sig
                genre = "Champs" if champ else "Créer" if nom == k.nom or sig.startswith("static") else "Événements" if gabarit and nom.startswith("on_") else "Méthodes"
                fc = appels(x.tete + (x.corps or ""), c, r"\bnui_\w+")
                if gabarit:
                    sig = sig.replace("F &&f", "fonction")
                k.membres.append(Membre(sig, x.doc or c.doc(fc) or c.evenement(x.corps or "") or c.champ(k.nom, nom), genre, nom, fc))
            r.append(k)
        elif m := re.match(r"(?:inline |template <class F> )+(.*?\b(\w+)\(.*)", tete):
            fc = appels(b.corps or "", c, r"\bnui_\w+")
            libres.membres.append(Membre(re.sub(r"F &&", "fonction ", m[1]), b.doc or c.doc(fc), "Fonctions", m[2], fc))
        elif m := re.match(r"using (\w+) = (.*)", tete):
            r.append(Classe(m[1], b.doc or c.classe(m[1]), genre="Type", declaration=tete))

    for b in decouper(source):
        corps(b)
    return [*r, libres]


def java(c: C) -> list[Classe]:
    r = []
    for f in sorted((RACINE / "bindings/jvm/java/src/main/java/ax/ibr/nativeui").glob("*.java")):
        for b in decouper(f.read_text(encoding="utf-8")):
            _java(b, r, c, "")
    return r


def _javadoc(t: str) -> str:
    t = re.sub(r"<pre>\{@code\n(.*?)\n?\}</pre>", lambda m: "\n\n```java\n" + m[1] + "\n```\n\n", t, flags=re.S)
    t = re.sub(r"\{@code (.*?)\}", r"`\1`", t)
    t = re.sub(r"\{@link #?(.*?)\}", lambda m: "`" + m[1].replace("#", ".") + "`", t)
    t = re.sub(r"@param (\w+)", r"\n- `\1` :", t).replace("@return", "\nRend").replace("@throws", "\nLève")
    return re.sub(r"</?p>", "\n\n", t).strip()


def _java(b: Bloc, r: list, c: C, dans: str) -> None:
    m = re.match(r"public (?:static |final |abstract |sealed )*(class|enum|interface|record) (\w+)(?:<\w+>)?(.*)", b.tete)
    if not m or b.corps is None:
        return
    nom = dans + m[2]
    k = Classe(nom, _javadoc(b.doc), (re.search(r"extends (\w+)", m[3]) or ["", ""])[1], genre={"enum": "Énumération", "interface": "Interface"}.get(m[1], "Classe"))
    r.append(k)
    corps = b.corps
    if m[1] == "enum":
        for d, n in re.findall(r"/\*\*(.*?)\*/\s*([A-Z_0-9]+)\(", corps, re.S):
            k.membres.append(Membre(n, _javadoc(d), "Valeurs", n))
        return
    for x in decouper(corps):
        if re.match(r"public (static |final |abstract )*(class|enum|interface|record) ", x.tete):
            _java(x, r, c, nom + ".")
            continue
        if not x.tete.startswith(("public ", "@Override public", "protected ")) and m[1] != "interface":
            continue
        sig = re.sub(r"^(@\w+(\([^)]*\))? )*(public |final |synchronized )*", "", x.tete).split(" throws ")[0]
        if x.tete.startswith("@Override") and re.search(r"\b(toString|equals|hashCode)\(", sig):
            continue
        n = re.search(r"(\w+)\s*\(", sig)
        champ = n is None or " = " in sig.split("(")[0]
        nom_m = re.search(r"(\w+)(?: = .*)?$", sig)[1] if champ else n[1]
        fc = appels(x.corps or "", c, r"\bAbi\.([a-z]\w+)\(")
        genre = "Champs" if champ else "Créer" if nom_m == m[2] else "Événements" if re.match(r"on[A-Z]", nom_m) else "Méthodes"
        k.membres.append(Membre(sig, _javadoc(x.doc) or c.doc(fc) or c.evenement(x.corps or "") or c.champ(k.nom, nom_m), genre, nom_m, fc))


def kotlin(c: C, classes_java: list[Classe]) -> list[Classe]:
    """Extensions : ce que Kotlin ajoute aux classes de Java."""
    docs = {(k.nom, m.nom): m.doc for k in classes_java for m in k.membres}
    r = []
    for titre, fichier, doc in (
        ("Constructeurs à bloc", "kotlin/src/main/kotlin/Builders.kt", "`import ax.ibr.nativeui.kotlin.*`. `init` règle l'objet créé, dont il est le receveur."),
        ("Propriétés", "kotlin/src/main/kotlin/Properties.kt", "`import ax.ibr.nativeui.kotlin.*`. Elles s'ajoutent à celles que Kotlin tire des méthodes `getX` et `setX` de Java. « Écriture » : NativeUI ne relit que ce que l'utilisateur peut changer."),
        ("Coroutines", "coroutines/src/main/kotlin/Coroutines.kt", "`import ax.ibr.nativeui.kotlin.coroutines.*`, paquet `nativeui-kotlin-coroutines`."),
    ):
        source = lire(f"bindings/jvm/{fichier}")
        k = Classe(titre, doc, genre="")
        for d, sorte, tete, suite in re.findall(r"(/\*\*(?:(?!\*/).)*\*/\s*)?^public (?:suspend )?(val|var|fun) ((?:[^\n(]*\((?:[^()]|\([^()]*\))*\)[^\n]*)|[^\n]*)((?:\n[ }][^\n]*)*)", source, re.M | re.S):
            tete = " ".join(tete.split())
            sus = "suspend " if re.search(r"public suspend fun " + re.escape(tete.split("(")[0]), source) else ""
            if sorte == "fun":
                # La valeur rendue s'écrit après les paramètres, avant le corps.
                i, p = tete.index("("), 0
                for j in range(i, len(tete)):
                    p += {"(": 1, ")": -1}.get(tete[j], 0)
                    if not p:
                        break
                tete = tete[: j + 1] + (re.match(r": [^={]+", tete[j + 1 :]) or [""])[0].rstrip()
                tete = tete.replace("@NativeUIDsl ", "")
            else:
                tete = re.split(r" get\(\)| = ", tete)[0]
            texte = "\n".join(re.sub(r"^\s*\* ?", "", l) for l in re.sub(r"^\s*/\*\*|\*/\s*$", "", d or "").splitlines()).strip()
            m = re.match(r"(\w+)\.(\w+)", tete)
            if not texte and m:
                n = m[2][0].upper() + m[2][1:]
                texte = docs.get((m[1], "set" + n)) or docs.get((m[1], "add" + n)) or docs.get((m[1], m[2])) or ""
            if sorte == "var" and "writeOnly()" in suite:
                tete += "   // écriture"
            k.membres.append(Membre(f"{sus}{sorte} {tete}", texte, titre, tete))
        if not k.membres:
            raise Erreur(f"{fichier} : rien de lu")
        r.append(k)
    return r


def _xmldoc(t: str) -> str:
    t = re.sub(r"<see (?:cref|langword)=\"(?:\w:)?([^\"]+)\"\s*/>", r"`\1`", t)
    t = re.sub(r"<paramref name=\"(\w+)\"\s*/>", r"`\1`", t)
    t = re.sub(r"</?c>", "`", t)
    t = re.sub(r"<param name=\"(\w+)\">(.*?)</param>", r"\n- `\1` : \2", t, flags=re.S)
    t = re.sub(r"<returns>(.*?)</returns>", r"\nRend : \1", t, flags=re.S)
    t = re.sub(r"<exception cref=\"(\w+)\">(.*?)</exception>", r"\nLève `\1` : \2", t, flags=re.S)
    t = re.sub(r"\s*<example>\s*<code>\n?(.*?)\s*</code>\s*</example>", lambda m: "\n\n```csharp\n" + m[1] + "\n```", t, flags=re.S)
    t = re.sub(r"</?(summary|remarks|para|inheritdoc)\s*/?>", "", t)
    return re.sub(r"\n{3,}", "\n\n", t.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")).strip()


def csharp(c: C) -> list[Classe]:
    r: list[Classe] = []
    for f in sorted((RACINE / "bindings/csharp/NativeUI").glob("*.cs")):
        for b in decouper(re.sub(r"^\s*(using|namespace) [^;{]*;$|^#[^\n]*$", "", f.read_text(encoding="utf-8").lstrip("\ufeff"), flags=re.M)):
            tete = re.sub(r"^(\[(?:[^\[\]]|\[[^\]]*\])*\] ?)+", "", b.tete)
            m = re.match(r"public (?:static |sealed |abstract |readonly |partial )*(class|enum|record struct|record|struct|interface|delegate) (\w+)(.*)", tete)
            if not m:
                continue
            k = Classe(m[2], _xmldoc(b.doc), (re.search(r": (\w+)", m[3]) or ["", ""])[1], genre={"enum": "Énumération", "class": "Classe"}.get(m[1], "Structure" if "struct" in m[1] else "Classe"))
            r.append(k)
            if m[3].startswith("("):
                k.declaration = f"{m[1]} {m[2]}{m[3]}"
            if b.corps is None:
                continue
            if m[1] == "enum":
                for d, n in re.findall(r"((?:^ *///[^\n]*\n)*)^ *(\w+) = -?\d+", b.corps, re.M):
                    k.membres.append(Membre(n, _xmldoc("\n".join(l.strip().removeprefix("///") for l in d.splitlines())), "Valeurs", n))
                continue
            for x in decouper(b.corps):
                t = re.sub(r"^(\[(?:[^\[\]]|\[[^\]]*\])*\] ?)+", "", x.tete)
                if not t.startswith("public ") or re.search(r"\boverride\b", t):
                    continue
                t = re.sub(r"^public (?:new |virtual |sealed |readonly |async )*", "", t)
                evenement = t.startswith("event ")
                sig = re.split(r" => ", t)[0]
                propriete = not evenement and not re.search(r"[\w>]\(", sig.split(" = ")[0])
                if not propriete and not evenement:
                    sig = re.split(r"(?<=\)) : ", sig)[0]
                corps = (x.corps or "") + (t.split(" => ", 1)[1] if " => " in t else "")
                if propriete:
                    acces = " ".join(a + ";" for a in ("get", "set", "init") if re.search(rf"\b{a}\b\s*(;|=>|\{{)", x.corps or "")) or "get;"
                    sig = f"{sig.split(' = ')[0]} {{ {acces} }}"
                nom = "operator" if "operator" in sig else re.search(r"(\w+)(?:<[^>]*>)?\s*\(" if not propriete and not evenement else r"(\w+)(?: \{.*)?$", sig)
                if nom is None:
                    raise Erreur(f"{f.name} : déclaration mal lue : {x.tete[:120]}")
                nom = nom if isinstance(nom, str) else nom[1]
                fc = appels(t + corps, c, r"\bAbi\.([A-Z]\w+)\(")
                genre = "Propriétés" if propriete else "Événements" if evenement else "Créer" if nom == k.nom else "Méthodes"
                k.membres.append(Membre(sig, _xmldoc(x.doc) or c.doc(fc), genre, nom, fc))
    return r


# ── Swift ───────────────────────────────────────────────────────────────


def swift(c: C) -> list[Classe]:
    """Lit la mise en page du code : un type à la marge, ses membres à quatre espaces."""
    r: OrderedDict[str, Classe] = OrderedDict()
    for module in ("NativeUI", "NativeUITesting"):
        for f in sorted((RACINE / "bindings/swift/NativeUI/Sources" / module).glob("*.swift")):
            k, doc, lignes = None, [], f.read_text(encoding="utf-8").splitlines()
            for i, ligne in enumerate(lignes):
                nu, retrait = ligne.strip(), len(ligne) - len(ligne.lstrip())
                if nu.startswith("///"):
                    doc.append(nu.removeprefix("///").removeprefix(" "))
                    continue
                if not nu or nu.startswith("@"):
                    continue
                texte = re.sub(r"``([^`]+)``", lambda m: "`" + re.sub(r"\(.*\)", "", m[1]).replace("/", ".") + "`", "\n".join(doc))
                doc = []
                if m := re.match(r"(?:public|open) (?:final )?(class|struct|enum) (\w+)(?:: (\w+))?", nu):
                    # Un type dans un autre : ses valeurs sont à huit espaces.
                    nom = f"{k.nom}.{m[2]}" if retrait and k else m[2]
                    genre = {"class": "Classe", "struct": "Structure", "enum": "Énumération"}[m[1]]
                    k = r[nom] = Classe(nom, texte, m[3] or "", genre="Classe" if nom == "Dialogs" else genre)
                    continue
                if m := re.match(r"extension (\w+)", ligne):
                    k = r[m[1]]
                    continue
                if ligne == "    }" and k and "." in k.nom:
                    k = r[k.nom.split(".")[0]]
                    continue
                if k and (m := re.match(r"case `?(\w+)", nu)) and retrait == (8 if "." in k.nom else 4):
                    k.membres.append(Membre(m[1], texte, "Valeurs", m[1]))
                    continue
                if not k or retrait != 4 or not re.match(r"(public|open) ", nu) or " override " in nu:
                    continue
                # La déclaration peut tenir sur plusieurs lignes ; le corps va jusqu'au commentaire suivant.
                fin = next((j for j in range(i + 1, len(lignes)) if re.match(r" {0,4}(///|\}$)", lignes[j]) and not lignes[j].startswith("    }")), len(lignes))
                corps = "\n".join(lignes[i:fin])
                creux, j = 0, 0
                while j < len(corps) and (creux or corps[j] not in "{\n"):
                    creux += {"(": 1, "[": 1, ")": -1, "]": -1}.get(corps[j], 0)
                    j += 1
                tete = re.sub(r"([(\[]) | (?=[)\]])", r"\1", " ".join(corps[:j].split()))
                tete = re.sub(r"^(public|open) |\bnonisolated |\bconvenience |\bprivate\(set\) |@escaping |@MainActor |@Sendable ", "", tete)
                if re.match(r"(static )?(let|var) ", tete):
                    if " var " in f" {tete}" and k.genre != "Structure" and not re.search(r"^ +set \{", corps, re.M):
                        tete += "   // lecture seule"
                    genre, nom = "Propriétés", re.search(r"(?:let|var) (\w+)", tete)[1]
                elif tete.startswith("init"):
                    tete, genre, nom = k.nom + re.sub(r"^init", "", tete), "Créer", k.nom
                else:
                    nom = re.search(r"func (\w+)", tete)[1]
                    genre = "Événements" if re.match(r"on[A-Z]", nom) and nom != "onError" else "Méthodes"
                    tete = tete.replace("func ", "", 1)
                k.membres.append(Membre(tete, texte, genre, nom, appels(corps, c, r"\bnui_\w+")))
    if not all(k.membres or k.nom == "Dialogs" for k in r.values()):
        raise Erreur("Swift : types sans membre lu : " + ", ".join(k.nom for k in r.values() if not k.membres))
    return list(r.values())


# ── Python ──────────────────────────────────────────────────────────────


def python(c: C) -> list[Classe]:
    dossier = "bindings/python/src/nativeui/"
    arbres = {f: ast.parse(lire(dossier + f)) for f in ("_application.py", "_native.py", "_objects.py", "_enums.py", "aio.py", "testing.py")}
    source = {f: lire(dossier + f) for f in arbres}

    def exportes(fichier: str) -> list[str]:
        r = []
        for n in ast.walk(ast.parse(lire(dossier + fichier))):
            if isinstance(n, (ast.Assign, ast.AugAssign)) and isinstance(n.value, ast.List):
                cible = n.targets[0] if isinstance(n, ast.Assign) else n.target
                if getattr(cible, "id", "") == "__all__":
                    r += [e.value for e in n.value.elts]
        return r

    publics = {f: exportes("__init__.py") for f in ("_application.py", "_native.py", "_objects.py")}
    publics |= {"_enums.py": exportes("_enums.py"), "aio.py": exportes("aio.py"), "testing.py": exportes("testing.py")}
    if not publics["testing.py"]:
        publics["testing.py"] = [n.name for n in arbres["testing.py"].body if isinstance(n, (ast.ClassDef, ast.FunctionDef)) and not n.name.startswith("_")]
    noeuds = {n.name: (n, f) for f, a in arbres.items() for n in a.body if isinstance(n, ast.ClassDef)}

    def signature(n, methode: bool) -> str:
        a = ast.unparse(n.args)
        if methode:
            a = re.sub(r"^(self|cls)(, )?", "", a)
        rend = f" -> {ast.unparse(n.returns)}" if n.returns else ""
        return f"({a}){rend}".replace("'", '"')

    def fonction(n, f: str, prefixe: str = "") -> Membre:
        fc = appels(ast.get_source_segment(source[f], n), c, r"\bnui_\w+")
        attend = "await " if isinstance(n, ast.AsyncFunctionDef) else ""
        return Membre(f"{attend}{prefixe}{n.name}{signature(n, False)}", ast.get_docstring(n) or c.doc(fc), "Fonctions", n.name, fc)

    def membres(nom: str, classe: str) -> list[Membre]:
        n, f = noeuds[nom]
        r = []
        for b in n.bases:
            # Une base privée n'a pas de page : ses membres sont montrés ici.
            if isinstance(b, ast.Name) and b.id.startswith("_") and b.id in noeuds:
                r += membres(b.id, classe)
        reglables = {x.name for x in n.body if isinstance(x, ast.FunctionDef) and any(isinstance(d, ast.Attribute) and d.attr == "setter" for d in x.decorator_list)}
        for x in n.body:
            if isinstance(x, (ast.FunctionDef, ast.AsyncFunctionDef)):
                deco = [ast.unparse(d) for d in x.decorator_list]
                if x.name == "__init__":
                    args = signature(x, True).split(" -> ")[0].replace("**properties: Any", "**propriétés")
                    r.insert(0, Membre(classe + args, ast.get_docstring(x) or "", "Créer", classe, appels(ast.get_source_segment(source[f], x), c, r"\bnui_\w+")))
                elif x.name.startswith("_") or any(d.endswith(".setter") for d in deco):
                    continue
                else:
                    fc = appels(ast.get_source_segment(source[f], x), c, r"\bnui_\w+")
                    doc = ast.get_docstring(x) or c.doc(fc) or c.evenement(ast.get_source_segment(source[f], x))
                    if "property" in deco:
                        r.append(Membre(f"{x.name}: {ast.unparse(x.returns) if x.returns else 'Any'}", doc + ("" if x.name in reglables else (" " if doc else "") + "*(lecture seule)*"), "Propriétés", x.name, fc))
                    else:
                        genre = "Événements" if x.name.startswith("on_") else "Créer" if "classmethod" in deco or "staticmethod" in deco else "Méthodes"
                        prefixe = "await " if isinstance(x, ast.AsyncFunctionDef) else ""
                        r.append(Membre(prefixe + x.name + signature(x, "staticmethod" not in deco), doc, genre, x.name, fc))
            elif isinstance(x, ast.AnnAssign) and not x.target.id.startswith("_"):
                t = ast.unparse(x.annotation)
                if not isinstance(x.value, ast.Call):
                    r.append(Membre(f"{x.target.id}: {t}" + (f" = {ast.unparse(x.value)}" if x.value else ""), c.champ(classe, x.target.id), "Champs", x.target.id))
                    continue
                texte = ast.get_source_segment(source[f], x)
                fc = appels(texte, c, r"\bnui_\w+")
                lettres = [a.value for a in x.value.args if isinstance(a, ast.Constant) and isinstance(a.value, str) and not a.value.startswith("nui_")]
                t = re.sub(r"^_\w+\[(.*)\]$", r"\1", t)
                r.append(Membre(f"{x.target.id}: {t}", lettres[0] if lettres else c.doc(fc), "Propriétés", x.target.id, fc))
            elif isinstance(x, ast.Assign) and f != "_enums.py" and isinstance(x.targets[0], ast.Name) and not x.targets[0].id.startswith("_"):
                nom_x = x.targets[0].id
                r.append(Membre(nom_x, "", "Propriétés", nom_x))
        if f == "_enums.py":
            segment = ast.get_source_segment(source[f], n)
            r = [Membre(m, d.strip(), "Valeurs", m) for d, m in re.findall(r"(?:#: ([^\n]*)\n\s*)?^    ([A-Z_0-9]+) = -?\d+", segment, re.M)]
        return r

    r, places = [], set()
    groupes = {"_application.py": Classe("Fonctions générales", "Dans le module `nativeui`.", genre=""), "aio.py": Classe("nativeui.aio", ast.get_docstring(arbres["aio.py"]), genre="Module"), "testing.py": Classe("nativeui.testing", ast.get_docstring(arbres["testing.py"]) or "", genre="Module")}
    for f, a in arbres.items():
        for n in a.body:
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)) and n.name in publics[f]:
                groupes[f if f in groupes else "_application.py"].membres.append(fonction(n, f))
                places.add(n.name)
            elif isinstance(n, ast.ClassDef) and n.name in publics[f]:
                bases = [ast.unparse(b) for b in n.bases]
                publique = next((b for b in bases if not b.startswith("_") and b != "IntEnum"), "")
                if not publique:
                    for b in bases:
                        if b in noeuds:
                            publique = next((ast.unparse(x) for x in noeuds[b][0].bases if not ast.unparse(x).startswith("_")), "")
                k = Classe(n.name, ast.get_docstring(n) or "", publique, membres(n.name, n.name), "Énumération" if f == "_enums.py" else "Classe")
                if publique in ("NamedTuple", "Exception"):
                    k.base = ""
                    k.genre = "Structure" if publique == "NamedTuple" else "Exception"
                r.append(k)
                places.add(n.name)
    r += [g for g in groupes.values() if g.membres]
    if manque := set(exportes("__init__.py")) - places:
        raise Erreur(f"Python : exportés mais non trouvés : {', '.join(sorted(manque))}")
    return r


# ── Pages ───────────────────────────────────────────────────────────────

ORDRE = ["Créer", "Propriétés", "Champs", "Méthodes", "Événements", "Fonctions"]


def page(langage: str, classes: list[Classe], noms: dict[str, str], syntaxe: str) -> str:
    """`noms` : classe → page, pour les liens vers la classe parente."""
    r = []
    for k in classes:
        r += [f"## {k.nom}" if not k.genre else f"## `{k.nom}`", ""]
        ligne = [f"*{k.genre}*"] if k.genre else []
        if k.base in noms:
            ligne.append(f"hérite de [`{k.base}`]({adresse(noms[k.base], ancre(k.base))})")
        r += [" · ".join(ligne), "", _blocs(k.doc, syntaxe), ""]
        if k.declaration:
            r += [f"```{syntaxe}", k.declaration, "```", ""]
        if valeurs := [m for m in k.membres if m.genre == "Valeurs"]:
            r += ["| Valeur | Sens |", "|---|---|", *(f"| `{m.signature}` | {cellule(m.doc)} |" for m in valeurs), ""]
        genres = [g for g in dict.fromkeys(m.genre for m in k.membres) if g != "Valeurs"]
        for g in sorted(genres, key=lambda g: ORDRE.index(g) if g in ORDRE else 99):
            if len(genres) > 1 or g in ("Événements", "Propriétés", "Champs") and g != k.nom:
                r += [f"**{g}**", ""]
            r += [*(puce(f"`{m.signature}`", _blocs(m.doc, syntaxe)) for m in k.membres if m.genre == g), ""]
    return "\n".join(r)


def _blocs(doc: str, syntaxe: str) -> str:
    """Un bloc en retrait, après « :: » ou une ligne vide, est du code."""
    if "```" in doc:
        return doc
    return re.sub(r"(?:\A|\n\n)((?: {4}[^\n]*(?:\n+(?= {4}))?)+)", lambda m: "\n\n```" + syntaxe + "\n" + re.sub(r"^ {4}", "", m[1], flags=re.M).rstrip() + "\n```", doc)


def correspondance(c: C, langages: dict[str, list[Classe]], etiquettes: dict[str, str]) -> str:
    """Une ligne par fonction C, avec ce qui l'appelle dans chaque langage."""
    index = {l: {} for l in langages}
    for l, classes in langages.items():
        for k in classes:
            for m in k.membres:
                for f in m.c:
                    nom = f"{k.nom}.{m.nom}" if k.genre else m.nom
                    if m.genre == "Créer" and m.nom == k.nom:
                        nom = k.nom + "(…)"
                    index[l].setdefault(f, [])
                    if nom not in index[l][f]:
                        index[l][f].append(nom)
    r = []
    for k in c.classes():
        fonctions = [m.nom for m in k.membres if m.nom in c.fonctions and not m.nom.startswith("nui_test_")]
        if not fonctions:
            continue
        titre = k.nom.removeprefix("Nui")
        r += [f"## {titre}", "", "| C | " + " | ".join(etiquettes[l] for l in langages) + " |", "|---" * (len(langages) + 1) + "|"]
        for f in fonctions:
            r.append(f"| `{f}` | " + " | ".join("<br>".join(f"`{n}`" for n in index[l].get(f, [])[:3]) or "—" for l in langages) + " |")
        r.append("")
    return "\n".join(r)

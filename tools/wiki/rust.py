"""Référence de l'API Rust, depuis le JSON de rustdoc."""

import json
import re
from collections import defaultdict
from fnmatch import fnmatchcase
from pathlib import Path

from commun import Erreur, adresse, ancre, cellule, puce

# Version du JSON de rustdoc que ce fichier sait lire. Le format n'est pas stable :
# changer la version de Rust de .github/workflows/wiki.yml demande de vérifier ici.
FORMATS = {61}

CRATES = [
    "nativeui", "nativeui_mobile", "nativeui_data", "nativeui_charts", "nativeui_workspace",
    "nativeui_editor", "nativeui_platform", "nativeui_core", "nativeui_tooling",
]
# Cible → son module de `nativeui::native`, compilé pour elle seule.
NATIFS = {
    "x86_64-pc-windows-msvc": "winui", "aarch64-apple-darwin": "appkit",
    "aarch64-linux-android": "android", "aarch64-apple-ios": "uikit",
}
GENRES = {
    "struct": "Structure", "enum": "Énumération", "trait": "Trait", "function": "Fonction", "macro": "Macro",
    "constant": "Constante", "static": "Constante", "type_alias": "Alias de type",
}


def genre(item: dict) -> str:
    return next(iter(item["inner"]))


class Element:
    """Un élément public, sous le premier chemin où une application le trouve."""

    def __init__(self, crate: str, item: dict, chemin: list[str], groupe: str):
        self.crate, self.item, self.chemin, self.groupe = crate, item, chemin, groupe
        self.nom = chemin[-1]
        self.page = self.ancre = ""

    @property
    def titre(self) -> str:
        """Les fonctions de `native` ont le même nom sur chaque système : leur module compte."""
        return "::".join(self.chemin[-2:]) if self.chemin[:2] == ["nativeui", "native"] and len(self.chemin) > 3 else self.nom

    @property
    def cle(self) -> str:
        """Nom dans sommaire.toml : sans `nativeui::`."""
        return "::".join(self.chemin[1:] if self.chemin[0] == "nativeui" else self.chemin)


class Rust:
    def __init__(self, dossier: Path):
        self.d = {}
        # Document du dépôt → (page, titre), pour ceux que citent les commentaires.
        self.documents: dict[str, tuple[str, str]] = {}
        for c in CRATES:
            self.d[c] = self._lire(dossier / "doc" / f"{c}.json")
        # Chemin de définition → (crate, identifiant).
        self.definitions = {
            tuple(p["path"]): (c, i) for c, d in self.d.items() for i, p in d["paths"].items() if p["crate_id"] == 0 and i in d["index"]
        }
        self.elements: list[Element] = []
        self.par_item: dict[tuple[str, int], Element] = {}
        for c in CRATES:
            self._parcourir(c, self.d[c]["root"], [c])
        for cible, module in NATIFS.items():
            d = self.d[cible] = self._lire(dossier / cible / "doc/nativeui.json")
            racine = next(i for i in d["index"].values() if i["name"] == module and "module" in i["inner"])
            self._parcourir(cible, racine["id"], ["nativeui", "native", module])
        self.par_nom = defaultdict(list)
        for e in self.elements:
            self.par_nom[e.nom].append(e)

    @staticmethod
    def _lire(fichier: Path) -> dict:
        if not fichier.exists():
            raise Erreur(f"{fichier} manque : lancer avec --rustdoc")
        d = json.loads(fichier.read_text(encoding="utf-8"))
        if d["format_version"] not in FORMATS:
            raise Erreur(f"format {d['format_version']} du JSON de rustdoc inconnu : adapter tools/wiki/rust.py")
        return d

    # ── Inventaire ──────────────────────────────────────────────────────

    def definition(self, crate: str, ident) -> tuple[str, dict] | None:
        """L'élément désigné par un identifiant, dans la crate qui le définit."""
        d = self.d[crate]
        if item := d["index"].get(str(ident)):
            return crate, item
        if p := d["paths"].get(str(ident)):
            if t := self.definitions.get(tuple(p["path"])):
                return t[0], self.d[t[0]]["index"][t[1]]
        return None

    def _parcourir(self, crate: str, module: int, chemin: list[str]) -> None:
        d = self.d[crate]
        modules = []
        for ident in d["index"][str(module)]["inner"]["module"]["items"]:
            item = d["index"].get(str(ident))
            if not item or item["visibility"] != "public" or "#[doc(hidden)]" in map(str, item["attrs"]):
                continue
            nom, trouve = item["name"], (crate, item)
            if genre(item) == "use":
                u = item["inner"]["use"]
                nom = u["name"]
                if u["is_glob"]:
                    continue
                trouve = self.definition(crate, u["id"])
                if trouve is None:
                    continue
            if genre(trouve[1]) == "module":
                # Un module d'une autre crate est décrit avec elle.
                if trouve[0] == crate:
                    modules.append((trouve[1]["id"], [*chemin, nom]))
                continue
            if genre(trouve[1]) not in GENRES:
                continue
            cle = (trouve[0], trouve[1]["id"])
            if cle not in self.par_item:
                e = Element(trouve[0], trouve[1], [*chemin, nom], "::".join(chemin))
                self.par_item[cle] = e
                self.elements.append(e)
        for m, c in modules:
            self._parcourir(crate, m, c)

    def repartir(self, pages: list[dict]) -> dict[str, list[Element]]:
        """Éléments de chaque page du sommaire. Chacun doit avoir une place, et une seule."""
        par_cle = {e.cle: e for e in self.elements}
        nommes = {m for p in pages for m in p["elements"] if "*" not in m}
        r, inconnus = {}, []
        for p in pages:
            ici = []
            for motif in p["elements"]:
                if "*" in motif:
                    trouves = [e for e in self.elements if fnmatchcase(e.cle, motif) and e.cle not in nommes and not e.page]
                else:
                    trouves = [par_cle[motif]] if motif in par_cle else []
                if not trouves:
                    inconnus.append(f"{p['page']} : « {motif} » ne désigne plus rien, à retirer")
                for e in trouves:
                    if e.page:
                        inconnus.append(f"« {e.cle} » est à la fois dans {e.page} et {p['page']}")
                    e.page = p["page"]
                    ici.append(e)
            r[p["page"]] = ici
        inconnus += [f"« {e.cle} » n'a pas de page" for e in self.elements if not e.page]
        if inconnus:
            raise Erreur("docs/wiki/sommaire.toml :\n  " + "\n  ".join(inconnus))
        return r

    # ── Types et signatures ─────────────────────────────────────────────

    def type(self, t) -> str:
        if t is None:
            return "()"
        if t == "infer":
            return "_"
        (g, v), = t.items()
        if g in ("primitive", "generic"):
            return "!" if v == "never" else v
        if g == "resolved_path":
            return self.chemin(v)
        if g == "borrowed_ref":
            return "&" + (v["lifetime"] + " " if v["lifetime"] else "") + ("mut " if v["is_mutable"] else "") + self.type(v["type"])
        if g == "raw_pointer":
            return ("*mut " if v["is_mutable"] else "*const ") + self.type(v["type"])
        if g == "tuple":
            return "(" + ", ".join(map(self.type, v)) + ("," if len(v) == 1 else "") + ")"
        if g == "slice":
            return f"[{self.type(v)}]"
        if g == "array":
            return f"[{self.type(v['type'])}; {v['len']}]"
        if g == "impl_trait":
            return "impl " + " + ".join(map(self.borne, v))
        if g == "dyn_trait":
            return "dyn " + " + ".join([self.chemin(b["trait"]) for b in v["traits"]] + ([v["lifetime"]] if v["lifetime"] else []))
        if g == "function_pointer":
            return "fn" + self.arguments(v["sig"])
        if g == "qualified_path":
            return (f"<{self.type(v['self_type'])} as {self.chemin(v['trait'])}>" if v.get("trait") and v["trait"]["path"] else self.type(v["self_type"])) + "::" + v["name"]
        raise Erreur(f"type de rustdoc inconnu : {g}")

    def chemin(self, p: dict) -> str:
        nom, a = p["path"].split("::")[-1], p.get("args")
        if not a:
            return nom
        if f := a.get("parenthesized"):
            return nom + "(" + ", ".join(map(self.type, f["inputs"])) + ")" + (f" -> {self.type(f['output'])}" if f["output"] else "")
        a = a.get("angle_bracketed") or {"args": [], "constraints": []}
        l = [self.type(x["type"]) if "type" in x else x.get("lifetime") or str(x.get("const", {}).get("expr", "_")) for x in a["args"] if x != "infer"]
        for c in a["constraints"]:
            q = c["binding"].get("equality")
            l.append(f"{c['name']} = {self.type(q['type'])}" if q and "type" in q else c["name"])
        return nom + (f"<{', '.join(l)}>" if l else "")

    def borne(self, b: dict) -> str:
        if t := b.get("trait_bound"):
            return ("?" if t["modifier"] == "maybe" else "") + self.chemin(t["trait"])
        return b.get("outlives") or "use<…>"

    def generiques(self, g: dict) -> tuple[str, str]:
        l = []
        for p in g["params"]:
            k = p["kind"]
            if "lifetime" in k:
                l.append(p["name"])
            elif "type" in k and not k["type"]["is_synthetic"]:
                l.append(p["name"] + (": " + " + ".join(map(self.borne, k["type"]["bounds"])) if k["type"]["bounds"] else ""))
            elif "const" in k:
                l.append(f"const {p['name']}: {self.type(k['const']['type'])}")
        ou = [
            f"{self.type(w['bound_predicate']['type'])}: {' + '.join(map(self.borne, w['bound_predicate']['bounds']))}"
            for w in g["where_predicates"] if "bound_predicate" in w
        ]
        return f"<{', '.join(l)}>" if l else "", f" where {', '.join(ou)}" if ou else ""

    def arguments(self, sig: dict) -> str:
        r = []
        for nom, t in sig["inputs"]:
            texte = self.type(t)
            if nom == "self":
                r.append({"Self": "self", "&Self": "&self", "&mut Self": "&mut self"}.get(texte, f"self: {texte}"))
            else:
                r.append(f"{nom}: {texte}" if nom and nom != "_" else texte)
        return "(" + ", ".join(r) + ")" + (f" -> {self.type(sig['output'])}" if sig["output"] else "")

    def signature(self, item: dict, prefixe: str = "") -> str:
        f = item["inner"]["function"]
        g, ou = self.generiques(f["generics"])
        h = f["header"]
        mots = "".join(m + " " for m, v in (("const", h["is_const"]), ("async", h["is_async"]), ("unsafe", h["is_unsafe"])) if v)
        return f"{mots}{prefixe}{item['name']}{g}{self.arguments(f['sig'])}{ou}"

    # ── Documentation ───────────────────────────────────────────────────

    def lien(self, e: Element) -> str:
        return adresse(e.page, e.ancre)

    def cible(self, texte: str, e: Element) -> Element | None:
        """L'élément que nomme un lien de la documentation, comme `WidgetExt::own`."""
        segments = [s for s in re.sub(r"[`()!]|<.*?>", "", texte).split("::") if s]
        if segments and segments[0] in ("Self", "self"):
            return e
        for s in reversed(segments):
            if candidats := self.par_nom.get(s):
                return next((x for x in candidats if x.groupe == e.groupe), None) or next((x for x in candidats if x.crate == e.crate), candidats[0])
        return None

    def doc(self, item: dict, e: Element) -> str:
        texte = item["docs"] or ""
        # Blocs d'exemple : le langage affiché, sans les lignes cachées.
        def bloc(m: re.Match) -> str:
            langue = re.split(r"[,\s]", m[1].strip())[0]
            if langue in ("", "no_run", "ignore", "rust", "should_panic", "compile_fail"):
                corps = "".join(l for l in m[2].splitlines(True) if not re.match(r"\s*#( |$)", l))
                return f"```rust\n{corps}```"
            return m[0]

        morceaux = re.split(r"(^```.*?^```[ \t]*$)", texte, flags=re.M | re.S)
        for i, m in enumerate(morceaux):
            if i % 2:
                morceaux[i] = re.sub(r"\A```([^\n]*)\n(.*?)^```", bloc, m, flags=re.M | re.S)
                continue

            def remplacer(t: str) -> str:
                c = self.cible(t, e)
                return self.lien(c) if c and c is not e else ""

            def explicite(l: re.Match) -> str:
                if re.match(r"https?:|#", l[2]):
                    return l[0]
                u = remplacer(l[2])
                return f"[{l[1]}]({u})" if u else l[1]

            m = re.sub(r"\[([^\[\]]+)\]\(([^)\s]+)\)", explicite, m)

            def implicite(l: re.Match) -> str:
                if l[1] not in item["links"] and not l[1].startswith("`"):
                    return l[0]
                u = remplacer(l[1])
                return f"[{l[1]}]({u})" if u else l[1]

            m = re.sub(r"(?<![\]!\w])\[([^\[\]]+)\](?![\[(:])", implicite, m)
            m = re.sub(r"`(docs/[\w/-]+\.md)`", lambda l: f"[{self.documents[l[1]][1]}]({adresse(self.documents[l[1]][0])})" if l[1] in self.documents else l[0], m)
            morceaux[i] = re.sub(r"^#+ +(.+)$", r"**\1**", m, flags=re.M)
        texte = "".join(morceaux)
        if dep := item["deprecation"]:
            texte = f"**Déprécié**{' : ' + dep['note'] if dep.get('note') else ''}. {texte}"
        return texte.strip()

    # ── Pages ───────────────────────────────────────────────────────────

    def ancrer(self, page: str, elements: list[Element], avant: str) -> None:
        """Fixe l'ancre de chaque élément avant d'écrire : les pages se citent entre elles."""
        from commun import titres

        vues = defaultdict(int)
        for a in titres(avant):
            vues[re.sub(r"-\d+$", "", a) if vues.get(re.sub(r"-\d+$", "", a)) else a] += 1
        for e in elements:
            a = ancre(e.titre)
            e.ancre = f"{a}-{vues[a]}" if vues[a] else a
            vues[a] += 1

    def fiche(self, e: Element) -> str:
        """La section d'un élément."""
        g, item = genre(e.item), e.item
        v = item["inner"][g]
        d = self.d[e.crate]
        court = e.chemin[0] == "nativeui" and len(e.chemin) == 2
        l = [f"## `{e.titre}`", ""]
        l += [f"*{GENRES[g]}* · `{'nativeui::prelude::*' if court else '::'.join(e.chemin)}`", "", self.doc(item, e), ""]
        if g == "function":
            l += ["```rust", "fn " + self.signature({**item, "name": e.nom}), "```", ""]
        elif g == "macro":
            l += ["```rust", v.strip(), "```", ""]
        elif g == "constant":
            valeur = v["const"].get("value") or v["const"]["expr"]
            valeur = valeur and re.sub(r"(?<=\d)(?:[iu](?:8|16|32|64|size)|f(?:32|64))$", "", valeur)
            l += ["```rust", f"const {e.nom}: {self.type(v['type'])}" + (f" = {valeur}" if valeur and valeur != "_" and len(valeur) < 80 else ""), "```", ""]
        elif g == "type_alias":
            l += ["```rust", f"type {e.nom}{self.generiques(v['generics'])[0]} = {self.type(v['type'])}", "```", ""]
        elif g == "trait":
            l += self._trait(e, v)
        else:
            l += self._type(e, g, v, d)
        if cites := self._cites(e, "\n".join(l)):
            l += ["", "Voir : " + ", ".join(cites), ""]
        return "\n".join(l)

    def _cites(self, e: Element, texte: str) -> list[str]:
        """Les types nommés dans les signatures : du code ne peut pas porter de lien."""
        code = " ".join(re.findall(r"`([^`\n]+)`", re.sub(r"^```rust\n(.*?)^```", lambda m: f"`{' '.join(m[1].split())}`", texte, flags=re.M | re.S)))
        r = {}
        for nom in re.findall(r"\b[A-Z]\w+", code):
            c = self.cible(nom, e)
            if c and c is not e and genre(c.item) != "macro":
                r[c.nom] = f"[`{c.nom}`]({self.lien(c)})"
        return [r[n] for n in sorted(r)]

    def _fonctions(self, ids: list, e: Element, d: dict) -> list[str]:
        """Méthodes rangées par usage."""
        rangs = {"Créer": [], "Méthodes": [], "Liaisons": [], "Signaux": []}
        for i in ids:
            m = d["index"].get(str(i))
            if not m or genre(m) != "function" or "#[doc(hidden)]" in map(str, m["attrs"]) or (m["deprecation"] and not m["docs"]):
                continue
            sig = m["inner"]["function"]["sig"]
            sortie = self.type(sig["output"]) if sig["output"] else ""
            instance = bool(sig["inputs"]) and sig["inputs"][0][0] == "self"
            if not instance:
                rang = "Créer"
            elif re.match(r"&Signal<", sortie):
                rang = "Signaux"
            elif m["name"].startswith("bind"):
                rang = "Liaisons"
            else:
                rang = "Méthodes"
            tete = self.signature(m, "" if instance else f"{e.nom}::")
            rangs[rang].append(puce(f"`{tete}`", self.doc(m, e)))
        if not any(re.search(r"-> .*(Self|\b%s\b)" % re.escape(e.nom), x) for x in rangs["Créer"]) and rangs["Créer"]:
            rangs = {"Fonctions associées": rangs.pop("Créer"), **rangs}
        r = []
        for titre, lignes in rangs.items():
            if lignes:
                r += [f"**{titre}**", "", *lignes, ""]
        return r

    def _trait(self, e: Element, v: dict) -> list[str]:
        d = self.d[e.crate]
        g, ou = self.generiques(v["generics"])
        bornes = " + ".join(map(self.borne, v["bounds"]))
        r = ["```rust", f"trait {e.nom}{g}{': ' + bornes if bornes else ''}{ou}", "```", ""]
        obligatoires, fournies = [], []
        for i in v["items"]:
            m = d["index"].get(str(i))
            if m and genre(m) == "function":
                (fournies if m["inner"]["function"]["has_body"] else obligatoires).append(i)
        if obligatoires:
            r += ["*À fournir :*", "", *self._fonctions(obligatoires, e, d)]
        if fournies:
            r += [*(["*Fournies :*", ""] if obligatoires else []), *self._fonctions(fournies, e, d)]
        return r

    def _champs(self, ids: list, e: Element, d: dict) -> list[tuple[str, str, str]]:
        r = []
        for i in ids:
            c = d["index"].get(str(i)) if i is not None else None
            if c and "struct_field" in c["inner"]:
                r.append((c["name"], self.type(c["inner"]["struct_field"]), self.doc(c, e)))
        return r

    def _type(self, e: Element, g: str, v: dict, d: dict) -> list[str]:
        r = []
        gen, ou = self.generiques(v["generics"])
        if gen:
            r += ["```rust", f"{g} {e.nom}{gen}{ou}", "```", ""]
        if g == "struct":
            k = v["kind"]
            champs = self._champs(k["plain"]["fields"] if "plain" in k else k.get("tuple", []) if isinstance(k, dict) else [], e, d) if isinstance(k, dict) else []
            if champs:
                r += ["| Champ | Type | Rôle |", "|---|---|---|"]
                r += [f"| `{n}` | `{cellule(t)}` | {cellule(x)} |" for n, t, x in champs] + [""]
            if any("non_exhaustive" in str(a) for a in e.item["attrs"]):
                r += ["Des champs peuvent s'ajouter dans une version mineure.", ""]
        else:
            r += ["| Variante | Sens |", "|---|---|"]
            for i in v["variants"]:
                x = d["index"][str(i)]
                k, tete, suite = x["inner"]["variant"]["kind"], x["name"], ""
                if isinstance(k, dict) and "tuple" in k:
                    tete += "(" + ", ".join(t for _, t, _ in self._champs(k["tuple"], e, d)) + ")"
                elif isinstance(k, dict) and "struct" in k:
                    champs = self._champs(k["struct"]["fields"], e, d)
                    tete += " { " + ", ".join(f"{n}: {t}" for n, t, _ in champs) + " }"
                    suite = "".join(f"<br>`{n}` : {t}" for n, _, t in champs if t)
                r.append(f"| `{cellule(tete)}` | {cellule(self.doc(x, e))}{cellule(suite)} |")
            r.append("")
            if any("non_exhaustive" in str(a) for a in e.item["attrs"]):
                r += ["`#[non_exhaustive]` : prévoir une branche `_`, des variantes peuvent s'ajouter.", ""]
        methodes, traits = [], []
        for i in v["impls"]:
            x = d["index"].get(str(i))
            if not x:
                continue
            m = x["inner"]["impl"]
            if m["trait"] is None:
                # Un bloc réservé à certains paramètres le dit dans sa signature.
                methodes += m["items"]
            elif not m["is_synthetic"] and m["blanket_impl"] is None and not m["is_negative"]:
                traits.append(self.chemin(m["trait"]))
        r += self._fonctions(methodes, e, d)
        for t, texte in (("Widget", "Est un widget : a aussi les méthodes de"), ("Container", "Reçoit des enfants par `add_widget`, ou avec `view!` :")):
            if t in traits:
                c = self.par_nom["WidgetExt" if t == "Widget" else t][0]
                r += [f"{texte} [`{c.nom}`]({self.lien(c)}).", ""]
        if utiles := sorted({t for t in traits if t not in ("Widget", "Container", "FromView", "StructuralPartialEq")}):
            r += ["Implémente " + ", ".join(f"`{t}`" for t in utiles) + ".", ""]
        return r

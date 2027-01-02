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
    "PointerButton": ("NUI_POINTER_BUTTON_", "Bouton de la souris."),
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
    # Points d'entrée d'un programme C ou C++ : une liaison a le sien.
    fonctions = [f for f in fonctions if f.nom not in ("nui_launch", "nui_android_start")]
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


# ── Java, et son passage par JNI ────────────────────────────────────────


def camel(nom: str) -> str:
    tete, *suite = nom.split("_")
    return tete + "".join(m.capitalize() for m in suite)


# Type C → type Java, type JNI, expression Rust.
SIMPLES = {
    "NuiBool": ("boolean", "jboolean", "i32::from({} != 0)"),
    "int32_t": ("int", "jint", "{}"),
    "uint32_t": ("int", "jint", "{} as u32"),
    "size_t": ("long", "jlong", "{} as usize"),
    "int64_t": ("long", "jlong", "{}"),
    "double": ("double", "jdouble", "{}"),
}
# Type C → type Java, type JNI, conversion préalable, arguments. Le `size_t` qui
# suit est la longueur : Java n'en a pas besoin.
CONVERTIS = {
    "const char*": ("byte[]", "JByteArray", "text", "pointer(&{0})"),
    "const char*const*": ("byte[][]", "JObjectArray", "texts", "{0}.pointer(), {0}.len()"),
    "const NuiFileFilter*": ("byte[][]", "JObjectArray", "filters", "{0}.pointer(), {0}.len()"),
    "NuiMenu*const*": ("long[]", "JLongArray", "handles", "{0}.as_ptr().cast(), {0}.len()"),
    "const uint8_t*": ("byte[]", "JByteArray", "bytes", "{0}.as_ptr(), {0}.len()"),
    "const NuiButtonRole*": ("int[]", "JIntArray", "integers", "{0}.as_ptr()"),
    "const NuiColor*": ("long", "jlong", "color", "{0}.as_ref().map_or(std::ptr::null(), |c| c)"),
}
AVEC_LONGUEUR = {"const char*const*", "const NuiFileFilter*", "NuiMenu*const*", "const uint8_t*"}
RESULTATS = {
    "NuiBool*": ("boolean", "jboolean", "0i32", "jboolean::from({} != 0)"),
    "NuiPlatform*": ("int", "jint", "0i32", "{}"),
    "NuiSupport*": ("int", "jint", "0i32", "{}"),
    "int32_t*": ("int", "jint", "0i32", "{}"),
    "int64_t*": ("long", "jlong", "0i64", "{}"),
    "size_t*": ("long", "jlong", "0usize", "{} as jlong"),
    "double*": ("double", "jdouble", "0f64", "{}"),
}


def java_methode(f: Fonction):
    """Déclaration Java et fonction Rust correspondante."""
    nom = camel(f.nom.removeprefix("nui_"))
    java, rust, avant, appel, sorties = [], [], [], [], []
    parametres = list(f.parametres)
    while parametres:
        t, n = parametres.pop(0)
        if t == "NuiCallback":
            java.append("Callback callback")
            rust.append("callback: JObject<'l>")
            avant.append("let data = callback_data(env, &callback)?;")
            appel.append("Some(run), data, Some(drop_data)")
            del parametres[:2]
        elif t in SIMPLES or t in ENTIERS:
            tj, tr, expression = SIMPLES.get(t, ("int", "jint", "{}"))
            java.append(f"{tj} {camel(n)}")
            rust.append(f"{n}: {tr}")
            appel.append(expression.format(n))
        elif t in CONVERTIS:
            tj, tr, conversion, expression = CONVERTIS[t]
            java.append(f"{tj} {camel(n)}")
            rust.append(f"{n}: {tr}" + ("" if tr == "jlong" else "<'l>"))
            avant.append(f"let {n} = to_{conversion}({n});" if tr == "jlong" else f"let {n} = to_{conversion}(env, &{n})?;")
            longueur = None
            if t in AVEC_LONGUEUR:
                # Entre les textes et leur nombre peut venir un tableau de même taille.
                suivant = 0 if parametres[0][0] == "size_t" else 1
                assert parametres[suivant][0] == "size_t", f.nom
                pointeur, longueur = expression.format(n).split(", ")
                expression = pointeur
                parametres[suivant] = ("=", longueur)
            appel.append(expression.format(n))
        elif t == "=":
            appel.append(n)
        elif t in RESULTATS or t == "NuiRect*":
            sorties.append((t, n))
            avant.append(f"let mut {n} = {RESULTATS[t][2] if t in RESULTATS else 'NuiRect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }'};")
            appel.append(f"&mut {n}")
        else:
            assert re.fullmatch(r"(Nui\w+|char)\*", t), (f.nom, t)
            # Un mot réservé.
            java.append(f"long {'toggle' if camel(n) == 'switch' else camel(n)}")
            rust.append(f"{n}: jlong")
            appel.append(f"{n} as usize as *mut _")
    brut = f"nativeui_c::{f.nom}({', '.join(appel)})"
    if f.retour == "NuiStatus":
        avant.append(f"status(env, &class, {brut})?;" if f.nom != "nui_last_error" else f"let code = {brut};")
        if f.nom == "nui_last_error":
            retour = ("int", "jint", "code")
        elif not sorties:
            retour = ("void", "()", "()")
        elif len(sorties) == 1 and sorties[0][0] in RESULTATS:
            tj, tr, _, expression = RESULTATS[sorties[0][0]]
            retour = (tj, tr, expression.format(sorties[0][1]))
        elif sorties[0][0] == "NuiRect*":
            r = sorties[0][1]
            retour = ("double[]", "jdoubleArray", f"doubles(env, &[{r}.x, {r}.y, {r}.width, {r}.height])?")
        else:
            assert all(t == "int32_t*" for t, _ in sorties), f.nom
            retour = ("int[]", "jintArray", f"ints(env, &[{', '.join(n for _, n in sorties)}])?")
    elif f.retour == "char*":
        retour = ("String", "jstring", f"owned(env, &class, {brut})?")
    elif f.retour == "const char*":
        retour = ("String", "jstring", f"borrowed(env, {brut})?")
    elif f.retour == "NuiBool":
        retour = ("boolean", "jboolean", f"jboolean::from({brut} != 0)")
    elif f.retour == "uint32_t":
        retour = ("int", "jint", f"{brut} as jint")
    elif f.retour == "void":
        retour = ("void", "()", brut)
    else:
        retour = ("long", "jlong", f"handle(env, &class, {brut} as usize)?")
    tj, tr, valeur = retour
    signature = ", ".join(["mut env: JNIEnv<'l>", "class: JClass<'l>", *rust])
    lignes = [
        "#[no_mangle]",
        f"pub unsafe extern \"system\" fn Java_ax_ibr_nativeui_Abi_{nom}<'l>({signature})"
        + ("" if tr == "()" else f" -> {tr}") + " {",
        "    // SAFETY: les règles de la fonction C ; ce qui est emprunté à Java vit jusqu'à la fin de l'appel.",
        "    guard(&mut env, |env| unsafe {",
        *(f"        {l}" for l in avant),
        *([f"        {valeur};", "        Ok(())"] if tr == "()" and valeur != "()" else [f"        Ok({valeur})"]),
        "    })",
        "}",
        "",
    ]
    return f"    static native {tj} {nom}({', '.join(java)});", lignes


def java(e: Entete) -> dict:
    enumerees = {c for n in ENUMERATIONS for _, c, _, _ in e.membres(n)}
    abi = [f"// {AVIS}", "package ax.ibr.nativeui;", "", "/** Interface C, une méthode par fonction. */", "final class Abi {", "    private Abi() {}", ""]
    abi += [f"    static final int {n.removeprefix('NUI_')} = {v};" for n, (v, _) in e.constantes.items() if n not in enumerees]
    abi += ["", "    static {", "        Library.load();", "    }", ""]
    rust = [f"// {AVIS}", "use super::*;", ""]
    for f in e.fonctions:
        declaration, lignes = java_methode(f)
        abi.append(declaration)
        rust += lignes
    abi += ["", "    /** Appelée par la bibliothèque quand une fonction échoue. */", "    static void fail(int code, String message) {", "        throw NativeUIException.of(code, message);", "    }", "}", ""]
    fichiers = {"crates/nativeui-jni/src/generated.rs": "\n".join(rust)}
    base = "bindings/jvm/java/src/main/java/ax/ibr/nativeui/"
    fichiers[base + "Abi.java"] = "\n".join(abi)
    for nom, (_, role) in ENUMERATIONS.items():
        lignes = [f"// {AVIS}", "package ax.ibr.nativeui;", "", f"/** {role} */", f"public enum {nom} {{"]
        membres = list(e.membres(nom))
        for i, (court, _, valeur, doc) in enumerate(membres):
            lignes += [f"    /** {doc or court.capitalize().replace('_', ' ') + '.'} */", f"    {court}({valeur}){',' if i + 1 < len(membres) else ';'}"]
        lignes += ["", "    final int value;", "", f"    {nom}(int value) {{", "        this.value = value;", "    }"]
        if nom in ("Platform", "Support", "PointerButton"):
            # Rendues par la bibliothèque, qui peut en connaître de nouvelles.
            lignes += ["", f"    static {nom} of(int value) {{", f"        for ({nom} v : values()) {{", "            if (v.value == value) return v;", "        }"]
            lignes += [f'        throw new IllegalArgumentException("{nom} inconnue : " + value);', "    }"]
        fichiers[f"{base}{nom}.java"] = "\n".join(lignes + ["}", ""])
    return fichiers


# ── C# ──────────────────────────────────────────────────────────────────


def pascal(nom: str) -> str:
    return "".join(m.capitalize() for m in nom.strip("_").split("_"))


# Type C → type de l'import, type de la méthode, argument. `None` : même type, tel quel.
CS_SIMPLES = {
    "NuiBool": "[MarshalAs(UnmanagedType.Bool)] bool",
    "int32_t": "int",
    "uint32_t": "uint",
    "size_t": "nuint",
    "int64_t": "long",
    "double": "double",
}
# Le `size_t` qui suit est la longueur : C# n'en a pas besoin.
CS_TABLEAUX = {
    "const char*const*": ("string[]", "Texts({0})", "(nuint){0}.Length"),
    "const NuiFileFilter*": ("string[]", "Texts({0})", "(nuint){0}.Length / 2"),
    "NuiMenu*const*": ("nint[]", "{0}", "(nuint){0}.Length"),
    "const uint8_t*": ("ReadOnlySpan<byte>", "{0}", "(nuint){0}.Length"),
}


def csharp_methode(f: Fonction) -> list:
    """L'import, et la méthode qui en vérifie le résultat."""
    importes, methode, appel, sorties, avant = [], [], [], [], ""
    parametres = list(f.parametres)
    while parametres:
        t, n = parametres.pop(0)
        v = "@" + camel(n.strip("_"))
        enum = t.removeprefix("Nui")
        if t == "NuiCallback":
            importes.append("delegate* unmanaged[Cdecl]<NativeEvent*, nint, void> callback, nint data, delegate* unmanaged[Cdecl]<nint, void> destroy")
            methode.append("Callback callback")
            appel.append("&Callback.Run, callback.Pin(), &Callback.Free")
            del parametres[:2]
        elif t in CS_SIMPLES or enum in ENUMERATIONS or t == "NuiEventType":
            tc = CS_SIMPLES.get(t, "int" if t == "NuiEventType" else enum)
            importes.append(f"{tc} {v}")
            methode.append(f"{tc.split('] ')[-1]} {v}")
            appel.append(v)
        elif t == "const char*":
            importes.append(f"string? {v}")
            methode.append(f"string? {v}")
            appel.append(f"Text({v})")
        elif t in CS_TABLEAUX:
            tc, argument, longueur = CS_TABLEAUX[t]
            importes.append(f"{tc} {v}")
            methode.append(f"{tc} {v}")
            appel.append(argument.format(v))
            suivant = 0 if parametres[0][0] == "size_t" else 1
            assert parametres[suivant][0] == "size_t", f.nom
            parametres[suivant] = ("=", longueur.format(v))
        elif t == "=":
            importes.append("nuint count")
            appel.append(n)
        elif t == "const NuiButtonRole*":
            importes.append(f"ButtonRole[] {v}")
            methode.append(f"ButtonRole[] {v}")
            appel.append(v)
        elif t == "const NuiColor*":
            importes.append(f"Color* {v}")
            methode.append(f"Color? {v}")
            local = f"{v.lstrip('@')}Value"
            avant += f"Color {local} = {v}.GetValueOrDefault(); "
            appel.append(f"{v} is null ? null : &{local}")
        elif t.endswith("*") and (t[:-1] in CS_SIMPLES or t[:-1].removeprefix("Nui") in ENUMERATIONS or t == "NuiRect*"):
            tc = CS_SIMPLES.get(t[:-1], t[3:-1])
            importes.append(tc.replace("] ", "] out ") + f" {v}" if "] " in tc else f"out {tc} {v}")
            sorties.append((tc.split("] ")[-1], v))
            appel.append(f"out {sorties[-1][0]} {v}")
        else:
            assert re.fullmatch(r"(Nui\w+|char)\*", t), (f.nom, t)
            tc = "nint" if t in ("char*", "NuiConnection*") else "ObjectHandle"
            importes.append(f"{tc} {v}")
            methode.append(f"{tc} {v}")
            appel.append(v)
    brut = f"{f.nom}({', '.join(appel)})"
    retour = "int"
    if f.retour == "NuiStatus" and f.nom != "nui_last_error":
        rendu = "void" if not sorties else sorties[0][0] if len(sorties) == 1 else f"({', '.join(t for t, _ in sorties)})"
        noms = ", ".join(n for _, n in sorties)
        corps = f"Check({brut});" + (f" return {noms if len(sorties) == 1 else f'({noms})'};" if sorties else "")
    elif f.retour in ("char*", "const char*"):
        retour, rendu = "nint", "string"
        corps = f"return {'Owned' if f.retour == 'char*' else 'Borrowed'}({brut});"
    elif f.retour == "NuiConnection*":
        retour = rendu = "nint"
        corps = f"return Check({brut});"
    elif f.retour.endswith("*"):
        retour = rendu = "ObjectHandle"
        corps = f"return Check({brut});"
    else:
        retour = {"NuiBool": "bool", "uint32_t": "uint", "void": "void", "NuiStatus": "int"}[f.retour]
        rendu = retour
        corps = f"{'' if rendu == 'void' else 'return '}{brut};"
    return [
        '    [LibraryImport(Library.Name, StringMarshalling = StringMarshalling.Utf8), UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]',
        *(["    [return: MarshalAs(UnmanagedType.Bool)]"] if retour == "bool" else []),
        f"    private static partial {retour} {f.nom}({', '.join(importes)});",
        f"    internal static {rendu} {pascal(f.nom.removeprefix('nui_'))}({', '.join(methode)}) {{ {avant}{corps} }}",
        "",
    ]


def csharp(e: Entete) -> dict:
    enumerees = {c for n in ENUMERATIONS for _, c, _, _ in e.membres(n)}
    abi = [f"// <auto-generated>{AVIS}</auto-generated>", "#nullable enable", "using System.Runtime.CompilerServices;", "using System.Runtime.InteropServices;", ""]
    abi += ["namespace NativeUI;", "", "/// <summary>Interface C, une méthode par fonction.</summary>", "internal static unsafe partial class Abi", "{"]
    abi += [f"    internal const int {pascal(n.removeprefix('NUI_'))} = {v};" for n, (v, _) in e.constantes.items() if n not in enumerees]
    abi.append("")
    for f in e.fonctions:
        abi += csharp_methode(f)
    abi[-1] = "}"
    enums = [f"// <auto-generated>{AVIS}</auto-generated>", "namespace NativeUI;"]
    for nom, (_, role) in ENUMERATIONS.items():
        enums += ["", f"/// <summary>{role}</summary>", f"public enum {nom}", "{"]
        for court, _, valeur, doc in e.membres(nom):
            # Les noms de l'interface C n'ont pas cours en C#.
            doc = re.sub(r"`(nui_|NUI_)\w+`( et `NUI_\w+`)?\.?", "", doc).strip() or "Voir la propriété ou l'événement du même nom."
            enums += [f"    /// <summary>{doc}</summary>", f"    {pascal(court)} = {valeur},"]
        enums.append("}")
    base = "bindings/csharp/NativeUI/"
    return {base + "Abi.g.cs": "\n".join([*abi, ""]), base + "Enums.g.cs": "\n".join([*enums, ""])}


# ── Swift ───────────────────────────────────────────────────────────────


def swift(e: Entete) -> dict:
    """Les énumérations seulement : Swift lit lui-même l'en-tête C."""
    enums = [f"// {AVIS}"]
    for nom, (_, role) in ENUMERATIONS.items():
        enums += ["", f"/// {role}", f"public enum {nom}: Int32, CaseIterable, Sendable {{"]
        for court, _, valeur, doc in e.membres(nom):
            # Les noms de l'interface C n'ont pas cours en Swift.
            doc = re.sub(r"`(nui_|NUI_)\w+`( et `NUI_\w+`)?\.?", "", doc).strip() or "Voir la fonction du même nom."
            cas = camel(court.lower())
            enums += [f"    /// {doc}", f"    case {'`default`' if cas == 'default' else cas} = {valeur}"]
        enums.append("}")
    return {"bindings/swift/NativeUI/Sources/NativeUI/Enums.generated.swift": "\n".join([*enums, ""])}


LANGAGES = [python, java, csharp, swift]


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

//! Les exemples du wiki et du README, compilés un par un :
//! `cargo test --doc -p nativeui-wiki`. Rien d'autre ne se trouve ici.

macro_rules! exemples {
    ($($module:ident: $fichier:literal),* $(,)?) => {
        $(#[doc = include_str!($fichier)] pub mod $module {})*
    };
}

exemples! {
    accessibilite: "rust/accessibilité.md",
    animations: "rust/animations.md",
    apparence: "rust/apparence.md",
    application: "rust/application.md",
    boutons_et_menus: "rust/boutons-et-menus.md",
    capacites_et_erreurs: "rust/capacités-et-erreurs.md",
    conteneurs: "rust/conteneurs.md",
    contrat_des_backends: "rust/contrat-des-backends.md",
    core: "rust/core.md",
    dessin: "rust/dessin.md",
    dialogues: "rust/dialogues.md",
    dispositions: "rust/dispositions.md",
    fenetres_et_navigation: "rust/fenêtres-et-navigation.md",
    images_et_retours: "rust/images-et-retours.md",
    listes_et_arbres: "rust/listes-et-arbres.md",
    mobile: "rust/mobile.md",
    module_donnees: "rust/module-données.md",
    module_espace_de_travail: "rust/module-espace-de-travail.md",
    module_graphiques: "rust/module-graphiques.md",
    methodes_communes: "rust/méthodes-communes.md",
    objets_natifs: "rust/objets-natifs.md",
    outils: "rust/outils.md",
    saisie: "rust/saisie.md",
    services: "rust/services.md",
    styles_et_themes: "rust/styles-et-thèmes.md",
    tests: "rust/tests.md",
    textes: "rust/textes.md",
    threads_et_canaux: "rust/threads-et-canaux.md",
    vues: "rust/vues.md",
    editeur_de_code: "rust/éditeur-de-code.md",
    etat: "rust/état.md",
    accueil: "accueil.md",
    lisez_moi: "../../README.md",
}

/// Les vues et les styles montrés en exemple n'ont ni faute ni attribut inconnu.
#[cfg(test)]
mod essais {
    use nativeui_tooling::{check, document::Document, registry::Registry};

    fn blocs<'a>(texte: &'a str, debut: &str, fin: &str) -> Vec<&'a str> {
        texte.split(debut).skip(1).filter_map(|s| s.split(fin).next()).collect()
    }

    #[test]
    fn vues_et_styles() {
        let registre = Registry::builtin();
        let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut fichiers: Vec<_> = std::fs::read_dir(dossier.join("rust")).unwrap().map(|f| f.unwrap().path()).collect();
        fichiers.push(dossier.join("../../README.md"));
        let (mut vues, mut styles) = (0, 0);
        for f in fichiers {
            // Sous Windows, git écrit les fins de ligne en CRLF.
            let texte = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
            let rust = blocs(&texte, "r#\"", "\"#").into_iter().filter(|b| b.trim_start().starts_with('<'));
            for vue in blocs(&texte, "```xml\n", "```").into_iter().chain(rust) {
                let fautes = check::check_view(&Document::parse(vue.trim()), &registre);
                assert!(fautes.is_empty(), "{} : {fautes:?}", f.display());
                vues += 1;
            }
            for style in blocs(&texte, "```css\n", "```").into_iter().chain(blocs(&texte, "r##\"", "\"##")) {
                let fautes = check::check_style(style);
                assert!(fautes.is_empty(), "{} : {fautes:?}", f.display());
                styles += 1;
            }
        }
        assert!(vues >= 2 && styles >= 2, "{vues} vues et {styles} styles trouvés");
    }
}

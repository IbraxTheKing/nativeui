//! Couleurs de l'éditeur.

use nativeui_platform::Color;

use crate::engine::Severity;
use crate::syntax::TokenKind;

/// Thème : fond, repères et couleur de chaque nature de jeton. Les champs
/// sont publics : partir de [`EditorTheme::light`] ou [`EditorTheme::dark`]
/// et changer ce qu'on veut.
#[derive(Clone, PartialEq, Debug)]
pub struct EditorTheme {
    /// Fond.
    pub background: Color,
    /// Texte.
    pub text: Color,
    /// Numéros de ligne.
    pub line_number: Color,
    /// Numéro de la ligne du curseur.
    pub active_line_number: Color,
    /// Fond de la ligne du curseur.
    pub current_line: Color,
    /// Fond de la sélection.
    pub selection: Color,
    /// Sélection quand l'éditeur n'a pas le focus.
    pub inactive_selection: Color,
    /// Curseur.
    pub caret: Color,
    /// Parenthèses associées.
    pub bracket: Color,
    /// Fond des occurrences d'une recherche.
    pub search_match: Color,
    /// Barre de défilement.
    pub scrollbar: Color,
    /// Annotations de fin de ligne.
    pub annotation: Color,
    /// Erreurs.
    pub error: Color,
    /// Avertissements.
    pub warning: Color,
    /// Informations.
    pub info: Color,
    /// Conseils.
    pub hint: Color,
    /// Commentaires.
    pub comment: Color,
    /// Mots-clés.
    pub keyword: Color,
    /// Chaînes.
    pub string: Color,
    /// Nombres.
    pub number: Color,
    /// Types.
    pub type_name: Color,
    /// Fonctions.
    pub function: Color,
    /// Constantes.
    pub constant: Color,
    /// Attributs.
    pub attribute: Color,
    /// Ponctuation.
    pub punctuation: Color,
}

impl EditorTheme {
    /// Couleurs claires.
    pub fn light(accent: Color) -> Self {
        let text = Color::rgb(0x24, 0x29, 0x2f);
        Self {
            background: Color::rgb(0xff, 0xff, 0xff),
            text,
            line_number: Color::rgb(0x8c, 0x95, 0x9f),
            active_line_number: text,
            current_line: Color::rgba(0, 0, 0, 10),
            selection: accent.with_alpha(70),
            inactive_selection: Color::rgba(0, 0, 0, 28),
            caret: accent,
            bracket: accent.with_alpha(60),
            search_match: Color::rgba(0xff, 0xc8, 0x3d, 110),
            scrollbar: Color::rgba(0, 0, 0, 70),
            annotation: Color::rgb(0x6e, 0x77, 0x81),
            error: Color::rgb(0xcf, 0x22, 0x2e),
            warning: Color::rgb(0xbf, 0x87, 0x00),
            info: Color::rgb(0x09, 0x69, 0xda),
            hint: Color::rgb(0x6e, 0x77, 0x81),
            comment: Color::rgb(0x59, 0x63, 0x6e),
            keyword: Color::rgb(0xcf, 0x22, 0x2e),
            string: Color::rgb(0x0a, 0x30, 0x69),
            number: Color::rgb(0x05, 0x50, 0xae),
            type_name: Color::rgb(0x95, 0x38, 0x00),
            function: Color::rgb(0x82, 0x50, 0xdf),
            constant: Color::rgb(0x05, 0x50, 0xae),
            attribute: Color::rgb(0x11, 0x63, 0x29),
            punctuation: text,
        }
    }

    /// Couleurs sombres.
    pub fn dark(accent: Color) -> Self {
        let text = Color::rgb(0xd4, 0xd8, 0xde);
        Self {
            background: Color::rgb(0x1e, 0x1f, 0x22),
            text,
            line_number: Color::rgb(0x6b, 0x71, 0x7d),
            active_line_number: text,
            current_line: Color::rgba(255, 255, 255, 12),
            selection: accent.with_alpha(100),
            inactive_selection: Color::rgba(255, 255, 255, 30),
            caret: accent.mix(Color::rgb(255, 255, 255), 0.35),
            bracket: accent.with_alpha(90),
            search_match: Color::rgba(0xe3, 0xb3, 0x41, 80),
            scrollbar: Color::rgba(255, 255, 255, 70),
            annotation: Color::rgb(0x86, 0x8d, 0x99),
            error: Color::rgb(0xf8, 0x72, 0x6b),
            warning: Color::rgb(0xe3, 0xb3, 0x41),
            info: Color::rgb(0x6c, 0xb6, 0xff),
            hint: Color::rgb(0x86, 0x8d, 0x99),
            comment: Color::rgb(0x82, 0x89, 0x95),
            keyword: Color::rgb(0xdd, 0x8a, 0x6a),
            string: Color::rgb(0x8f, 0xc2, 0x7c),
            number: Color::rgb(0x6c, 0xc5, 0xce),
            type_name: Color::rgb(0xe0, 0xbb, 0x73),
            function: Color::rgb(0x7f, 0xb7, 0xf5),
            constant: Color::rgb(0xc9, 0x9b, 0xe0),
            attribute: Color::rgb(0xbf, 0xb7, 0x6a),
            punctuation: text,
        }
    }

    /// Couleur d'un élément du langage.
    pub fn token(&self, kind: TokenKind) -> Color {
        match kind {
            TokenKind::Text => self.text,
            TokenKind::Comment => self.comment,
            TokenKind::Keyword => self.keyword,
            TokenKind::String => self.string,
            TokenKind::Number => self.number,
            TokenKind::Type => self.type_name,
            TokenKind::Function => self.function,
            TokenKind::Constant => self.constant,
            TokenKind::Attribute => self.attribute,
            TokenKind::Punctuation => self.punctuation,
        }
    }

    /// Couleur d'une gravité.
    pub fn severity(&self, s: Severity) -> Color {
        match s {
            Severity::Error => self.error,
            Severity::Warning => self.warning,
            Severity::Info => self.info,
            Severity::Hint => self.hint,
        }
    }
}

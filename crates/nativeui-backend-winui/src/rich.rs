//! Texte riche (`WidgetKind::RichText`) : `TextBlock` à `Inlines` (Run,
//! Bold, Italic, Hyperlink) décrit en XAML, chargé par `XamlReader`.
//!
//! Le XAML est produit ici (testable hors Windows) ; `widgets.rs` le charge
//! et le pose dans la bordure du widget.

use nativeui_platform::TextSpan;

pub(crate) const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation""#;

/// Valeur d'attribut XML : les espaces sont gardés, les tabulations et
/// retours encodés.
pub(crate) fn attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\r' => {}
            // XAML : « { » en tête d'attribut serait une extension de balisage.
            '{' if out.is_empty() => out.push_str("{}{"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Adresse acceptée par `Hyperlink.NavigateUri` (URI absolue).
fn navigable(href: &str) -> bool {
    (href.starts_with("https://") || href.starts_with("http://") || href.starts_with("mailto:"))
        && !href.contains(char::is_whitespace)
}

/// `Inlines` des morceaux ; `mono` : famille du code en ligne.
pub(crate) fn inlines(spans: &[TextSpan], mono: &str) -> String {
    let mut out = String::new();
    for s in spans {
        let mut open = String::new();
        let mut close = String::new();
        if let Some(href) = s.link.as_deref().filter(|h| navigable(h)) {
            open.push_str(&format!(r#"<Hyperlink NavigateUri="{}">"#, attr(href)));
            close.insert_str(0, "</Hyperlink>");
        }
        if s.bold {
            open.push_str("<Bold>");
            close.insert_str(0, "</Bold>");
        }
        if s.italic {
            open.push_str("<Italic>");
            close.insert_str(0, "</Italic>");
        }
        if s.strike {
            open.push_str(r#"<Span TextDecorations="Strikethrough">"#);
            close.insert_str(0, "</Span>");
        }
        if s.code {
            // Pas de fond sur un Run : police à chasse fixe et couleur d'accent.
            open.push_str(&format!(
                r#"<Span FontFamily="{}" Foreground="{{ThemeResource TextFillColorSecondaryBrush}}">"#,
                attr(mono)
            ));
            close.insert_str(0, "</Span>");
        }
        out.push_str(&open);
        for (i, line) in s.text.split('\n').enumerate() {
            if i > 0 {
                out.push_str("<LineBreak/>");
            }
            if !line.is_empty() {
                out.push_str(&format!(r#"<Run Text="{}"/>"#, attr(line)));
            }
        }
        out.push_str(&close);
    }
    out
}

/// `TextBlock` complet.
pub(crate) fn text_block(spans: &[TextSpan], mono: &str, wrap: bool, selectable: bool) -> String {
    format!(
        r#"<TextBlock {NS} TextWrapping="{}" IsTextSelectionEnabled="{}">{}</TextBlock>"#,
        if wrap { "Wrap" } else { "NoWrap" },
        if selectable { "True" } else { "False" },
        inlines(spans, mono)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xaml_of_spans() {
        let spans = vec![
            TextSpan::plain("a < b\n  c"),
            TextSpan {
                text: "x".into(),
                bold: true,
                code: true,
                ..Default::default()
            },
            TextSpan {
                text: "lien".into(),
                link: Some("https://e.x/?a=1&b".into()),
                ..Default::default()
            },
            TextSpan {
                text: "rel".into(),
                link: Some("docs/a.md".into()),
                ..Default::default()
            },
        ];
        let x = text_block(&spans, "Cascadia Mono", true, true);
        assert!(
            x.contains(r#"<Run Text="a &lt; b"/><LineBreak/><Run Text="  c"/>"#),
            "{x}"
        );
        assert!(
            x.contains(r#"<Bold><Span FontFamily="Cascadia Mono""#),
            "{x}"
        );
        assert!(
            x.contains(
                r#"<Hyperlink NavigateUri="https://e.x/?a=1&amp;b"><Run Text="lien"/></Hyperlink>"#
            ),
            "{x}"
        );
        // Lien relatif : texte simple (NavigateUri exige une URI absolue).
        assert!(
            x.contains(r#"<Run Text="rel"/>"#) && !x.contains("docs/a.md"),
            "{x}"
        );
        assert!(x.starts_with("<TextBlock xmlns="));
        assert_eq!(attr("{Binding}"), "{}{Binding}");
    }
}

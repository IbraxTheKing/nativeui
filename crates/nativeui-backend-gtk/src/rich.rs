//! Texte riche (`WidgetKind::RichText`) : un `GtkLabel` à balisage Pango,
//! avec retour à la ligne et sélection.

use gtk::prelude::*;
use nativeui_platform::TextSpan;

pub(crate) fn label() -> gtk::Label {
    let l = gtk::Label::new(None);
    l.set_xalign(0.0);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_selectable(true);
    // Une étiquette sélectionnable ne doit pas tout sélectionner quand elle
    // reçoit le focus au clavier.
    l.set_focus_on_click(true);
    l.add_css_class("nui-rich-text");
    l
}

/// Balisage Pango des morceaux (texte échappé).
pub(crate) fn markup(spans: &[TextSpan]) -> String {
    let mono = nativeui_platform::look()
        .mono_font
        .unwrap_or_else(|| "monospace".to_string());
    // Pas de tiret de césure : le texte enveloppé (et surtout le code)
    // doit rester tel qu'il est écrit.
    let mut out = String::from("<span insert_hyphens=\"false\">");
    for s in spans {
        let mut open = String::new();
        let mut close = String::new();
        if let Some(href) = &s.link {
            open.push_str(&format!(
                "<a href=\"{}\">",
                gtk::glib::markup_escape_text(href)
            ));
            close.insert_str(0, "</a>");
        }
        if s.bold {
            open.push_str("<b>");
            close.insert_str(0, "</b>");
        }
        if s.italic {
            open.push_str("<i>");
            close.insert_str(0, "</i>");
        }
        if s.strike {
            open.push_str("<s>");
            close.insert_str(0, "</s>");
        }
        if s.code {
            open.push_str(&format!(
                "<span font_family=\"{}\" size=\"95%\" bgcolor=\"#808080\" bgalpha=\"22%\">",
                gtk::glib::markup_escape_text(&mono)
            ));
            close.insert_str(0, "</span>");
        }
        out.push_str(&open);
        out.push_str(&gtk::glib::markup_escape_text(&s.text));
        out.push_str(&close);
    }
    out.push_str("</span>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_escaped_and_nested() {
        let spans = vec![
            TextSpan::plain("a < b & "),
            TextSpan {
                text: "gras".into(),
                bold: true,
                italic: true,
                ..Default::default()
            },
            TextSpan {
                text: "x".into(),
                link: Some("https://e.x/?a=1&b=2".into()),
                ..Default::default()
            },
        ];
        let m = markup(&spans);
        assert!(m.contains("a &lt; b &amp; <b><i>gras</i></b>"), "{m}");
        assert!(m.starts_with("<span insert_hyphens=\"false\">"), "{m}");
        assert!(
            m.contains("<a href=\"https://e.x/?a=1&amp;b=2\">x</a>"),
            "{m}"
        );
    }
}

//! Dictionnaire de styles NativeUI (équivalent du `style.css` GTK).
//!
//! Uniquement des ressources Fluent existantes, référencées en
//! `{ThemeResource …}` : clair / sombre / contraste élevé suivent le
//! système sans code. Rien n'est émulé.
//!
//! Clés produites :
//! * `Nui.Text.<Style>.<Ton>` (TextBlock) — rampe typographique Fluent ;
//! * `Nui.Icon.<Ton>` (FontIcon) ;
//! * `Nui.Badge.<Ton>` (Border) + `Nui.BadgeText.<Ton>` (TextBlock) ;
//! * `Nui.Card`, `Nui.Card.Acrylic`, `Nui.Card.Clear` (Border) ;
//! * `Nui.Button.*` (Button, dérivés des styles WinUI).
#![cfg_attr(not(windows), allow(dead_code))]

use nativeui_platform::{ButtonStyle, TextStyle, Tone};

pub(crate) const TEXT_STYLES: [TextStyle; 10] = [
    TextStyle::LargeTitle,
    TextStyle::Title,
    TextStyle::Heading,
    TextStyle::Body,
    TextStyle::Caption,
    TextStyle::Numeric,
    TextStyle::Monospace,
    TextStyle::Display,
    TextStyle::Strong,
    TextStyle::Lead,
];

pub(crate) const TONES: [Tone; 6] = [
    Tone::Neutral,
    Tone::Accent,
    Tone::Success,
    Tone::Warning,
    Tone::Error,
    Tone::Dim,
];

pub(crate) fn text_style_name(s: TextStyle) -> &'static str {
    match s {
        TextStyle::LargeTitle => "LargeTitle",
        TextStyle::Title => "Title",
        TextStyle::Heading => "Heading",
        TextStyle::Body => "Body",
        TextStyle::Caption => "Caption",
        TextStyle::Numeric => "Numeric",
        TextStyle::Monospace => "Monospace",
        TextStyle::Display => "Display",
        TextStyle::Strong => "Strong",
        TextStyle::Lead => "Lead",
    }
}

pub(crate) fn tone_name(t: Tone) -> &'static str {
    match t {
        Tone::Neutral => "Neutral",
        Tone::Accent => "Accent",
        Tone::Success => "Success",
        Tone::Warning => "Warning",
        Tone::Error => "Error",
        Tone::Dim => "Dim",
    }
}

pub(crate) fn text_key(s: TextStyle, t: Tone) -> String {
    format!("Nui.Text.{}.{}", text_style_name(s), tone_name(t))
}

pub(crate) fn icon_key(t: Tone) -> Option<String> {
    (t != Tone::Neutral).then(|| format!("Nui.Icon.{}", tone_name(t)))
}

pub(crate) fn badge_keys(t: Tone) -> (String, String) {
    (
        format!("Nui.Badge.{}", tone_name(t)),
        format!("Nui.BadgeText.{}", tone_name(t)),
    )
}

/// `None` = style par défaut de WinUI.
pub(crate) fn button_key(s: ButtonStyle, checked: bool) -> Option<&'static str> {
    match (s, checked) {
        (ButtonStyle::Accent, _) => Some("AccentButtonStyle"),
        (ButtonStyle::Flat, false) => Some("Nui.Button.Flat"),
        (ButtonStyle::Flat, true) => Some("Nui.Button.Flat.Checked"),
        (ButtonStyle::Destructive, _) => Some("Nui.Button.Destructive"),
        // Pas de verre sous Windows : bouton standard.
        (ButtonStyle::Standard | ButtonStyle::Glass, true) => Some("Nui.Button.Checked"),
        (ButtonStyle::Standard | ButtonStyle::Glass, false) => None,
        (ButtonStyle::Link, _) => Some("Nui.Button.Link"),
        (ButtonStyle::Tonal, false) => Some("Nui.Button.Tonal"),
        (ButtonStyle::Tonal, true) => Some("Nui.Button.Checked"),
    }
}

/// Pinceau de premier plan Fluent d'un ton (`None` = hérité).
pub(crate) fn tone_foreground(t: Tone) -> Option<&'static str> {
    match t {
        Tone::Neutral => None,
        Tone::Accent => Some("AccentTextFillColorPrimaryBrush"),
        Tone::Success => Some("SystemFillColorSuccessBrush"),
        Tone::Warning => Some("SystemFillColorCautionBrush"),
        Tone::Error => Some("SystemFillColorCriticalBrush"),
        Tone::Dim => Some("TextFillColorSecondaryBrush"),
    }
}

fn badge_colors(t: Tone) -> (&'static str, &'static str) {
    match t {
        Tone::Neutral => (
            "SystemFillColorNeutralBackgroundBrush",
            "TextFillColorPrimaryBrush",
        ),
        Tone::Accent => (
            "AccentFillColorDefaultBrush",
            "TextOnAccentFillColorPrimaryBrush",
        ),
        Tone::Success => (
            "SystemFillColorSuccessBackgroundBrush",
            "SystemFillColorSuccessBrush",
        ),
        Tone::Warning => (
            "SystemFillColorCautionBackgroundBrush",
            "SystemFillColorCautionBrush",
        ),
        Tone::Error => (
            "SystemFillColorCriticalBackgroundBrush",
            "SystemFillColorCriticalBrush",
        ),
        Tone::Dim => (
            "SystemFillColorNeutralBackgroundBrush",
            "TextFillColorSecondaryBrush",
        ),
    }
}

/// Rampe typographique Fluent (taille, interlignage, graisse).
fn ramp(s: TextStyle) -> (u32, u32, &'static str, Option<&'static str>) {
    match s {
        TextStyle::LargeTitle => (28, 36, "SemiBold", None),
        TextStyle::Title => (20, 28, "SemiBold", None),
        TextStyle::Heading => (14, 20, "SemiBold", None),
        TextStyle::Body => (14, 20, "Normal", None),
        TextStyle::Caption => (12, 16, "Normal", None),
        TextStyle::Numeric => (28, 36, "SemiBold", None),
        TextStyle::Monospace => (14, 20, "Normal", Some("Cascadia Mono, Consolas")),
        // Display de la rampe Fluent (température d'une salle, cadran).
        TextStyle::Display => (40, 52, "SemiBold", None),
        TextStyle::Strong => (14, 20, "SemiBold", None),
        TextStyle::Lead => (24, 32, "Normal", None),
    }
}

const HEADER: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">"#;

/// Styles sans gabarit (TextBlock, FontIcon, Border) : aucune dépendance
/// aux ressources WinUI au chargement.
pub(crate) fn base_dictionary() -> String {
    let mut x = String::from(HEADER);
    for s in TEXT_STYLES {
        let (size, line, weight, family) = ramp(s);
        for t in TONES {
            x.push_str(&format!(
                r#"<Style x:Key="{}" TargetType="TextBlock">"#,
                text_key(s, t)
            ));
            x.push_str(&format!(r#"<Setter Property="FontSize" Value="{size}"/><Setter Property="LineHeight" Value="{line}"/><Setter Property="FontWeight" Value="{weight}"/><Setter Property="TextWrapping" Value="NoWrap"/>"#));
            if let Some(f) = family {
                x.push_str(&format!(r#"<Setter Property="FontFamily" Value="{f}"/>"#));
            }
            if s == TextStyle::Numeric || s == TextStyle::Display {
                x.push_str(r#"<Setter Property="TextLineBounds" Value="Tight"/>"#);
            }
            if let Some(b) = tone_foreground(t) {
                x.push_str(&format!(
                    r#"<Setter Property="Foreground" Value="{{ThemeResource {b}}}"/>"#
                ));
            }
            x.push_str("</Style>");
        }
    }
    for t in TONES {
        if let (Some(k), Some(b)) = (icon_key(t), tone_foreground(t)) {
            x.push_str(&format!(
                r#"<Style x:Key="{k}" TargetType="FontIcon"><Setter Property="Foreground" Value="{{ThemeResource {b}}}"/></Style>"#
            ));
        }
        let (border, text) = badge_keys(t);
        let (bg, fg) = badge_colors(t);
        x.push_str(&format!(
            r#"<Style x:Key="{border}" TargetType="Border"><Setter Property="Background" Value="{{ThemeResource {bg}}}"/><Setter Property="CornerRadius" Value="10"/><Setter Property="Padding" Value="8,2,8,3"/><Setter Property="HorizontalAlignment" Value="Left"/><Setter Property="VerticalAlignment" Value="Center"/></Style>"#
        ));
        x.push_str(&format!(
            r#"<Style x:Key="{text}" TargetType="TextBlock"><Setter Property="FontSize" Value="12"/><Setter Property="FontWeight" Value="SemiBold"/><Setter Property="Foreground" Value="{{ThemeResource {fg}}}"/></Style>"#
        ));
    }
    x.push_str(r#"<Style x:Key="Nui.Card" TargetType="Border"><Setter Property="Background" Value="{ThemeResource CardBackgroundFillColorDefaultBrush}"/><Setter Property="BorderBrush" Value="{ThemeResource CardStrokeColorDefaultBrush}"/><Setter Property="BorderThickness" Value="1"/><Setter Property="CornerRadius" Value="8"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Card.Acrylic" TargetType="Border"><Setter Property="Background" Value="{ThemeResource AcrylicInAppFillColorDefaultBrush}"/><Setter Property="BorderBrush" Value="{ThemeResource SurfaceStrokeColorDefaultBrush}"/><Setter Property="BorderThickness" Value="1"/><Setter Property="CornerRadius" Value="8"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Card.Clear" TargetType="Border"><Setter Property="Background" Value="Transparent"/><Setter Property="BorderThickness" Value="0"/><Setter Property="CornerRadius" Value="8"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Divider" TargetType="Border"><Setter Property="Background" Value="{ThemeResource DividerStrokeColorDefaultBrush}"/></Style>"#);
    x.push_str("</ResourceDictionary>");
    x
}

/// Styles de boutons dérivés des styles WinUI (`BasedOn`). Chargés
/// séparément : si une version de WinUI ne connaît pas une clé de base, les
/// boutons gardent simplement le style standard.
pub(crate) fn button_dictionary() -> String {
    let mut x = String::from(HEADER);
    x.push_str(r#"<Style x:Key="Nui.Button.Flat" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"><Setter Property="Background" Value="Transparent"/><Setter Property="BorderBrush" Value="Transparent"/><Setter Property="HorizontalContentAlignment" Value="Left"/><Setter Property="Padding" Value="10,6,10,6"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Button.Flat.Checked" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"><Setter Property="Background" Value="{ThemeResource SubtleFillColorSecondaryBrush}"/><Setter Property="BorderBrush" Value="Transparent"/><Setter Property="HorizontalContentAlignment" Value="Left"/><Setter Property="Padding" Value="10,6,10,6"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.ListItem.Compact" TargetType="ListViewItem" BasedOn="{StaticResource DefaultListViewItemStyle}"><Setter Property="MinHeight" Value="28"/><Setter Property="Padding" Value="12,0,12,0"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Button.Checked" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"><Setter Property="Background" Value="{ThemeResource SubtleFillColorSecondaryBrush}"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Button.Link" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"><Setter Property="Background" Value="Transparent"/><Setter Property="BorderBrush" Value="Transparent"/><Setter Property="Foreground" Value="{ThemeResource AccentTextFillColorPrimaryBrush}"/><Setter Property="Padding" Value="4,2,4,2"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Button.Tonal" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"><Setter Property="Background" Value="{ThemeResource SubtleFillColorSecondaryBrush}"/><Setter Property="BorderBrush" Value="Transparent"/></Style>"#);
    x.push_str(r#"<Style x:Key="Nui.Button.Destructive" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"><Setter Property="Foreground" Value="{ThemeResource SystemFillColorCriticalBrush}"/></Style>"#);
    x.push_str("</ResourceDictionary>");
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_are_well_formed() {
        for d in [base_dictionary(), button_dictionary()] {
            assert!(d.starts_with("<ResourceDictionary"));
            assert!(d.ends_with("</ResourceDictionary>"));
            assert_eq!(d.matches("<Style ").count(), d.matches("</Style>").count());
        }
        let base = base_dictionary();
        for s in TEXT_STYLES {
            for t in TONES {
                assert!(base.contains(&format!("x:Key=\"{}\"", text_key(s, t))));
            }
        }
    }
}

/// Couleur d'accent de l'application : les teintes `SystemAccentColor*` et
/// les pinceaux d'accent de WinUI (thèmes clair et sombre), comme quand on
/// les redéfinit dans App.xaml. Les dérivées suivent la règle de Windows :
/// plus claires vers le blanc, plus sombres vers le noir.
pub(crate) fn accent_dictionary(c: nativeui_platform::Color) -> String {
    use nativeui_platform::Color;
    let hex = |c: Color| format!("#{:02X}{:02X}{:02X}{:02X}", c.a, c.r, c.g, c.b);
    let white = Color::rgb(255, 255, 255);
    let black = Color::rgb(0, 0, 0);
    let base = c.with_alpha(255);
    let l1 = base.mix(white, 0.25);
    let l2 = base.mix(white, 0.45);
    let l3 = base.mix(white, 0.65);
    let d1 = base.mix(black, 0.2);
    let d2 = base.mix(black, 0.4);
    let d3 = base.mix(black, 0.6);
    let brushes = |fill: Color, text: Color, text2: Color| {
        format!(
            r#"<SolidColorBrush x:Key="AccentFillColorDefaultBrush" Color="{f}"/>
<SolidColorBrush x:Key="AccentFillColorSecondaryBrush" Color="{f}" Opacity="0.9"/>
<SolidColorBrush x:Key="AccentFillColorTertiaryBrush" Color="{f}" Opacity="0.8"/>
<SolidColorBrush x:Key="AccentFillColorSelectedTextBackgroundBrush" Color="{b}"/>
<SolidColorBrush x:Key="AccentTextFillColorPrimaryBrush" Color="{t}"/>
<SolidColorBrush x:Key="AccentTextFillColorSecondaryBrush" Color="{t2}"/>
<SolidColorBrush x:Key="AccentTextFillColorTertiaryBrush" Color="{f}"/>
<SolidColorBrush x:Key="SystemControlHighlightAccentBrush" Color="{b}"/>
<SolidColorBrush x:Key="SystemControlForegroundAccentBrush" Color="{f}"/>
<SolidColorBrush x:Key="SystemControlHighlightAltAccentBrush" Color="{f}"/>
<SolidColorBrush x:Key="NavigationViewSelectionIndicatorForeground" Color="{f}"/>"#,
            f = hex(fill),
            t = hex(text),
            t2 = hex(text2),
            b = hex(base)
        )
    };
    format!(
        r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
<Color x:Key="SystemAccentColor">{b}</Color>
<Color x:Key="SystemAccentColorLight1">{l1}</Color>
<Color x:Key="SystemAccentColorLight2">{l2}</Color>
<Color x:Key="SystemAccentColorLight3">{l3}</Color>
<Color x:Key="SystemAccentColorDark1">{d1}</Color>
<Color x:Key="SystemAccentColorDark2">{d2}</Color>
<Color x:Key="SystemAccentColorDark3">{d3}</Color>
<ResourceDictionary.ThemeDictionaries>
<ResourceDictionary x:Key="Light">{light}</ResourceDictionary>
<ResourceDictionary x:Key="Dark">{dark}</ResourceDictionary>
</ResourceDictionary.ThemeDictionaries>
</ResourceDictionary>"#,
        b = hex(base),
        l1 = hex(l1),
        l2 = hex(l2),
        l3 = hex(l3),
        d1 = hex(d1),
        d2 = hex(d2),
        d3 = hex(d3),
        light = brushes(d1, d2, d3),
        dark = brushes(l2, l3, l3),
    )
}

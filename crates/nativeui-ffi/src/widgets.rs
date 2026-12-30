//! Réglages communs à tous les widgets, puis widgets un par un.

use std::ffi::c_char;

use nativeui::{
    Badge, CheckBox, ComboBox, DatePicker, Icon, ImageView, InfoBar, Label, LineEdit, ListItem, ListWidget, NumberField, ProgressBar, PushButton,
    SegmentedControl, Separator, Slider, Spinner, Switch, TextEdit, WidgetExt,
};

use crate::registry::{self, get, opt, register, Choice, Object};
use crate::status::{err, invalid, pointer, status, NuiStatus, NUI_ERROR_INVALID_STATE};
use crate::text::{give, opt_text, put, slice, text, texts};
use crate::types::*;

// ── Tous les widgets ──────────────────────────────────────────────────────

/// Montre ou cache le widget.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_visible(widget: *mut NuiWidget, visible: NuiBool) -> NuiStatus {
    status(|| {
        get(widget)?.set_visible(visible != 0);
        Ok(())
    })
}

/// Active ou grise le widget.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_enabled(widget: *mut NuiWidget, enabled: NuiBool) -> NuiStatus {
    status(|| {
        get(widget)?.set_enabled(enabled != 0);
        Ok(())
    })
}

/// Bulle d'aide.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_tooltip(widget: *mut NuiWidget, tooltip: *const c_char) -> NuiStatus {
    status(|| {
        get(widget)?.set_tool_tip(&text(tooltip, "tooltip")?);
        Ok(())
    })
}

/// Marges extérieures, en pixels.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_margins(widget: *mut NuiWidget, top: i32, right: i32, bottom: i32, left: i32) -> NuiStatus {
    status(|| {
        get(widget)?.set_contents_margins(left, top, right, bottom);
        Ok(())
    })
}

/// Prend la place libre, en largeur et en hauteur.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_expand(widget: *mut NuiWidget, horizontal: NuiBool, vertical: NuiBool) -> NuiStatus {
    status(|| {
        let w = get(widget)?;
        w.set_hexpand(horizontal != 0);
        w.set_vexpand(vertical != 0);
        Ok(())
    })
}

/// Place dans l'espace donné par la disposition.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_align(widget: *mut NuiWidget, horizontal: NuiAlign, vertical: NuiAlign) -> NuiStatus {
    status(|| {
        get(widget)?.set_alignment(align(horizontal)?, align(vertical)?);
        Ok(())
    })
}

/// Taille minimale, en pixels ; -1 : celle du système.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_minimum_size(widget: *mut NuiWidget, width: i32, height: i32) -> NuiStatus {
    status(|| {
        get(widget)?.set_minimum_size(width, height);
        Ok(())
    })
}

/// Largeur maximale, en pixels ; -1 : aucune.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_maximum_width(widget: *mut NuiWidget, width: i32) -> NuiStatus {
    status(|| {
        get(widget)?.set_maximum_width(width);
        Ok(())
    })
}

/// Opacité, de 0 à 1.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_opacity(widget: *mut NuiWidget, opacity: f64) -> NuiStatus {
    status(|| {
        get(widget)?.set_opacity(opacity.clamp(0.0, 1.0));
        Ok(())
    })
}

/// Couleur du texte ou de l'icône ; NULL : celle du système.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_foreground(widget: *mut NuiWidget, foreground: *const NuiColor) -> NuiStatus {
    status(|| {
        get(widget)?.set_foreground(color(foreground));
        Ok(())
    })
}

/// Couleur du fond ; NULL : celle du système.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_background(widget: *mut NuiWidget, background: *const NuiColor) -> NuiStatus {
    status(|| {
        get(widget)?.set_background(color(background));
        Ok(())
    })
}

/// Rayon des coins, en pixels.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_corner_radius(widget: *mut NuiWidget, pixels: i32) -> NuiStatus {
    status(|| {
        get(widget)?.set_corner_radius(pixels);
        Ok(())
    })
}

/// Matériau du fond. Le système prend le plus proche de ceux qu'il a.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_material(widget: *mut NuiWidget, wanted: NuiMaterial) -> NuiStatus {
    status(|| {
        get(widget)?.set_material(material(wanted)?);
        Ok(())
    })
}

/// Nom du widget dans les feuilles de style (`#nom`).
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_name(widget: *mut NuiWidget, name: *const c_char) -> NuiStatus {
    status(|| {
        get(widget)?.set_object_name(&text(name, "name")?);
        Ok(())
    })
}

/// Ajoute ou retire une classe de style (`.classe`).
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_class(widget: *mut NuiWidget, class_name: *const c_char, on: NuiBool) -> NuiStatus {
    status(|| {
        get(widget)?.set_class(&text(class_name, "class_name")?, on != 0);
        Ok(())
    })
}

/// Style propre à ce widget : « margin: 4; tone: dim ».
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_style(widget: *mut NuiWidget, style: *const c_char) -> NuiStatus {
    status(|| {
        let (w, style) = (get(widget)?, text(style, "style")?);
        match w.set_inline_style(&style) {
            Ok(()) => Ok(()),
            Err(e) => invalid(format!("style {style:?} : {e}")),
        }
    })
}

/// Donne le focus clavier au widget.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_focus(widget: *mut NuiWidget) -> NuiStatus {
    status(|| {
        get(widget)?.set_focus();
        Ok(())
    })
}

/// Le focus clavier est-il dans le widget ou son contenu ?
#[no_mangle]
pub unsafe extern "C" fn nui_widget_has_focus(widget: *mut NuiWidget, result: *mut NuiBool) -> NuiStatus {
    status(|| {
        let w = get(widget)?;
        put(result, || Ok(w.has_focus().into()))
    })
}

/// Place du widget dans sa fenêtre. `NUI_ERROR_INVALID_STATE` s'il n'est pas
/// affiché.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_bounds(widget: *mut NuiWidget, result: *mut NuiRect) -> NuiStatus {
    status(|| {
        let w = get(widget)?;
        put(result, || match w.bounds()? {
            Some(r) => Ok(NuiRect { x: r.x, y: r.y, width: r.width, height: r.height }),
            None => err(NUI_ERROR_INVALID_STATE, "widget non affiché"),
        })
    })
}

/// Nom lu par les lecteurs d'écran (bouton à icône seule).
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_accessible_name(widget: *mut NuiWidget, name: *const c_char) -> NuiStatus {
    status(|| {
        get(widget)?.set_accessible_name(&text(name, "name")?);
        Ok(())
    })
}

/// Description lue après le nom.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_accessible_description(widget: *mut NuiWidget, description: *const c_char) -> NuiStatus {
    status(|| {
        get(widget)?.set_accessible_description(&text(description, "description")?);
        Ok(())
    })
}

/// Rôle pour les lecteurs d'écran. À donner avant l'affichage.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_accessible_role(widget: *mut NuiWidget, role: NuiAccessibleRole) -> NuiStatus {
    status(|| {
        get(widget)?.set_accessible_role(accessible_role(role)?);
        Ok(())
    })
}

/// `label` nomme ce widget pour les lecteurs d'écran.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_accessible_label(widget: *mut NuiWidget, label: *mut NuiWidget) -> NuiStatus {
    status(|| {
        let (w, label) = (get(widget)?, get(label)?);
        w.set_accessible_labelled_by(&label);
        Ok(())
    })
}

/// Menu du clic droit ; NULL l'enlève. Le choix émet `NUI_EVENT_ACTION` sur le
/// widget. Le menu est copié.
#[no_mangle]
pub unsafe extern "C" fn nui_widget_set_context_menu(widget: *mut NuiWidget, menu: *mut NuiMenu) -> NuiStatus {
    status(|| {
        let (w, menu) = (get(widget)?, opt(menu)?);
        w.set_context_menu(menu.map(|m| m.borrow().clone()));
        Ok(())
    })
}

// ── Texte ─────────────────────────────────────────────────────────────────

/// Crée un texte.
#[no_mangle]
pub unsafe extern "C" fn nui_label_create(content: *const c_char) -> *mut NuiLabel {
    pointer(|| {
        registry::ready()?;
        register(Object::Label(Label::new(&text(content, "content")?)))
    })
}

/// Change le texte.
#[no_mangle]
pub unsafe extern "C" fn nui_label_set_text(label: *mut NuiLabel, content: *const c_char) -> NuiStatus {
    status(|| {
        get(label)?.set_text(text(content, "content")?);
        Ok(())
    })
}

/// Texte affiché. À libérer par `nui_string_free`.
#[no_mangle]
pub unsafe extern "C" fn nui_label_text(label: *mut NuiLabel) -> *mut c_char {
    pointer(|| {
        Ok(give(&get(label)?.text()))
    })
}

/// Rôle typographique.
#[no_mangle]
pub unsafe extern "C" fn nui_label_set_style(label: *mut NuiLabel, style: NuiTextStyle) -> NuiStatus {
    status(|| {
        get(label)?.set_text_style(text_style(style)?);
        Ok(())
    })
}

/// Couleur, selon le sens du texte.
#[no_mangle]
pub unsafe extern "C" fn nui_label_set_tone(label: *mut NuiLabel, label_tone: NuiTone) -> NuiStatus {
    status(|| {
        get(label)?.set_tone(tone(label_tone)?);
        Ok(())
    })
}

/// Autorise le texte à passer à la ligne.
#[no_mangle]
pub unsafe extern "C" fn nui_label_set_wrap(label: *mut NuiLabel, wrap: NuiBool) -> NuiStatus {
    status(|| {
        get(label)?.set_word_wrap(wrap != 0);
        Ok(())
    })
}

/// Coupe le texte par « … » quand la place manque.
#[no_mangle]
pub unsafe extern "C" fn nui_label_set_elided(label: *mut NuiLabel, elided: NuiBool) -> NuiStatus {
    status(|| {
        get(label)?.set_elided(elided != 0);
        Ok(())
    })
}

// ── Bouton ────────────────────────────────────────────────────────────────

/// Crée un bouton. Clic : `NUI_EVENT_CLICKED`.
#[no_mangle]
pub unsafe extern "C" fn nui_button_create(content: *const c_char) -> *mut NuiButton {
    pointer(|| {
        registry::ready()?;
        register(Object::Button(PushButton::new(&text(content, "content")?)))
    })
}

/// Change le texte. Vide : l'icône seule ; donner alors un nom accessible.
#[no_mangle]
pub unsafe extern "C" fn nui_button_set_text(button: *mut NuiButton, content: *const c_char) -> NuiStatus {
    status(|| {
        get(button)?.set_text(text(content, "content")?);
        Ok(())
    })
}

/// Change l'icône, par son nom commun (« save », « folder-open »).
#[no_mangle]
pub unsafe extern "C" fn nui_button_set_icon(button: *mut NuiButton, icon_name: *const c_char) -> NuiStatus {
    status(|| {
        let b = get(button)?;
        match icon(icon_name)? {
            Some(i) => b.set_icon(i),
            None => return invalid("icône : nom obligatoire"),
        }
        Ok(())
    })
}

/// Change l'apparence.
#[no_mangle]
pub unsafe extern "C" fn nui_button_set_style(button: *mut NuiButton, style: NuiButtonStyle) -> NuiStatus {
    status(|| {
        get(button)?.set_style(button_style(style)?);
        Ok(())
    })
}

/// État enfoncé.
#[no_mangle]
pub unsafe extern "C" fn nui_button_set_checked(button: *mut NuiButton, checked: NuiBool) -> NuiStatus {
    status(|| {
        get(button)?.set_checked(checked != 0);
        Ok(())
    })
}

/// Fait ouvrir un menu par le bouton ; NULL l'enlève. Le choix émet
/// `NUI_EVENT_ACTION` sur le bouton. Le menu est copié.
#[no_mangle]
pub unsafe extern "C" fn nui_button_set_menu(button: *mut NuiButton, menu: *mut NuiMenu) -> NuiStatus {
    status(|| {
        let (b, menu) = (get(button)?, opt(menu)?);
        nativeui::set_button_menu(&b, menu.map(|m| m.borrow().clone()));
        Ok(())
    })
}

// ── Saisie de texte ───────────────────────────────────────────────────────

/// Sorte de champ de saisie.
pub type NuiLineEditKind = i32;
/// Texte ordinaire.
pub const NUI_LINE_EDIT_TEXT: NuiLineEditKind = 0;
/// Mot de passe, masqué.
pub const NUI_LINE_EDIT_PASSWORD: NuiLineEditKind = 1;
/// Recherche.
pub const NUI_LINE_EDIT_SEARCH: NuiLineEditKind = 2;

/// Crée un champ d'une ligne. Saisie : `NUI_EVENT_TEXT_CHANGED` ; touche Entrée :
/// `NUI_EVENT_ACTIVATED`.
#[no_mangle]
pub unsafe extern "C" fn nui_line_edit_create(kind: NuiLineEditKind) -> *mut NuiLineEdit {
    pointer(|| {
        registry::ready()?;
        register(Object::LineEdit(match kind {
            NUI_LINE_EDIT_TEXT => LineEdit::new(),
            NUI_LINE_EDIT_PASSWORD => LineEdit::password(),
            NUI_LINE_EDIT_SEARCH => LineEdit::search(),
            _ => return invalid(format!("NuiLineEditKind inconnu : {kind}")),
        }))
    })
}

/// Change le texte.
#[no_mangle]
pub unsafe extern "C" fn nui_line_edit_set_text(edit: *mut NuiLineEdit, content: *const c_char) -> NuiStatus {
    status(|| {
        get(edit)?.set_text(text(content, "content")?);
        Ok(())
    })
}

/// Texte saisi. À libérer par `nui_string_free`.
#[no_mangle]
pub unsafe extern "C" fn nui_line_edit_text(edit: *mut NuiLineEdit) -> *mut c_char {
    pointer(|| {
        Ok(give(&get(edit)?.text()))
    })
}

/// Texte montré quand le champ est vide.
#[no_mangle]
pub unsafe extern "C" fn nui_line_edit_set_placeholder(edit: *mut NuiLineEdit, content: *const c_char) -> NuiStatus {
    status(|| {
        get(edit)?.set_placeholder_text(&text(content, "content")?);
        Ok(())
    })
}

/// Crée une zone de texte de plusieurs lignes. Saisie :
/// `NUI_EVENT_TEXT_CHANGED`. `code` : chasse fixe.
#[no_mangle]
pub unsafe extern "C" fn nui_text_edit_create(code: NuiBool) -> *mut NuiTextEdit {
    pointer(|| {
        registry::ready()?;
        register(Object::TextEdit(if code != 0 { TextEdit::code() } else { TextEdit::new() }))
    })
}

/// Change le texte.
#[no_mangle]
pub unsafe extern "C" fn nui_text_edit_set_text(edit: *mut NuiTextEdit, content: *const c_char) -> NuiStatus {
    status(|| {
        get(edit)?.set_plain_text(text(content, "content")?);
        Ok(())
    })
}

/// Texte complet. À libérer par `nui_string_free`.
#[no_mangle]
pub unsafe extern "C" fn nui_text_edit_text(edit: *mut NuiTextEdit) -> *mut c_char {
    pointer(|| {
        Ok(give(&get(edit)?.to_plain_text()))
    })
}

/// Retour à la ligne automatique (oui par défaut).
#[no_mangle]
pub unsafe extern "C" fn nui_text_edit_set_wrap(edit: *mut NuiTextEdit, wrap: NuiBool) -> NuiStatus {
    status(|| {
        get(edit)?.set_wrap(wrap != 0);
        Ok(())
    })
}

// ── Oui ou non ────────────────────────────────────────────────────────────

/// Crée une case à cocher : `NUI_EVENT_TOGGLED`.
#[no_mangle]
pub unsafe extern "C" fn nui_check_box_create(content: *const c_char, checked: NuiBool) -> *mut NuiCheckBox {
    pointer(|| {
        registry::ready()?;
        register(Object::CheckBox(CheckBox::new(&text(content, "content")?, checked != 0)))
    })
}

/// Change le texte.
#[no_mangle]
pub unsafe extern "C" fn nui_check_box_set_text(check_box: *mut NuiCheckBox, content: *const c_char) -> NuiStatus {
    status(|| {
        get(check_box)?.set_text(&text(content, "content")?);
        Ok(())
    })
}

/// Coche ou décoche.
#[no_mangle]
pub unsafe extern "C" fn nui_check_box_set_checked(check_box: *mut NuiCheckBox, checked: NuiBool) -> NuiStatus {
    status(|| {
        get(check_box)?.set_checked(checked != 0);
        Ok(())
    })
}

/// La case est-elle cochée ?
#[no_mangle]
pub unsafe extern "C" fn nui_check_box_is_checked(check_box: *mut NuiCheckBox, result: *mut NuiBool) -> NuiStatus {
    status(|| {
        let w = get(check_box)?;
        put(result, || Ok(w.is_checked().into()))
    })
}

/// Crée un interrupteur : `NUI_EVENT_TOGGLED`.
#[no_mangle]
pub unsafe extern "C" fn nui_switch_create(checked: NuiBool) -> *mut NuiSwitch {
    pointer(|| {
        registry::ready()?;
        register(Object::Switch(Switch::new(checked != 0)))
    })
}

/// Allume ou éteint.
#[no_mangle]
pub unsafe extern "C" fn nui_switch_set_checked(switch_: *mut NuiSwitch, checked: NuiBool) -> NuiStatus {
    status(|| {
        get(switch_)?.set_checked(checked != 0);
        Ok(())
    })
}

/// L'interrupteur est-il allumé ?
#[no_mangle]
pub unsafe extern "C" fn nui_switch_is_checked(switch_: *mut NuiSwitch, result: *mut NuiBool) -> NuiStatus {
    status(|| {
        let w = get(switch_)?;
        put(result, || Ok(w.is_checked().into()))
    })
}

// ── Nombres ───────────────────────────────────────────────────────────────

fn check_range(min: f64, max: f64, step: f64) -> crate::status::Res<()> {
    if min.is_finite() && max.is_finite() && min <= max && step.is_finite() && step > 0.0 {
        Ok(())
    } else {
        invalid(format!("plage {min} à {max}, pas {step}"))
    }
}

/// Crée un curseur : `NUI_EVENT_VALUE_CHANGED`.
#[no_mangle]
pub unsafe extern "C" fn nui_slider_create(min: f64, max: f64, step: f64) -> *mut NuiSlider {
    pointer(|| {
        registry::ready()?;
        check_range(min, max, step)?;
        register(Object::Slider(Slider::new(min, max, step)))
    })
}

/// Change les bornes et le pas.
#[no_mangle]
pub unsafe extern "C" fn nui_slider_set_range(slider: *mut NuiSlider, min: f64, max: f64, step: f64) -> NuiStatus {
    status(|| {
        let w = get(slider)?;
        check_range(min, max, step)?;
        w.set_range(min, max, step);
        Ok(())
    })
}

/// Change la valeur.
#[no_mangle]
pub unsafe extern "C" fn nui_slider_set_value(slider: *mut NuiSlider, value: f64) -> NuiStatus {
    status(|| {
        get(slider)?.set_value(value);
        Ok(())
    })
}

/// Valeur courante.
#[no_mangle]
pub unsafe extern "C" fn nui_slider_value(slider: *mut NuiSlider, result: *mut f64) -> NuiStatus {
    status(|| {
        let w = get(slider)?;
        put(result, || Ok(w.value()))
    })
}

/// Crée un champ numérique : `NUI_EVENT_VALUE_CHANGED`.
#[no_mangle]
pub unsafe extern "C" fn nui_number_field_create(min: f64, max: f64, step: f64) -> *mut NuiNumberField {
    pointer(|| {
        registry::ready()?;
        check_range(min, max, step)?;
        register(Object::NumberField(NumberField::new(min, max, step)))
    })
}

/// Change les bornes et le pas.
#[no_mangle]
pub unsafe extern "C" fn nui_number_field_set_range(field: *mut NuiNumberField, min: f64, max: f64, step: f64) -> NuiStatus {
    status(|| {
        let w = get(field)?;
        check_range(min, max, step)?;
        w.set_range(min, max, step);
        Ok(())
    })
}

/// Change la valeur.
#[no_mangle]
pub unsafe extern "C" fn nui_number_field_set_value(field: *mut NuiNumberField, value: f64) -> NuiStatus {
    status(|| {
        get(field)?.set_value(value);
        Ok(())
    })
}

/// Valeur courante.
#[no_mangle]
pub unsafe extern "C" fn nui_number_field_value(field: *mut NuiNumberField, result: *mut f64) -> NuiStatus {
    status(|| {
        let w = get(field)?;
        put(result, || Ok(w.value()))
    })
}

/// Nombre de décimales affichées.
#[no_mangle]
pub unsafe extern "C" fn nui_number_field_set_digits(field: *mut NuiNumberField, digits: u32) -> NuiStatus {
    status(|| {
        get(field)?.set_digits(digits);
        Ok(())
    })
}

// ── Choix ─────────────────────────────────────────────────────────────────

/// Présentation d'un choix.
pub type NuiChoiceKind = i32;
/// Liste déroulante.
pub const NUI_CHOICE_COMBO: NuiChoiceKind = 0;
/// Segments, tous visibles.
pub const NUI_CHOICE_SEGMENTED: NuiChoiceKind = 1;

/// Crée un choix parmi des textes : `NUI_EVENT_SELECTION_CHANGED`. Rien n'est
/// choisi au départ.
#[no_mangle]
pub unsafe extern "C" fn nui_choice_create(kind: NuiChoiceKind, items: *const *const c_char, count: usize) -> *mut NuiChoice {
    pointer(|| {
        registry::ready()?;
        let items = texts(items, count, "items")?;
        let items: Vec<&str> = items.iter().map(String::as_str).collect();
        register(Object::Choice(match kind {
            NUI_CHOICE_COMBO => Choice::Combo(ComboBox::new(&items)),
            NUI_CHOICE_SEGMENTED => Choice::Segmented(SegmentedControl::new(&items)),
            _ => return invalid(format!("NuiChoiceKind inconnu : {kind}")),
        }))
    })
}

/// Remplace les textes. Plus rien n'est choisi.
#[no_mangle]
pub unsafe extern "C" fn nui_choice_set_items(choice: *mut NuiChoice, items: *const *const c_char, count: usize) -> NuiStatus {
    status(|| {
        let choice = get(choice)?;
        let items = texts(items, count, "items")?;
        let items: Vec<&str> = items.iter().map(String::as_str).collect();
        match choice {
            Choice::Combo(c) => {
                c.set_items(&items);
                c.set_current_index(None);
            }
            Choice::Segmented(c) => {
                c.set_items(&items);
                c.set_current_index(None);
            }
        }
        Ok(())
    })
}

/// Choisit un élément ; `NUI_NO_INDEX` : aucun.
#[no_mangle]
pub unsafe extern "C" fn nui_choice_set_current(choice: *mut NuiChoice, position: i64) -> NuiStatus {
    status(|| {
        // Le widget dit lui-même si la position existe : son texte courant.
        macro_rules! select {
            ($c:expr) => {{
                let (before, wanted) = ($c.current_index(), index(position, usize::MAX)?);
                $c.set_current_index(wanted);
                if wanted.is_some() && $c.current_text().is_none() {
                    $c.set_current_index(before);
                    return invalid(format!("aucun choix à la position {position}"));
                }
            }};
        }
        match get(choice)? {
            Choice::Combo(c) => select!(c),
            Choice::Segmented(c) => select!(c),
        }
        Ok(())
    })
}

/// Position du choix, `NUI_NO_INDEX` s'il n'y en a pas.
#[no_mangle]
pub unsafe extern "C" fn nui_choice_current(choice: *mut NuiChoice, result: *mut i64) -> NuiStatus {
    status(|| {
        let current = match get(choice)? {
            Choice::Combo(c) => c.current_index(),
            Choice::Segmented(c) => c.current_index(),
        };
        put(result, || Ok(from_index(current)))
    })
}

// ── Liste ─────────────────────────────────────────────────────────────────

/// Crée une liste de lignes : `NUI_EVENT_SELECTION_CHANGED`.
#[no_mangle]
pub extern "C" fn nui_list_create() -> *mut NuiList {
    pointer(|| {
        registry::ready()?;
        register(Object::List(ListWidget::new()))
    })
}

/// Insère une ligne ; au-delà de la fin : à la fin. `subtitle` et `icon_name`
/// peuvent être NULL.
#[no_mangle]
pub unsafe extern "C" fn nui_list_insert(
    list: *mut NuiList,
    position: usize,
    title: *const c_char,
    subtitle: *const c_char,
    icon_name: *const c_char,
) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        l.insert_items(position, vec![item(title, subtitle, icon_name)?]);
        Ok(())
    })
}

fn blank() -> ListItem {
    ListItem { title: String::new(), subtitle: None, icon: None, indent: 0, tint: None }
}

unsafe fn item(title: *const c_char, subtitle: *const c_char, icon_name: *const c_char) -> crate::status::Res<ListItem> {
    let mut i = ListItem { title: text(title, "title")?, ..blank() };
    i.subtitle = opt_text(subtitle, "subtitle")?;
    i.icon = icon(icon_name)?;
    Ok(i)
}

/// Remplace une ligne.
#[no_mangle]
pub unsafe extern "C" fn nui_list_set(
    list: *mut NuiList,
    position: usize,
    title: *const c_char,
    subtitle: *const c_char,
    icon_name: *const c_char,
) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        if position >= l.len() {
            return invalid(format!("ligne {position} sur {}", l.len()));
        }
        l.set_item(position, item(title, subtitle, icon_name)?);
        Ok(())
    })
}

/// Remplace toutes les lignes par ces titres. Les lignes inchangées gardent leur
/// affichage.
#[no_mangle]
pub unsafe extern "C" fn nui_list_set_titles(list: *mut NuiList, titles: *const *const c_char, count: usize) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        l.set_items(texts(titles, count, "titles")?.into_iter().map(|title| ListItem { title, ..blank() }).collect());
        Ok(())
    })
}

/// Retire `count` lignes à partir de `position`.
#[no_mangle]
pub unsafe extern "C" fn nui_list_remove(list: *mut NuiList, position: usize, count: usize) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        match position.checked_add(count) {
            Some(end) if end <= l.len() => l.remove_items(position..end),
            _ => return invalid(format!("lignes {position} et suivantes ({count}) sur {}", l.len())),
        }
        Ok(())
    })
}

/// Nombre de lignes.
#[no_mangle]
pub unsafe extern "C" fn nui_list_count(list: *mut NuiList, result: *mut usize) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        put(result, || Ok(l.len()))
    })
}

/// Choisit une ligne ; `NUI_NO_INDEX` : aucune.
#[no_mangle]
pub unsafe extern "C" fn nui_list_set_current(list: *mut NuiList, position: i64) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        l.set_current_row(index(position, l.len())?);
        Ok(())
    })
}

/// Position de la ligne choisie, `NUI_NO_INDEX` s'il n'y en a pas.
#[no_mangle]
pub unsafe extern "C" fn nui_list_current(list: *mut NuiList, result: *mut i64) -> NuiStatus {
    status(|| {
        let l = get(list)?;
        put(result, || Ok(from_index(l.current_row())))
    })
}

// ── Date ──────────────────────────────────────────────────────────────────

/// Crée un choix de date, vide : `NUI_EVENT_DATE_CHANGED`.
#[no_mangle]
pub extern "C" fn nui_date_picker_create() -> *mut NuiDatePicker {
    pointer(|| {
        registry::ready()?;
        register(Object::DatePicker(DatePicker::new()))
    })
}

/// Change la date (mois de 1 à 12) ; tout à 0 l'efface.
#[no_mangle]
pub unsafe extern "C" fn nui_date_picker_set_date(picker: *mut NuiDatePicker, year: i32, month: i32, day: i32) -> NuiStatus {
    status(|| {
        let p = get(picker)?;
        let days = match month {
            2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => 0,
        };
        match (year, month, day) {
            (0, 0, 0) => p.set_date(None),
            (1..=9999, _, 1..) if day <= days => p.set_date(Some((year, month as u32, day as u32))),
            _ => return invalid(format!("date {year}-{month}-{day}")),
        }
        Ok(())
    })
}

/// Date choisie, à 0 si le champ est vide.
#[no_mangle]
pub unsafe extern "C" fn nui_date_picker_date(picker: *mut NuiDatePicker, year: *mut i32, month: *mut i32, day: *mut i32) -> NuiStatus {
    status(|| {
        let (y, m, d) = get(picker)?.date().unwrap_or_default();
        put(year, || Ok(y))?;
        put(month, || Ok(m as i32))?;
        put(day, || Ok(d as i32))
    })
}

// ── Affichage ─────────────────────────────────────────────────────────────

/// Crée une barre de progression, de 0 à 1.
#[no_mangle]
pub extern "C" fn nui_progress_bar_create() -> *mut NuiProgressBar {
    pointer(|| {
        registry::ready()?;
        register({
            let b = ProgressBar::new();
            b.set_range(0.0, 1.0);
            Object::ProgressBar(b)
        })
    })
}

/// Avancement, de 0 à 1.
#[no_mangle]
pub unsafe extern "C" fn nui_progress_bar_set_value(bar: *mut NuiProgressBar, value: f64) -> NuiStatus {
    status(|| {
        get(bar)?.set_value(value);
        Ok(())
    })
}

/// Crée un indicateur d'activité, en marche.
#[no_mangle]
pub extern "C" fn nui_spinner_create() -> *mut NuiSpinner {
    pointer(|| {
        registry::ready()?;
        register(Object::Spinner(Spinner::new()))
    })
}

/// Montre et anime l'indicateur, ou le cache.
#[no_mangle]
pub unsafe extern "C" fn nui_spinner_set_active(spinner: *mut NuiSpinner, active: NuiBool) -> NuiStatus {
    status(|| {
        get(spinner)?.set_active(active != 0);
        Ok(())
    })
}

/// Crée une icône, par son nom commun. `size` : côté en pixels, 0 pour la taille
/// ordinaire.
#[no_mangle]
pub unsafe extern "C" fn nui_icon_create(icon_name: *const c_char, size: i32) -> *mut NuiIcon {
    pointer(|| {
        registry::ready()?;
        let Some(i) = icon(icon_name)? else { return invalid("icône : nom obligatoire") };
        register(Object::Icon(if size > 0 { Icon::sized(i, size) } else { Icon::new(i) }))
    })
}

/// Couleur, selon le sens.
#[no_mangle]
pub unsafe extern "C" fn nui_icon_set_tone(icon_widget: *mut NuiIcon, icon_tone: NuiTone) -> NuiStatus {
    status(|| {
        get(icon_widget)?.set_tone(tone(icon_tone)?);
        Ok(())
    })
}

/// Crée une pastille colorée.
#[no_mangle]
pub unsafe extern "C" fn nui_badge_create(content: *const c_char, badge_tone: NuiTone) -> *mut NuiBadge {
    pointer(|| {
        registry::ready()?;
        register(Object::Badge(Badge::new(&text(content, "content")?, tone(badge_tone)?)))
    })
}

/// Change le texte et la couleur.
#[no_mangle]
pub unsafe extern "C" fn nui_badge_set(badge: *mut NuiBadge, content: *const c_char, badge_tone: NuiTone) -> NuiStatus {
    status(|| {
        let (b, content, tone) = (get(badge)?, text(content, "content")?, tone(badge_tone)?);
        b.set_text(content);
        b.set_tone(tone);
        Ok(())
    })
}

/// Crée une image vide.
#[no_mangle]
pub extern "C" fn nui_image_create() -> *mut NuiImage {
    pointer(|| {
        registry::ready()?;
        register(Object::Image(ImageView::new()))
    })
}

/// Change l'image : quatre octets par pixel (rouge, vert, bleu, opacité), ligne
/// par ligne. `length` doit valoir `width * height * 4`. Les pixels sont copiés.
#[no_mangle]
pub unsafe extern "C" fn nui_image_set_rgba(image: *mut NuiImage, width: u32, height: u32, pixels: *const u8, length: usize) -> NuiStatus {
    status(|| {
        let i = get(image)?;
        let expected = (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4));
        if expected != Some(length) || length == 0 {
            return invalid(format!("{length} octets pour une image de {width} × {height}"));
        }
        i.set_rgba(width, height, slice(pixels, length, "pixels")?.to_vec());
        Ok(())
    })
}

/// Crée un bandeau. `NUI_EVENT_ACTION` pour son bouton, `NUI_EVENT_CLOSED` quand
/// l'utilisateur le ferme.
#[no_mangle]
pub unsafe extern "C" fn nui_info_bar_create(title: *const c_char, message: *const c_char, bar_tone: NuiTone) -> *mut NuiInfoBar {
    pointer(|| {
        registry::ready()?;
        register(Object::InfoBar(InfoBar::new(&text(title, "title")?, &text(message, "message")?, tone(bar_tone)?)))
    })
}

/// Change le message.
#[no_mangle]
pub unsafe extern "C" fn nui_info_bar_set_text(bar: *mut NuiInfoBar, message: *const c_char) -> NuiStatus {
    status(|| {
        get(bar)?.set_text(&text(message, "message")?);
        Ok(())
    })
}

/// Ajoute un bouton d'action, ou le remplace.
#[no_mangle]
pub unsafe extern "C" fn nui_info_bar_set_action(bar: *mut NuiInfoBar, id: *const c_char, title: *const c_char) -> NuiStatus {
    status(|| {
        get(bar)?.set_action(&text(id, "id")?, &text(title, "title")?);
        Ok(())
    })
}

/// Montre ou cache le bouton de fermeture.
#[no_mangle]
pub unsafe extern "C" fn nui_info_bar_set_closable(bar: *mut NuiInfoBar, closable: NuiBool) -> NuiStatus {
    status(|| {
        get(bar)?.set_closable(closable != 0);
        Ok(())
    })
}

/// Crée un trait de séparation.
#[no_mangle]
pub extern "C" fn nui_separator_create() -> *mut NuiSeparator {
    pointer(|| {
        registry::ready()?;
        register(Object::Separator(Separator::new()))
    })
}

//! Shared visual tokens and egui style for the classroom workspace.
//! Direction « Cahier » : fond papier, encre sombre, un seul accent sarcelle.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Vec2};
use std::sync::Arc;

pub const INK: Color32 = Color32::from_rgb(24, 33, 43);
pub const MUTED: Color32 = Color32::from_rgb(86, 97, 112);
/// Accent unique (sarcelle) : actions principales, sélection, liens.
pub const ACCENT: Color32 = Color32::from_rgb(27, 107, 95);
pub const ACCENT_WASH: Color32 = Color32::from_rgb(226, 239, 235);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(18, 76, 67);
pub const GREEN: Color32 = Color32::from_rgb(36, 122, 77);
pub const AMBER: Color32 = Color32::from_rgb(122, 78, 0);
pub const AMBER_WASH: Color32 = Color32::from_rgb(250, 239, 214);
pub const BACKGROUND: Color32 = Color32::from_rgb(244, 245, 242);
pub const BORDER: Color32 = Color32::from_rgb(226, 229, 223);

const DARK_CANVAS: Color32 = Color32::from_rgb(21, 27, 30);
const DARK_PANEL: Color32 = Color32::from_rgb(27, 35, 38);
const DARK_CARD: Color32 = Color32::from_rgb(32, 42, 45);
const DARK_BORDER: Color32 = Color32::from_rgb(52, 66, 68);
const DARK_TEXT: Color32 = Color32::from_rgb(228, 234, 231);
const DARK_MUTED: Color32 = Color32::from_rgb(158, 172, 168);
const DARK_ACCENT: Color32 = Color32::from_rgb(102, 196, 178);
const DARK_ACCENT_WASH: Color32 = Color32::from_rgb(30, 59, 55);

const BOLD: &str = "inter-semibold";

/// Police à graisse réelle : egui n’a pas de gras synthétique, `.strong()` ne change que la couleur.
pub fn bold() -> FontFamily {
    FontFamily::Name(BOLD.into())
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold())
}

/// Inter (OFL) en premier, polices egui ensuite pour les symboles et émojis.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.otf"
        ))),
    );
    fonts.font_data.insert(
        BOLD.into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.otf"
        ))),
    );
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut regular = vec!["inter".to_owned()];
    regular.extend(fallback.iter().cloned());
    let mut semibold = vec![BOLD.to_owned()];
    semibold.extend(fallback);
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(bold(), semibold);
    ctx.set_fonts(fonts);
}

pub fn card_fill(dark: bool) -> Color32 {
    if dark { DARK_CARD } else { Color32::WHITE }
}

pub fn border(dark: bool) -> Color32 {
    if dark { DARK_BORDER } else { BORDER }
}

pub fn text(dark: bool) -> Color32 {
    if dark { DARK_TEXT } else { INK }
}

pub fn muted(dark: bool) -> Color32 {
    if dark { DARK_MUTED } else { MUTED }
}

pub fn accent(dark: bool) -> Color32 {
    if dark { DARK_ACCENT } else { ACCENT }
}

/// Texte posé sur l’accent : blanc en clair, encre sombre en thème sombre (accent pâle).
pub fn on_accent(dark: bool) -> Color32 {
    if dark { DARK_CANVAS } else { Color32::WHITE }
}

pub fn accent_text(dark: bool) -> Color32 {
    if dark { DARK_ACCENT } else { ACCENT_TEXT }
}

pub fn nav_text(dark: bool) -> Color32 {
    if dark {
        DARK_MUTED
    } else {
        Color32::from_rgb(62, 72, 85)
    }
}

pub fn hover_fill(dark: bool) -> Color32 {
    if dark {
        DARK_PANEL
    } else {
        Color32::from_rgb(241, 243, 239)
    }
}

pub fn subtle_fill(dark: bool) -> Color32 {
    if dark {
        DARK_PANEL
    } else {
        Color32::from_rgb(248, 249, 247)
    }
}

pub fn track(dark: bool) -> Color32 {
    if dark {
        DARK_BORDER
    } else {
        Color32::from_rgb(232, 235, 230)
    }
}

pub fn canvas(dark: bool) -> Color32 {
    if dark { DARK_CANVAS } else { BACKGROUND }
}

pub fn warn_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(58, 46, 22)
    } else {
        AMBER_WASH
    }
}

pub fn warn_text(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(240, 200, 120)
    } else {
        AMBER
    }
}

pub fn selected_fill(dark: bool) -> Color32 {
    if dark { DARK_ACCENT_WASH } else { ACCENT_WASH }
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let mut style = (*ctx.global_style()).clone();
    style.visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    style.visuals.panel_fill = if dark { DARK_CANVAS } else { BACKGROUND };
    style.visuals.window_fill = if dark { DARK_PANEL } else { Color32::WHITE };
    style.visuals.faint_bg_color = if dark {
        DARK_PANEL
    } else {
        Color32::from_rgb(249, 250, 247)
    };
    style.visuals.extreme_bg_color = if dark { DARK_CANVAS } else { Color32::WHITE };
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border(dark));
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text(dark));
    style.visuals.widgets.inactive.bg_fill = if dark { DARK_CARD } else { Color32::WHITE };
    style.visuals.widgets.inactive.weak_bg_fill = if dark { DARK_PANEL } else { BACKGROUND };
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border(dark));
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text(dark));
    style.visuals.widgets.hovered.bg_fill = if dark { DARK_ACCENT_WASH } else { ACCENT_WASH };
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent(dark));
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, text(dark));
    style.visuals.widgets.active.bg_fill = if dark { DARK_ACCENT } else { ACCENT };
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent(dark));
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, on_accent(dark));
    style.visuals.selection.bg_fill = if dark { DARK_ACCENT_WASH } else { ACCENT_WASH };
    style.visuals.selection.stroke = Stroke::new(1.0, accent_text(dark));
    style.visuals.hyperlink_color = accent(dark);
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(10);
    }
    style.spacing.item_spacing = Vec2::new(12.0, 10.0);
    style.spacing.button_padding = Vec2::new(13.0, 9.0);
    style.spacing.indent = 20.0;
    style.spacing.interact_size = Vec2::new(40.0, 38.0);
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, FontId::new(17.0, bold()));
    style.text_styles.insert(
        egui::TextStyle::Name("title".into()),
        FontId::proportional(30.0),
    );
    ctx.set_global_style(style);
}

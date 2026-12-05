//! Shared visual tokens and egui style for the classroom workspace.
//! A restrained ink-and-cobalt palette keeps dense classroom data legible.
use eframe::egui::{self, Color32, FontId, Stroke, Vec2};

pub const INK: Color32 = Color32::from_rgb(30, 41, 59);
pub const MUTED: Color32 = Color32::from_rgb(105, 119, 139);
pub const BLUE: Color32 = Color32::from_rgb(47, 99, 224);
pub const PALE_BLUE: Color32 = Color32::from_rgb(235, 242, 255);
pub const GREEN: Color32 = Color32::from_rgb(24, 139, 103);
pub const BACKGROUND: Color32 = Color32::from_rgb(244, 247, 251);
pub const BORDER: Color32 = Color32::from_rgb(224, 231, 240);
pub const SIDEBAR: Color32 = Color32::from_rgb(250, 251, 253);

const DARK_CANVAS: Color32 = Color32::from_rgb(23, 31, 44);
const DARK_PANEL: Color32 = Color32::from_rgb(29, 39, 54);
const DARK_CARD: Color32 = Color32::from_rgb(35, 47, 64);
const DARK_BORDER: Color32 = Color32::from_rgb(54, 69, 89);
const DARK_TEXT: Color32 = Color32::from_rgb(226, 233, 243);
const DARK_MUTED: Color32 = Color32::from_rgb(157, 172, 192);
const DARK_BLUE: Color32 = Color32::from_rgb(112, 157, 255);
const DARK_BLUE_WASH: Color32 = Color32::from_rgb(39, 57, 83);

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
    if dark { DARK_BLUE } else { BLUE }
}

pub fn selected_fill(dark: bool) -> Color32 {
    if dark { DARK_BLUE_WASH } else { PALE_BLUE }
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
        Color32::from_rgb(249, 251, 254)
    };
    style.visuals.extreme_bg_color = if dark { DARK_CANVAS } else { Color32::WHITE };
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border(dark));
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text(dark));
    style.visuals.widgets.inactive.bg_fill = if dark { DARK_CARD } else { Color32::WHITE };
    style.visuals.widgets.inactive.weak_bg_fill = if dark { DARK_PANEL } else { BACKGROUND };
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border(dark));
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text(dark));
    style.visuals.widgets.hovered.bg_fill = if dark { DARK_BLUE_WASH } else { PALE_BLUE };
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent(dark));
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, text(dark));
    style.visuals.widgets.active.bg_fill = if dark { DARK_BLUE } else { BLUE };
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent(dark));
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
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
        .insert(egui::TextStyle::Heading, FontId::proportional(25.0));
    style.text_styles.insert(
        egui::TextStyle::Name("title".into()),
        FontId::proportional(30.0),
    );
    ctx.set_global_style(style);
}

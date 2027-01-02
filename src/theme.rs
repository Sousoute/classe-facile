//! Jetons visuels partagés et style egui de l'application.
//!
//! Une règle par décision : fond blanc, filets fins plutôt que des aplats,
//! trois sortes de boutons (principal plein, secondaire blanc cerné, discret
//! en texte), une couleur d'accent au choix qui ne sert qu'à l'action
//! principale et à la sélection, quatre tailles de texte.
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, Vec2,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Encre du texte principal (thème clair).
pub const INK: Color32 = Color32::from_rgb(29, 29, 31);
pub const GREEN: Color32 = Color32::from_rgb(36, 138, 61);
pub const AMBER: Color32 = Color32::from_rgb(150, 92, 0);
pub const AMBER_WASH: Color32 = Color32::from_rgb(255, 243, 220);

/// Bouton qui supprime pour de bon.
pub const DANGER: Color32 = Color32::from_rgb(190, 67, 67);

const LIGHT_CANVAS: Color32 = Color32::WHITE;
const LIGHT_SECONDARY: Color32 = Color32::from_rgb(98, 100, 106);
const LIGHT_SEPARATOR: Color32 = Color32::from_rgb(228, 229, 232);
const LIGHT_FILL: Color32 = Color32::from_rgb(239, 240, 242);

const DARK_CANVAS: Color32 = Color32::from_rgb(22, 22, 24);
const DARK_CARD: Color32 = Color32::from_rgb(38, 38, 41);
const DARK_ELEVATED: Color32 = Color32::from_rgb(48, 48, 52);
const DARK_SEPARATOR: Color32 = Color32::from_rgb(62, 62, 66);
const DARK_TEXT: Color32 = Color32::from_rgb(245, 245, 247);
const DARK_SECONDARY: Color32 = Color32::from_rgb(160, 160, 166);
const DARK_FILL: Color32 = Color32::from_rgb(58, 58, 62);

/// Couleurs d'accent proposées, comme dans les réglages de macOS.
pub struct AccentColor {
    pub name: &'static str,
    light: Color32,
    dark: Color32,
}

pub const ACCENTS: [AccentColor; 8] = [
    AccentColor {
        name: "Bleu",
        light: Color32::from_rgb(0, 113, 227),
        dark: Color32::from_rgb(10, 132, 255),
    },
    AccentColor {
        name: "Violet",
        light: Color32::from_rgb(137, 68, 171),
        dark: Color32::from_rgb(191, 90, 242),
    },
    AccentColor {
        name: "Rose",
        light: Color32::from_rgb(214, 36, 99),
        dark: Color32::from_rgb(255, 55, 95),
    },
    AccentColor {
        name: "Rouge",
        light: Color32::from_rgb(215, 46, 38),
        dark: Color32::from_rgb(255, 69, 58),
    },
    AccentColor {
        name: "Orange",
        light: Color32::from_rgb(201, 98, 0),
        dark: Color32::from_rgb(255, 159, 10),
    },
    AccentColor {
        name: "Vert",
        light: Color32::from_rgb(36, 138, 61),
        dark: Color32::from_rgb(48, 209, 88),
    },
    AccentColor {
        name: "Sarcelle",
        light: Color32::from_rgb(27, 107, 95),
        dark: Color32::from_rgb(102, 196, 178),
    },
    AccentColor {
        name: "Graphite",
        light: Color32::from_rgb(88, 88, 94),
        dark: Color32::from_rgb(152, 152, 158),
    },
];

static ACCENT_CHOICE: AtomicUsize = AtomicUsize::new(0);
static REDUCE_MOTION: AtomicBool = AtomicBool::new(false);

pub fn set_accent(index: usize) {
    ACCENT_CHOICE.store(index.min(ACCENTS.len() - 1), Ordering::Relaxed);
}

pub fn set_reduce_motion(on: bool) {
    REDUCE_MOTION.store(on, Ordering::Relaxed);
}

/// Durée d'une animation, nulle si l'utilisateur les a réduites.
pub fn motion(seconds: f32) -> f32 {
    if REDUCE_MOTION.load(Ordering::Relaxed) {
        0.0
    } else {
        seconds
    }
}

/// Courbe « ease out » douce, proche des animations du système.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Mélange de deux couleurs opaques (`t` = part de `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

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

/// Filet de séparation, très discret.
pub fn border(dark: bool) -> Color32 {
    if dark {
        DARK_SEPARATOR
    } else {
        LIGHT_SEPARATOR
    }
}

pub fn text(dark: bool) -> Color32 {
    if dark { DARK_TEXT } else { INK }
}

pub fn muted(dark: bool) -> Color32 {
    if dark {
        DARK_SECONDARY
    } else {
        LIGHT_SECONDARY
    }
}

pub fn accent(dark: bool) -> Color32 {
    let choice = &ACCENTS[ACCENT_CHOICE.load(Ordering::Relaxed).min(ACCENTS.len() - 1)];
    if dark { choice.dark } else { choice.light }
}

/// Texte posé sur l’accent.
pub fn on_accent(_dark: bool) -> Color32 {
    Color32::WHITE
}

/// Accent lisible en texte sur le fond des cartes.
pub fn accent_text(dark: bool) -> Color32 {
    accent_text_of(ACCENT_CHOICE.load(Ordering::Relaxed), dark)
}

/// Le même, pour l'accent numéro `index`.
pub fn accent_text_of(index: usize, dark: bool) -> Color32 {
    let choice = &ACCENTS[index.min(ACCENTS.len() - 1)];
    if dark {
        choice.dark
    } else {
        mix(choice.light, INK, 0.15)
    }
}

/// Fond d'une ligne ou d'une case survolée.
pub fn hover_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(50, 50, 54)
    } else {
        Color32::from_rgb(230, 231, 234)
    }
}

/// Pastille posée sur une piste grise : l'option ou la page choisie.
pub fn pill(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(92, 92, 98)
    } else {
        Color32::WHITE
    }
}

pub fn pill_shadow() -> Shadow {
    Shadow {
        offset: [0, 1],
        blur: 3,
        spread: 0,
        color: Color32::from_black_alpha(34),
    }
}

/// Filet des boutons secondaires et des champs, un peu plus marqué que celui
/// des cartes.
pub fn control_stroke(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(78, 78, 84)
    } else {
        Color32::from_rgb(211, 213, 217)
    }
}

/// Fond d'un contrôle neutre (bouton gris, case de saisie posée sur une carte).
pub fn control_fill(dark: bool) -> Color32 {
    if dark { DARK_FILL } else { LIGHT_FILL }
}

pub fn subtle_fill(dark: bool) -> Color32 {
    if dark {
        DARK_ELEVATED
    } else {
        Color32::from_rgb(247, 247, 249)
    }
}

pub fn track(dark: bool) -> Color32 {
    if dark { DARK_FILL } else { LIGHT_FILL }
}

pub fn canvas(dark: bool) -> Color32 {
    if dark { DARK_CANVAS } else { LIGHT_CANVAS }
}

pub fn warn_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(66, 50, 20)
    } else {
        AMBER_WASH
    }
}

/// Pastille « à traiter vite ».
pub fn urgent(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(251, 146, 60)
    } else {
        Color32::from_rgb(194, 65, 12)
    }
}

pub fn warn_text(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(255, 204, 102)
    } else {
        AMBER
    }
}

/// Lavis de l'accent : sélection discrète, pastilles.
pub fn selected_fill(dark: bool) -> Color32 {
    if dark {
        mix(DARK_CARD, accent(true), 0.18)
    } else {
        mix(Color32::WHITE, accent(false), 0.13)
    }
}

/// Ombre des cartes : à peine un relief, le filet fait le contour.
pub fn card_shadow(dark: bool) -> Shadow {
    Shadow {
        offset: [0, 1],
        blur: 3,
        spread: 0,
        color: if dark {
            Color32::from_black_alpha(50)
        } else {
            Color32::from_black_alpha(8)
        },
    }
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let mut style = (*ctx.global_style()).clone();
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let accent = accent(dark);
    visuals.panel_fill = canvas(dark);
    visuals.window_fill = if dark { DARK_CARD } else { Color32::WHITE };
    visuals.window_stroke = Stroke::new(1.0, border(dark));
    visuals.window_corner_radius = egui::CornerRadius::same(14);
    visuals.window_shadow = Shadow {
        offset: [0, 12],
        blur: 40,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 120 } else { 45 }),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 110 } else { 35 }),
    };
    visuals.menu_corner_radius = egui::CornerRadius::same(10);
    visuals.faint_bg_color = subtle_fill(dark);
    visuals.extreme_bg_color = if dark { DARK_CANVAS } else { Color32::WHITE };
    visuals.code_bg_color = control_fill(dark);
    // Champs de saisie gris, comme les champs de recherche de macOS : visibles
    // sur le fond de la fenêtre comme sur les cartes blanches.
    visuals.text_edit_bg_color = Some(control_fill(dark));
    visuals.widgets.noninteractive.bg_fill = card_fill(dark);
    visuals.widgets.noninteractive.weak_bg_fill = card_fill(dark);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border(dark));
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text(dark));
    // Bouton secondaire : blanc cerné d'un filet (`weak_bg_fill` est le fond
    // des boutons et des menus déroulants). `bg_fill` reste gris : rails des
    // curseurs et cases à cocher doivent se voir sur une carte blanche.
    let neutral = control_fill(dark);
    let button = if dark { DARK_ELEVATED } else { Color32::WHITE };
    let button_hover = if dark {
        Color32::from_rgb(58, 58, 63)
    } else {
        Color32::from_rgb(246, 246, 248)
    };
    let hovered = if dark {
        Color32::from_rgb(70, 70, 75)
    } else {
        Color32::from_rgb(228, 229, 232)
    };
    let pressed = if dark {
        Color32::from_rgb(84, 84, 90)
    } else {
        Color32::from_rgb(233, 234, 237)
    };
    let edge = Stroke::new(1.0, control_stroke(dark));
    visuals.widgets.inactive.bg_fill = neutral;
    visuals.widgets.inactive.weak_bg_fill = button;
    visuals.widgets.inactive.bg_stroke = edge;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text(dark));
    visuals.widgets.hovered.bg_fill = hovered;
    visuals.widgets.hovered.weak_bg_fill = button_hover;
    visuals.widgets.hovered.bg_stroke =
        Stroke::new(1.0, mix(control_stroke(dark), text(dark), 0.25));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, text(dark));
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.bg_fill = pressed;
    visuals.widgets.active.weak_bg_fill = pressed;
    visuals.widgets.active.bg_stroke = edge;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, text(dark));
    visuals.widgets.active.expansion = 0.0;
    visuals.widgets.open.bg_fill = hovered;
    // Sert aussi de barre de titre à la fenêtre au premier plan : discrète.
    visuals.widgets.open.weak_bg_fill = neutral;
    visuals.widgets.open.bg_stroke = edge;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, text(dark));
    visuals.selection.bg_fill = selected_fill(dark);
    // En sombre, l'accent pur se lit mal sur son propre lavis : on l'éclaircit.
    let selected_text = if dark {
        mix(accent, Color32::WHITE, 0.45)
    } else {
        accent
    };
    visuals.selection.stroke = Stroke::new(1.5, selected_text);
    visuals.hyperlink_color = accent;
    visuals.text_cursor.stroke = Stroke::new(2.0, accent);
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;
    visuals.striped = false;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(8);
    }
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.indent = 20.0;
    style.spacing.interact_size = Vec2::new(40.0, 34.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.window_margin = egui::Margin::same(18);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.floating_width = 6.0;
    style.spacing.scroll.bar_width = 8.0;
    // Une barre de défilement grise, pas noire.
    style.spacing.scroll.active_handle_opacity = 0.25;
    style.spacing.scroll.interact_handle_opacity = 0.45;
    style.animation_time = motion(0.18);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn melange_et_courbe() {
        assert_eq!(mix(Color32::BLACK, Color32::WHITE, 0.0), Color32::BLACK);
        assert_eq!(mix(Color32::BLACK, Color32::WHITE, 1.0), Color32::WHITE);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(ease_out(0.5) > 0.5, "démarre vite, ralentit à la fin");
    }
}

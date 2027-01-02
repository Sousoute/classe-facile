//! Fond de la page d'accueil : des unis, des motifs, ou une image choisie par
//! l'enseignant.
//!
//! Le texte doit rester lisible sur tous. Chaque fond fourni existe en clair
//! et en sombre, et ses motifs sont presque de la couleur du fond ; une image,
//! dont on ne sait rien, passe derrière un panneau presque opaque. Les encres
//! sont calculées sur l'endroit le moins favorable (`Surface`).
use crate::theme;
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rangef, Rect, Shape, Stroke, Vec2};
use serde::{Deserialize, Serialize};

/// Contraste minimal entre un texte et son fond (WCAG, niveau AA).
pub(crate) const READABLE: f32 = 4.5;
/// Opacité du panneau posé sur une image.
const SHEET: f32 = 0.92;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Style {
    /// Blanc ou noir, selon le thème.
    Plain,
    #[default]
    Sand,
    Sage,
    Sky,
    Waves,
    Notebook,
    Confetti,
    /// L'image de l'enseignant.
    Image,
}

/// Les fonds fournis, dans l'ordre où on les propose.
pub(crate) const STYLES: [Style; 7] = [
    Style::Sand,
    Style::Sage,
    Style::Sky,
    Style::Waves,
    Style::Notebook,
    Style::Confetti,
    Style::Plain,
];

/// Le fond choisi. L'image reste en réserve quand on essaie un autre fond.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub(crate) struct Backdrop {
    #[serde(default)]
    pub(crate) style: Style,
    /// Copie locale de l'image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) image: Option<String>,
}

/// Encres et filets de la page, réglés sur son fond.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Surface {
    pub(crate) text: Color32,
    pub(crate) muted: Color32,
    pub(crate) accent: Color32,
    pub(crate) warn: Color32,
    pub(crate) line: Color32,
    pub(crate) hover: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Style {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Plain => "Sans fond",
            Self::Sand => "Sable",
            Self::Sage => "Sauge",
            Self::Sky => "Ciel",
            Self::Waves => "Vagues",
            Self::Notebook => "Cahier",
            Self::Confetti => "Confettis",
            Self::Image => "Mon image",
        }
    }

    /// Couleur unie, sous le motif s'il y en a un.
    pub(crate) fn base(self, dark: bool) -> Color32 {
        match (self, dark) {
            (Self::Plain | Self::Image, _) => theme::canvas(dark),
            (Self::Sand, false) => rgb(246, 230, 202),
            (Self::Sand, true) => rgb(58, 44, 30),
            (Self::Sage, false) => rgb(208, 232, 212),
            (Self::Sage, true) => rgb(24, 50, 40),
            (Self::Sky, false) => rgb(206, 229, 247),
            (Self::Sky, true) => rgb(22, 42, 68),
            (Self::Waves, false) => rgb(229, 221, 249),
            (Self::Waves, true) => rgb(42, 32, 66),
            (Self::Notebook, false) => rgb(253, 249, 236),
            (Self::Notebook, true) => rgb(26, 34, 46),
            (Self::Confetti, false) => rgb(255, 236, 226),
            (Self::Confetti, true) => rgb(54, 30, 42),
        }
    }

    /// Couleurs du motif.
    fn tints(self, dark: bool) -> &'static [Color32] {
        match (self, dark) {
            (Self::Waves, false) => {
                const { &[rgb(236, 230, 252), rgb(226, 220, 250), rgb(218, 220, 251)] }
            }
            (Self::Waves, true) => const { &[rgb(48, 37, 75), rgb(50, 42, 84), rgb(46, 47, 92)] },
            // Les lignes, puis la marge.
            (Self::Notebook, false) => {
                const { &[rgb(233, 233, 240), rgb(210, 216, 240), rgb(246, 206, 206)] }
            }
            (Self::Notebook, true) => {
                const { &[rgb(33, 42, 56), rgb(42, 54, 76), rgb(86, 44, 54)] }
            }
            (Self::Confetti, false) => {
                const {
                    &[
                        rgb(255, 214, 196),
                        rgb(252, 222, 160),
                        rgb(206, 228, 246),
                        rgb(208, 232, 206),
                        rgb(232, 218, 250),
                    ]
                }
            }
            (Self::Confetti, true) => {
                const {
                    &[
                        rgb(92, 44, 50),
                        rgb(78, 54, 30),
                        rgb(36, 56, 84),
                        rgb(34, 62, 50),
                        rgb(68, 46, 92),
                    ]
                }
            }
            _ => &[],
        }
    }

    /// Ce sur quoi un texte peut tomber. Une image peut être toute noire ou
    /// toute blanche sous le panneau.
    fn grounds(self, dark: bool) -> Vec<Color32> {
        if self == Self::Image {
            let sheet = theme::canvas(dark);
            return [Color32::BLACK, Color32::WHITE]
                .map(|under| theme::mix(under, sheet, SHEET))
                .to_vec();
        }
        let mut all = vec![self.base(dark)];
        all.extend(self.tints(dark));
        all
    }

    pub(crate) fn surface(self, dark: bool) -> Surface {
        let grounds = self.grounds(dark);
        let ink = theme::text(dark);
        let on = |color| readable(color, &grounds, ink);
        let base = self.base(dark);
        Surface {
            text: ink,
            muted: on(theme::muted(dark)),
            accent: on(theme::accent_text(dark)),
            warn: on(theme::warn_text(dark)),
            line: if self == Self::Plain {
                theme::border(dark)
            } else {
                theme::mix(base, ink, 0.16)
            },
            hover: if self == Self::Plain {
                theme::control_fill(dark)
            } else {
                theme::mix(base, ink, 0.05)
            },
        }
    }

    /// Peint le fond et son motif. `scale` réduit le motif pour une vignette ;
    /// `calm` est la colonne du texte, où le motif s'efface : un bon contraste
    /// ne suffit pas quand des traits passent entre les lettres.
    pub(crate) fn paint(
        self,
        painter: &Painter,
        rect: Rect,
        dark: bool,
        scale: f32,
        calm: Option<Rangef>,
    ) {
        let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        painter.rect_filled(rect, 0.0, self.base(dark));
        let tints = self.tints(dark);
        match self {
            Self::Waves => waves(&painter, rect, tints),
            Self::Notebook => {
                notebook(&painter, rect, tints, scale);
                if let Some(calm) = calm {
                    veil(&painter, rect, calm, self.base(dark));
                }
            }
            Self::Confetti => confetti(&painter, rect, tints, scale, calm),
            _ => {}
        }
    }
}

/// Le panneau qui porte le texte devant une image.
pub(crate) fn sheet_fill(dark: bool) -> Color32 {
    let c = theme::canvas(dark);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (SHEET * 255.0).round() as u8)
}

/// Partie d'une image à montrer pour couvrir `area` sans la déformer.
pub(crate) fn cover(image: Vec2, area: Vec2) -> Rect {
    let (image, area) = (image.max(Vec2::splat(1.0)), area.max(Vec2::splat(1.0)));
    let scale = (area.x / image.x).max(area.y / image.y);
    let shown = area / (image * scale);
    Rect::from_center_size(Pos2::new(0.5, 0.5), shown)
}

fn waves(painter: &Painter, rect: Rect, tints: &[Color32]) {
    const STEPS: usize = 96;
    for (k, color) in tints.iter().enumerate() {
        let k = k as f32;
        let mut mesh = Mesh::default();
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            let x = rect.left() + t * rect.width();
            let swell = (t * (5.2 + 1.3 * k) + 1.9 * k).sin() * 0.06
                + (t * (2.3 + 0.7 * k) + 0.8 * k).cos() * 0.05;
            let y = rect.top() + rect.height() * (0.34 + 0.22 * k + swell);
            mesh.colored_vertex(Pos2::new(x, y), *color);
            mesh.colored_vertex(Pos2::new(x, rect.bottom()), *color);
            if i > 0 {
                let n = 2 * i as u32;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n + 1, n);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
}

/// Réglure Seyès : trois lignes fines, une forte, et la marge.
fn notebook(painter: &Painter, rect: Rect, tints: &[Color32], scale: f32) {
    let [fine, strong, margin] = tints else {
        return;
    };
    let (step, width) = (9.0 * scale, scale.max(0.5));
    let square = 4.0 * step;
    let mut x = rect.left() + square;
    while x < rect.right() {
        painter.vline(x.round(), rect.y_range(), Stroke::new(width, *strong));
        x += square;
    }
    let lines = (rect.height() / step) as usize;
    for i in 1..=lines {
        let ink = if i % 4 == 0 { strong } else { fine };
        let y = (rect.top() + i as f32 * step).round();
        painter.hline(rect.x_range(), y, Stroke::new(width, *ink));
    }
    let x = (rect.left() + 2.0 * square).round();
    painter.vline(x, rect.y_range(), Stroke::new(2.0 * width, *margin));
}

/// Voile de la couleur du fond sur la colonne du texte, aux bords fondus.
fn veil(painter: &Painter, rect: Rect, calm: Rangef, base: Color32) {
    const FADE: f32 = 60.0;
    let (clear, full) = (Color32::TRANSPARENT, base.gamma_multiply(0.8));
    let mut mesh = Mesh::default();
    for (i, (x, color)) in [
        (calm.min - FADE, clear),
        (calm.min, full),
        (calm.max, full),
        (calm.max + FADE, clear),
    ]
    .into_iter()
    .enumerate()
    {
        mesh.colored_vertex(Pos2::new(x, rect.top()), color);
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n + 1, n);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Pastilles et bâtonnets semés sur une grille, décalés d'une case à l'autre
/// par un hachage : le semis ne change jamais d'une image à la suivante.
fn confetti(painter: &Painter, rect: Rect, tints: &[Color32], scale: f32, calm: Option<Rangef>) {
    let cell = 74.0 * scale;
    let hash = |x: u32, y: u32, k: u32| {
        let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ (k * 0x27D4_EB2F);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        h ^ (h >> 15)
    };
    let unit = |h: u32| (h % 1000) as f32 / 1000.0;
    for row in 0..=(rect.height() / cell) as u32 {
        for column in 0..=(rect.width() / cell) as u32 {
            let at = |k| unit(hash(column, row, k));
            let center = rect.min
                + cell
                    * Vec2::new(
                        column as f32 + 0.15 + 0.7 * at(1),
                        row as f32 + 0.15 + 0.7 * at(2),
                    );
            if calm.is_some_and(|c| c.expand(12.0).contains(center.x)) {
                continue;
            }
            let color = tints[hash(column, row, 3) as usize % tints.len()];
            if hash(column, row, 4) % 2 == 0 {
                painter.circle_filled(center, (4.0 + 4.0 * at(5)) * scale, color);
            } else {
                let along = Vec2::angled(at(6) * std::f32::consts::PI) * 8.0 * scale;
                let stroke = Stroke::new(6.0 * scale, color);
                painter.line_segment([center - along, center + along], stroke);
                painter.circle_filled(center - along, 3.0 * scale, color);
                painter.circle_filled(center + along, 3.0 * scale, color);
            }
        }
    }
}

/// Luminance relative d'une couleur opaque (WCAG).
fn luminance(c: Color32) -> f32 {
    let l = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, tirée vers l'encre du texte jusqu'à se lire sur tous les fonds.
fn readable(color: Color32, grounds: &[Color32], ink: Color32) -> Color32 {
    (0..=20)
        .map(|i| theme::mix(color, ink, i as f32 / 20.0))
        .find(|c| grounds.iter().all(|g| contrast(*c, *g) >= READABLE))
        .unwrap_or(ink)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tout_se_lit_sur_tous_les_fonds() {
        for dark in [false, true] {
            for style in STYLES.into_iter().chain([Style::Image]) {
                for accent in 0..theme::ACCENTS.len() {
                    let accent = theme::accent_text_of(accent, dark);
                    let grounds = style.grounds(dark);
                    let surface = style.surface(dark);
                    let accent = readable(accent, &grounds, surface.text);
                    for ground in grounds {
                        for ink in [surface.text, surface.muted, surface.warn, accent] {
                            let c = contrast(ink, ground);
                            assert!(c >= READABLE, "{style:?} sombre={dark} : {c:.2}");
                        }
                    }
                }
                // Les textes gris restent gris : le fond s'adapte à eux, sans
                // les confondre avec le texte principal.
                let drift = contrast(style.surface(dark).muted, theme::muted(dark));
                assert!(drift < 1.35, "{style:?} sombre={dark} : {drift:.2}");
            }
        }
    }

    #[test]
    fn contraste_de_reference() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.01);
    }

    #[test]
    fn l_image_couvre_sans_se_deformer() {
        // Photo en hauteur dans une fenêtre large : toute la largeur, un bandeau.
        let uv = cover(Vec2::new(600.0, 1200.0), Vec2::new(1200.0, 600.0));
        assert!((uv.width() - 1.0).abs() < 1e-5);
        assert!((uv.height() - 0.25).abs() < 1e-5);
        assert_eq!(uv.center(), Pos2::new(0.5, 0.5));
        let uv = cover(Vec2::new(1200.0, 600.0), Vec2::new(600.0, 600.0));
        assert!((uv.width() - 0.5).abs() < 1e-5 && (uv.height() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn un_ancien_fichier_recoit_le_fond_par_defaut() {
        let old: Backdrop = serde_json::from_str("{}").unwrap();
        assert_eq!(old, Backdrop::default());
        let text = serde_json::to_string(&Backdrop {
            style: Style::Image,
            image: Some("/tmp/a.jpg".into()),
        })
        .unwrap();
        let back: Backdrop = serde_json::from_str(&text).unwrap();
        assert_eq!(back.style, Style::Image);
        assert_eq!(back.image.as_deref(), Some("/tmp/a.jpg"));
    }
}

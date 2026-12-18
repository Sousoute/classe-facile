//! Grilles d'évaluation : bibliothèque de modèles, éditeur, et écran
//! d'évaluation où l'on touche une case par critère.

use super::*;
use crate::rubric::{MAX_LEVELS, Rubric, RubricLevel};

mod editor;
mod eval;
mod grid;
mod library;

pub(crate) enum RubricTarget {
    New,
    /// Une grille modèle : son rang à l'ouverture et son contenu d'alors,
    /// pour la retrouver si la liste a bougé entre-temps.
    Template(usize, Rubric),
    /// La grille copiée dans une évaluation du carnet (rang dans la classe).
    Grade(usize),
}

pub(crate) struct RubricEditor {
    pub(crate) target: RubricTarget,
    pub(crate) draft: Rubric,
    /// Des élèves sont déjà évalués : on corrige les textes et les poids,
    /// sans ajouter ni retirer de niveaux ou de critères.
    pub(crate) locked: bool,
    pub(crate) error: String,
}

impl RubricEditor {
    /// Éditeur de la grille d'une évaluation : il désigne l'évaluation par
    /// son rang dans la classe, il ne vaut plus pour une autre classe.
    pub(crate) fn is_for_grade(&self) -> bool {
        matches!(self.target, RubricTarget::Grade(_))
    }
}

/// Couleur d'un niveau : vert pour le meilleur, jaune au milieu, rouge pour
/// le plus faible, quel que soit le nombre de niveaux.
pub(crate) fn level_color(index: usize, count: usize) -> Color32 {
    const GOOD: [f32; 3] = [189.0, 204.0, 118.0];
    const MID: [f32; 3] = [242.0, 198.0, 76.0];
    const LOW: [f32; 3] = [229.0, 96.0, 92.0];
    let t = if count <= 1 {
        0.0
    } else {
        index as f32 / (count - 1) as f32
    };
    let (a, b, k) = if t <= 0.5 {
        (GOOD, MID, t * 2.0)
    } else {
        (MID, LOW, (t - 0.5) * 2.0)
    };
    let mix = |i: usize| (a[i] + (b[i] - a[i]) * k).round() as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

fn centered_galley(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(20.0));
    job.halign = egui::Align::Center;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn paint_centered(painter: &egui::Painter, rect: egui::Rect, galley: Arc<egui::Galley>) {
    let pos = Pos2::new(rect.center().x, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, INK);
}

fn format_score(score: f32) -> String {
    format!("{score:.2}").replace('.', ",")
}

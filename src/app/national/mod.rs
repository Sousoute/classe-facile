//! Évaluations nationales : la classe domaine par domaine, les groupes de
//! besoin qui en sortent, et la fiche de chaque élève, dessinée comme celle du
//! ministère pour que les parents la reconnaissent.

use super::*;
use crate::national::{Change, Level, NationalEval, PageReading, Subject};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod class;
mod grid;
mod import;
mod sheet;
mod student;

use sheet::paint_sheet;

const RED: Color32 = Color32::from_rgb(214, 84, 84);
const ORANGE: Color32 = Color32::from_rgb(226, 146, 40);
const GREEN: Color32 = Color32::from_rgb(46, 150, 84);

pub(crate) fn level_color(level: Option<Level>, dark: bool) -> Color32 {
    match level {
        Some(Level::ABesoins) => RED,
        Some(Level::Fragile) => ORANGE,
        Some(Level::Satisfaisant) => GREEN,
        None => theme::muted(dark),
    }
}

/// Couleur d'un niveau dans les barres de la classe (« pas d'évaluation » :
/// la couleur d'une piste vide).
fn band_color(level: Option<Level>, dark: bool) -> Color32 {
    if level.is_none() {
        theme::track(dark)
    } else {
        level_color(level, dark)
    }
}

#[derive(Default)]
pub(crate) struct NationalUi {
    subject: Subject,
    /// Groupe affiché : domaine et niveau (`None` : non évalués).
    filter: Option<(usize, Option<Level>)>,
    /// Élève dont la fiche est ouverte.
    student: Option<u64>,
    /// Fiches lues, en attente de vérification.
    import: Option<Vec<ImportItem>>,
}

impl NationalUi {
    /// Oublie ce qui appartient à la classe quittée : groupe affiché, fiche
    /// ouverte et import en cours (ses élèves ont été reconnus dans cette
    /// classe-là). La matière reste.
    pub(crate) fn forget_class(&mut self) {
        *self = Self {
            subject: self.subject,
            ..Self::default()
        };
    }
}

pub(crate) struct ImportItem {
    include: bool,
    student: Option<u64>,
    source: PathBuf,
    reading: PageReading,
}

impl ImportItem {
    fn pick(&self) -> crate::national::Pick {
        crate::national::Pick {
            include: self.include,
            student: self.student,
            subject: self.reading.subject,
        }
    }
}

/// Un élève de la classe et sa fiche la plus récente dans la matière.
struct Line<'a> {
    id: u64,
    name: &'a str,
    eval: Option<&'a NationalEval>,
}

/// Libellé calé à gauche dans une case de largeur fixe.
fn left_label(ui: &mut egui::Ui, size: [f32; 2], label: egui::Label) -> egui::Response {
    ui.allocate_ui_with_layout(
        Vec2::from(size),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(Vec2::from(size));
            ui.add(label)
        },
    )
    .inner
}

/// Titre d'une carte.
fn card_title(text: impl Into<String>, dark: bool) -> RichText {
    RichText::new(text)
        .size(17.0)
        .family(theme::bold())
        .color(theme::text(dark))
}

impl ClasseFacileApp {
    pub(crate) fn national_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        let Some(class) = self.current() else {
            return;
        };
        let class_name = class.name.clone();
        let students: Vec<(u64, String, Vec<NationalEval>)> = class
            .students
            .iter()
            .map(|s| (s.id, s.display_name(order), s.national.clone()))
            .collect();
        let subject = self.national.subject;
        let with = students.iter().filter(|s| !s.2.is_empty()).count();
        Self::heading(
            ui,
            "Évaluations nationales",
            &format!(
                "{class_name} • début de 6e • {with} élève{} sur {} avec des résultats",
                if with > 1 { "s" } else { "" },
                students.len()
            ),
        );
        ui.add_space(12.0);
        widgets::tab_row(ui, |ui| {
            for s in Subject::ALL {
                if widgets::tab_item(ui, s.label(), subject == s).clicked() {
                    self.national.subject = s;
                    self.national.filter = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Self::accent_button(ui, "Importer des fiches (PDF)…") {
                    self.national_pick_files();
                }
            });
        });
        ui.add_space(10.0);
        if students.is_empty() {
            Self::card(ui, |ui| {
                ui.label("Ajoutez des élèves pour saisir leurs résultats.");
            });
            return;
        }
        if with == 0 {
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(card_title("Aucun résultat pour l’instant.", dark).size(16.0));
                ui.label(
                    RichText::new(
                        "Scannez les fiches individuelles (avec l’appareil photo ou le scanner du \
                         téléphone) et importez les PDF : un fichier par élève ou toute la classe \
                         dans un seul fichier, une fiche par page. Les barres sont mesurées sur \
                         l’image et l’élève est retrouvé grâce à son nom. Vous vérifiez avant \
                         d’enregistrer. Sans scan, cliquez sur un élève ci-dessous pour saisir \
                         ses résultats à la main.",
                    )
                    .color(theme::muted(dark)),
                );
            });
            ui.add_space(12.0);
        }

        let lines: Vec<Line> = students
            .iter()
            .map(|(id, name, evals)| Line {
                id: *id,
                name,
                eval: crate::national::latest(evals, subject),
            })
            .collect();
        let evals: Vec<&NationalEval> = lines.iter().filter_map(|l| l.eval).collect();
        let names = crate::national::domain_names(&evals, subject);
        if !evals.is_empty() {
            self.national_class(ui, &lines, &evals, &names, dark);
            ui.add_space(12.0);
        }
        self.national_grid(ui, &lines, &names, subject, dark);

        let ctx = ui.ctx().clone();
        self.national_student_window(&ctx);
        self.national_import_window(&ctx);
    }
}

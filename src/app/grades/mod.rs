//! Écran « Carnet de notes » : barre d'outils et page (ce fichier),
//! formulaires de création et de modification (`forms`), statistiques,
//! appréciations et vue « Par évaluation » (`summary`). Le tableau lui-même
//! est dans `gradebook` ; les règles, dans `crate::grading`.

mod forms;
mod summary;

use super::*;
use crate::grading;
use std::collections::HashMap;

/// État de l'écran, gardé d'une image à l'autre.
pub(crate) struct Grades {
    /// Formulaire « Créer une évaluation », s'il est ouvert.
    new: Option<forms::NewForm>,
    /// Carte « Modifier l'évaluation », si elle est ouverte.
    edit: Option<forms::EditForm>,
    /// Évaluation dont la suppression attend confirmation.
    delete_pending: Option<usize>,
    /// Onglet proposé pour la prochaine évaluation.
    last_period: String,
    notes: summary::Appreciations,
    csv_message: String,
    /// Classe pour laquelle les brouillons ci-dessus ont été ouverts.
    class: Option<usize>,
}

impl Default for Grades {
    fn default() -> Self {
        Self {
            new: None,
            edit: None,
            delete_pending: None,
            last_period: "Trimestre 1".into(),
            notes: Default::default(),
            csv_message: String::new(),
            class: None,
        }
    }
}

impl Grades {
    /// Oublie tout ce qui désigne une évaluation ou un élève de la classe
    /// affichée : à appeler quand la classe change ou que les données sont
    /// remplacées, sinon un brouillon s'enregistrerait dans la mauvaise classe.
    pub(crate) fn forget_class(&mut self) {
        self.new = None;
        self.edit = None;
        self.delete_pending = None;
        self.notes = Default::default();
        self.class = None;
    }

    pub(crate) fn stop_editing(&mut self) {
        self.edit = None;
    }

    /// Un onglet est choisi : la prochaine évaluation y sera rangée.
    pub(crate) fn tab_chosen(&mut self, period: &str) {
        self.last_period = period.to_owned();
        if let Some(form) = &mut self.new {
            form.period = period.to_owned();
        }
    }

    /// Un onglet est renommé (`old`) ou créé (`None`).
    pub(crate) fn period_renamed(&mut self, old: Option<&str>, name: &str) {
        if old.is_none() || old == Some(self.last_period.as_str()) {
            self.last_period = name.to_owned();
        }
        if let Some(form) = &mut self.new
            && (old.is_none() || old == Some(form.period.as_str()))
        {
            form.period = name.to_owned();
        }
        if old == Some(self.notes.period.as_str()) {
            self.notes.rename_period(name);
        }
    }
}

/// Élève tel que l'écran l'affiche.
struct Pupil {
    id: u64,
    name: String,
}

/// Évaluation telle que l'écran l'affiche.
struct Column {
    index: usize,
    title: String,
    date: String,
    max: f32,
    coefficient: f32,
    period: String,
    rubric: bool,
    /// Case de chaque élève, dans l'ordre de `View::students`.
    cells: Vec<String>,
}

/// Copie de ce qu'affiche l'écran, prise au début de l'image.
struct View {
    class_name: String,
    periods: Vec<String>,
    students: Vec<Pupil>,
    grades: Vec<Column>,
    /// Évaluations de l'onglet affiché.
    shown: Vec<usize>,
    /// Statistiques de l'onglet affiché.
    summary: Option<grading::Summary>,
}

impl View {
    fn new(class: &Classroom, order: StudentOrder, tab: &str) -> Self {
        let in_tab = |g: &Grade| tab == gradebook::ALL_TABS || g.period == tab;
        let students: Vec<Pupil> = class
            .students
            .iter()
            .map(|s| {
                let (a, b) = s.name_parts(order);
                Pupil {
                    id: s.id,
                    name: format!("{a} {b}"),
                }
            })
            .collect();
        let ids: Vec<u64> = students.iter().map(|s| s.id).collect();
        Self {
            class_name: class.name.clone(),
            periods: class.periods.clone(),
            grades: class
                .grades
                .iter()
                .enumerate()
                .map(|(index, g)| Column {
                    index,
                    title: g.title.clone(),
                    date: g.date.clone(),
                    max: g.max,
                    coefficient: g.coefficient,
                    period: g.period.clone(),
                    rubric: g.rubric.is_some(),
                    cells: ids.iter().map(|id| g.cell_text(*id)).collect(),
                })
                .collect(),
            shown: class
                .grades
                .iter()
                .enumerate()
                .filter(|(_, g)| in_tab(g))
                .map(|(i, _)| i)
                .collect(),
            summary: grading::summary(class.grades.iter().filter(|g| in_tab(g)), &ids),
            students,
        }
    }

    fn name_of(&self, id: u64) -> &str {
        self.students
            .iter()
            .find(|s| s.id == id)
            .map_or("", |s| s.name.as_str())
    }
}

/// Ce que demandent les boutons de l'écran, traité en fin d'image.
#[derive(Default)]
struct Requests {
    edit: Option<usize>,
    delete: Option<usize>,
    /// Évaluer avec la grille : (évaluation, élève).
    eval: Option<(usize, Option<u64>)>,
}

impl ClasseFacileApp {
    pub(crate) fn grades_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.pronote_window(&ctx);
        if self.rubric_eval.is_some() {
            self.rubric_eval_page(ui);
            return;
        }
        if self.grades.class != Some(self.data.active_class) {
            self.grades.forget_class();
            self.grades.class = Some(self.data.active_class);
        }
        let order = self.data.student_order;
        let Some(view) = self
            .current()
            .map(|c| View::new(c, order, &self.selected_period))
        else {
            return;
        };
        Self::heading(
            ui,
            "Carnet de notes",
            &format!("Évaluations et résultats • {}", view.class_name),
        );
        ui.add_space(14.0);
        self.gradebook_tabs(ui);
        ui.add_space(8.0);
        self.grades_toolbar(ui, &view);
        if !self.grades.csv_message.is_empty() {
            ui.label(RichText::new(&self.grades.csv_message).color(GREEN));
        }
        if self.show_rubrics {
            ui.add_space(10.0);
            self.rubric_library_card(ui);
        }
        let mut requests = Requests::default();
        if self.grades.new.is_some() {
            ui.add_space(10.0);
            self.new_grade_card(ui, &view, &mut requests);
        }
        ui.add_space(14.0);
        if view.shown.is_empty() && self.gradebook_compact {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(if view.grades.is_empty() {
                        "Aucune évaluation pour le moment."
                    } else {
                        "Aucune évaluation pour cette période."
                    })
                    .color(theme::muted(ui.visuals().dark_mode)),
                );
            });
        }
        if self.grades.edit.is_some() {
            self.edit_grade_card(ui, &view, &mut requests);
        }
        if !self.gradebook_compact {
            self.grades_sheet(ui, &mut requests);
        }
        ui.add_space(10.0);
        self.grades_stats(ui, &view);
        ui.add_space(12.0);
        self.appreciations_card(ui, &view);
        if self.gradebook_compact {
            self.grade_cards(ui, &view, &mut requests);
        }
        if let Some(index) = requests.delete {
            self.grades.delete_pending = Some(index);
            self.pronote_grade = None;
        }
        if let Some(index) = requests.edit {
            self.begin_edit_grade(index);
        }
        if let Some((index, student)) = requests.eval {
            self.open_rubric_eval(index, student);
        }
        self.confirm_grade_delete(ui, &view);
    }

    fn grades_toolbar(&mut self, ui: &mut egui::Ui, view: &View) {
        ui.horizontal(|ui| {
            if Self::accent_button(ui, "+  Évaluation") {
                self.toggle_new_grade(view);
            }
            if ui
                .add(
                    egui::Button::new("Grilles d’évaluation…")
                        .selected(self.show_rubrics)
                        .min_size(Vec2::new(0.0, 40.0)),
                )
                .on_hover_text("Créer ou modifier les grilles de critères (récitation, oral…)")
                .clicked()
            {
                self.show_rubrics = !self.show_rubrics;
                if !self.show_rubrics {
                    self.rubric_editor = None;
                }
            }
            ui.add_space(8.0);
            if let Some(i) = widgets::segmented(
                ui,
                &["Tableau", "Par évaluation"],
                usize::from(self.gradebook_compact),
            ) {
                self.gradebook_compact = i == 1;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Export CSV").clicked() {
                    self.export_grades_csv();
                }
                if !self.gradebook_compact {
                    ui.label(
                        RichText::new("Raccourcis de saisie")
                            .size(12.5)
                            .color(theme::muted(ui.visuals().dark_mode)),
                    )
                    .on_hover_text(
                        "Cliquez une case et tapez la note : Entrée descend, Tab passe à droite, \
                         Échap annule.\nABS (absent) et DISP (dispensé) ne comptent pas ; \
                         NR (non rendu) compte 0.\nEn-tête : clic pour modifier, clic droit \
                         pour trier ou supprimer.",
                    );
                }
            });
        });
    }

    /// Vue « Tableau » : la grille de saisie (son mode d'emploi est en infobulle).
    fn grades_sheet(&mut self, ui: &mut egui::Ui, requests: &mut Requests) {
        let sheet = self.gradebook_sheet(ui);
        requests.edit = requests.edit.or(sheet.edit);
        requests.delete = requests.delete.or(sheet.delete);
        requests.eval = requests.eval.or(sheet.eval);
        if sheet.pronote.is_some() {
            self.pronote_grade = sheet.pronote;
        }
    }

    pub(crate) fn export_grades_csv(&mut self) {
        let Some(class) = self.current() else { return };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("carnet-notes.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        let result = fs::File::create(&path)
            .map_err(|error| error.to_string())
            .and_then(|file| {
                crate::export::write_grades_csv(class, std::io::BufWriter::new(file))
                    .map_err(|error| error.to_string())
            });
        self.grades.csv_message = match result {
            Ok(()) => format!("Export CSV enregistré dans {}", path.display()),
            Err(error) => format!("Échec de l’export CSV : {error}"),
        };
    }

    fn confirm_grade_delete(&mut self, ui: &egui::Ui, view: &View) {
        let Some(index) = self.grades.delete_pending else {
            return;
        };
        let title = view
            .grades
            .get(index)
            .map_or("cette évaluation", |g| g.title.as_str());
        egui::Window::new("Confirmer la suppression de l’évaluation")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.colored_label(
                    Color32::from_rgb(190, 67, 67),
                    format!(
                        "Supprimer définitivement l’évaluation « {title} » et toutes ses notes ?"
                    ),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Annuler").clicked() {
                        self.grades.delete_pending = None;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Supprimer définitivement").color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(190, 67, 67)),
                        )
                        .clicked()
                    {
                        self.delete_grade(index);
                    }
                });
            });
    }

    fn delete_grade(&mut self, index: usize) {
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut()
            && index < class.grades.len()
        {
            class.grades.remove(index);
        }
        save(&self.data);
        self.grades.delete_pending = None;
        if let Some(form) = &mut self.grades.edit {
            match grading::index_after_removal(form.index, index) {
                Some(shifted) => form.index = shifted,
                None => self.grades.edit = None,
            }
        }
        self.toast("Évaluation supprimée.");
    }
}

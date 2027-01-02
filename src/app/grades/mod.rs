//! Écran « Carnet de notes » : en-tête, menu et page (ce fichier), formulaire
//! de la vue « Par évaluation » (`forms`), statistiques et appréciations
//! (`summary`). Le tableau et la fiche d'une évaluation sont dans
//! `gradebook` ; les règles, dans `crate::grading`.

mod forms;
mod summary;

use super::*;
use crate::grading;
use std::collections::HashMap;

/// État de l'écran, gardé d'une image à l'autre.
#[derive(Default)]
pub(crate) struct Grades {
    /// Carte « Modifier l'évaluation » de la vue « Par évaluation ».
    edit: Option<forms::EditForm>,
    /// Évaluation dont la suppression attend confirmation.
    delete_pending: Option<usize>,
    /// Dernière période choisie, proposée pour la prochaine évaluation.
    last_period: Option<String>,
    notes: summary::Appreciations,
    /// Classe pour laquelle les brouillons ci-dessus ont été ouverts.
    class: Option<usize>,
}

impl Grades {
    /// Oublie tout ce qui désigne une évaluation ou un élève de la classe
    /// affichée : à appeler quand la classe change ou que les données sont
    /// remplacées, sinon un brouillon s'enregistrerait dans la mauvaise classe.
    pub(crate) fn forget_class(&mut self) {
        self.edit = None;
        self.delete_pending = None;
        self.notes = Default::default();
        self.class = None;
    }

    pub(crate) fn stop_editing(&mut self) {
        self.edit = None;
    }

    /// Les données viennent d'être annulées ou rétablies : les textes affichés
    /// se relisent.
    pub(crate) fn reload(&mut self) {
        self.notes.reload();
    }

    /// Une appréciation est en cours de rédaction, pas encore sur le disque.
    pub(crate) fn unsaved(&self) -> bool {
        self.notes.unsaved()
    }

    /// Une période est choisie : la prochaine évaluation y sera rangée.
    pub(crate) fn period_chosen(&mut self, period: &str) {
        self.last_period = Some(period.to_owned());
    }

    /// Une période est renommée (`old`) ou créée (`None`).
    pub(crate) fn period_renamed(&mut self, old: Option<&str>, name: &str) {
        if old.is_none() || old == self.last_period.as_deref() {
            self.last_period = Some(name.to_owned());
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
    periods: Vec<String>,
    students: Vec<Pupil>,
    grades: Vec<Column>,
    /// Évaluations de la période affichée.
    shown: Vec<usize>,
    /// Statistiques de la période affichée.
    summary: Option<grading::Summary>,
}

impl View {
    fn new(class: &Classroom, order: StudentOrder, period: &str) -> Self {
        let in_period = |g: &Grade| period == gradebook::ALL_TABS || g.period == period;
        let students: Vec<Pupil> = class
            .students
            .iter()
            .map(|s| Pupil {
                id: s.id,
                name: s.display_name(order),
            })
            .collect();
        let ids: Vec<u64> = students.iter().map(|s| s.id).collect();
        Self {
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
                .filter(|(_, g)| in_period(g))
                .map(|(i, _)| i)
                .collect(),
            summary: grading::summary(class.grades.iter().filter(|g| in_period(g)), &ids),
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

impl Requests {
    fn add(&mut self, sheet: &gradebook::SheetRequests) {
        self.delete = self.delete.or(sheet.delete);
        self.eval = self.eval.or(sheet.eval);
    }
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
        let mut requests = Requests::default();
        self.grades_header(ui);
        self.period_editor(ui);
        ui.add_space(12.0);
        if self.show_rubrics {
            self.rubric_library_card(ui);
            ui.add_space(20.0);
        }
        if view.students.is_empty() && view.shown.is_empty() {
            if empty_state(
                ui,
                "Cette classe n’a pas encore d’élèves.",
                "Ajouter des élèves",
            ) {
                self.page = Page::Eleves;
            }
        } else if view.shown.is_empty() {
            let text = if view.grades.is_empty() {
                "Aucune évaluation pour le moment."
            } else {
                "Aucune évaluation dans cette période."
            };
            ui.add_space(8.0);
            ui.label(
                RichText::new(text)
                    .size(16.0)
                    .color(theme::muted(ui.visuals().dark_mode)),
            );
        } else if self.gradebook_compact {
            // Un historique de frappe par évaluation : Ctrl+Z n'y ramène pas
            // les notes d'une autre.
            let edited = self.grades.edit.as_ref().map(|form| form.index);
            ui.push_id(edited, |ui| self.edit_grade_card(ui, &view, &mut requests));
            self.grade_cards(ui, &view, &mut requests);
        } else {
            let sheet = self.gradebook_sheet(ui);
            requests.add(&sheet);
        }
        let card = self.evaluation_card(&ctx);
        requests.add(&card);
        if card.pronote.is_some() {
            self.pronote_grade = card.pronote;
        }
        if !view.students.is_empty() {
            ui.add_space(36.0);
            summary::grades_stats(ui, &view);
            self.appreciations_section(ui, &view);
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

    /// Largeur du carnet : le tableau s'élargit avec le nombre d'évaluations.
    pub(crate) fn grades_width(&self) -> f32 {
        if self.rubric_eval.is_some() {
            return f32::INFINITY;
        }
        let shown = self.current().map_or(0, |class| {
            let all = self.selected_period == gradebook::ALL_TABS;
            let shown = |g: &&Grade| all || g.period == self.selected_period;
            class.grades.iter().filter(shown).count()
        });
        gradebook::sheet_width(if self.gradebook_compact { 0 } else { shown })
    }

    /// Période proposée pour une nouvelle évaluation : celle qui est affichée,
    /// sinon la dernière choisie, sinon le trimestre en cours.
    pub(crate) fn period_for_new_grade(&self) -> String {
        let periods = self
            .current()
            .map(|c| c.periods.as_slice())
            .unwrap_or_default();
        let by_date = crate::fluency::period_of(&crate::library::today()).to_owned();
        [
            Some(&self.selected_period),
            self.grades.last_period.as_ref(),
            Some(&by_date),
        ]
        .into_iter()
        .flatten()
        .find(|p| periods.contains(p))
        .or(periods.first())
        .unwrap_or(&by_date)
        .clone()
    }

    /// La période en titre ; à droite, « Ajouter une évaluation » et le menu
    /// des actions plus rares.
    fn grades_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.period_title(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let add = widgets::text_action(ui, "Ajouter une évaluation", 15.0);
                if add.clicked() {
                    self.open_new_grade(add.rect);
                }
                ui.add_space(10.0);
                let more = widgets::icon_button(ui, Icon::More, "Autres actions");
                self.grades_menu(&more);
            });
        });
    }

    fn grades_menu(&mut self, button: &egui::Response) {
        let mut colors = self.data.sheet_colors;
        let mut export = false;
        let mut podium = false;
        let mut term = false;
        widgets::menu(button, 240.0, |ui| {
            let other = if self.gradebook_compact {
                "Voir le tableau"
            } else {
                "Voir par évaluation"
            };
            if ui.button(other).clicked() {
                self.gradebook_compact = !self.gradebook_compact;
                self.grades.edit = None;
                self.sheet.close_card();
            }
            if !self.gradebook_compact {
                let row = egui::Button::selectable(colors, "Notes en couleur");
                if ui
                    .add(row)
                    .on_hover_text("Un fond vert, jaune ou rouge selon la note")
                    .clicked()
                {
                    colors = !colors;
                }
            }
            ui.separator();
            let rubrics = if self.show_rubrics {
                "Fermer les grilles d’évaluation"
            } else {
                "Grilles d’évaluation…"
            };
            if ui
                .button(rubrics)
                .on_hover_text("Créer ou modifier les grilles de critères (exposé, oral…)")
                .clicked()
            {
                self.show_rubrics = !self.show_rubrics;
                if !self.show_rubrics {
                    self.rubric_editor = None;
                }
            }
            export = ui.button("Exporter en CSV…").clicked();
            term = ui
                .button("Bilans des élèves…")
                .on_hover_text("La courbe des notes de chacun, à l’écran ou en PDF")
                .clicked();
            podium = ui.button("Podium de la période…").clicked();
            ui.separator();
            ui.menu_button("Raccourcis de saisie", |ui| {
                ui.set_min_width(300.0);
                ui.spacing_mut().interact_size.y = 24.0;
                for (key, effect) in [
                    ("Entrée ou ↓", "note enregistrée, élève suivant"),
                    ("↑", "élève précédent"),
                    ("Tab", "évaluation suivante"),
                    ("Échap", "abandonner la saisie"),
                    ("ABS", "absent, ne compte pas"),
                    ("DISP", "dispensé, ne compte pas"),
                    ("NR", "non rendu, compte 0"),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [90.0, 20.0],
                            egui::Label::new(RichText::new(key).family(theme::bold()))
                                .halign(egui::Align::LEFT),
                        );
                        ui.label(effect);
                    });
                }
            });
        });
        if colors != self.data.sheet_colors {
            self.data.sheet_colors = colors;
            save(&self.data);
        }
        if export {
            self.export_grades_csv();
        }
        if podium {
            self.open_podium();
        }
        if term {
            self.open_first_term();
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
        self.toast(match result {
            Ok(()) => format!("Export CSV enregistré dans {}", path.display()),
            Err(error) => format!("Échec de l’export CSV : {error}"),
        });
    }

    fn confirm_grade_delete(&mut self, ui: &egui::Ui, view: &View) {
        let Some(index) = self.grades.delete_pending else {
            return;
        };
        let Some(grade) = view.grades.get(index) else {
            self.grades.delete_pending = None;
            return;
        };
        let marked = grade.cells.iter().filter(|c| !c.is_empty()).count();
        let lost = match marked {
            0 => "Elle ne contient aucune note.".to_owned(),
            1 => "Sa note sera supprimée avec elle.".to_owned(),
            n => format!("Ses {n} notes seront supprimées avec elle."),
        };
        let title = format!("Supprimer «\u{a0}{}\u{a0}» ?", grade.title.trim());
        let text = format!("{lost} Ctrl+Z permet de revenir en arrière.");
        match widgets::confirm(ui.ctx(), &title, &text, "Supprimer") {
            Some(true) => self.delete_grade(index),
            Some(false) => self.grades.delete_pending = None,
            None => {}
        }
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

/// Rien à montrer encore : une phrase et ce qu'on peut faire. Vrai au clic.
fn empty_state(ui: &mut egui::Ui, text: &str, action: &str) -> bool {
    ui.add_space(8.0);
    ui.label(
        RichText::new(text)
            .size(16.0)
            .color(theme::muted(ui.visuals().dark_mode)),
    );
    widgets::text_action(ui, action, 15.0).clicked()
}

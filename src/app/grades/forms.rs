//! Carte « Modifier l'évaluation » de la vue « Par évaluation » : l'en-tête et
//! toutes les notes, enregistrés d'un seul coup.

use super::*;
use crate::dates;

pub(super) struct EditForm {
    pub(super) index: usize,
    header: grading::Form,
    /// Case saisie pour chaque élève (par identifiant).
    scores: HashMap<u64, String>,
    /// Pourquoi le dernier enregistrement a été refusé.
    error: String,
}

impl ClasseFacileApp {
    pub(crate) fn begin_edit_grade(&mut self, index: usize) {
        let Some(class) = self.current() else {
            return;
        };
        let Some(grade) = class.grades.get(index) else {
            return;
        };
        let form = EditForm {
            index,
            header: grading::Form::of(grade),
            scores: class
                .students
                .iter()
                .map(|s| (s.id, grade.cell_text(s.id)))
                .collect(),
            error: String::new(),
        };
        self.grades.edit = Some(form);
    }

    pub(super) fn edit_grade_card(&mut self, ui: &mut egui::Ui, view: &View, req: &mut Requests) {
        let Some(mut form) = self.grades.edit.take() else {
            return;
        };
        let Some(column) = view.grades.get(form.index) else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let mut keep_open = true;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Modifier l’évaluation")
                    .size(16.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (label, text, width) in [
                    ("Nom", &mut form.header.title, 164.0),
                    ("Date", &mut form.header.date, 106.0),
                    ("Sur", &mut form.header.max, 50.0),
                    ("Coefficient", &mut form.header.coefficient, 50.0),
                ] {
                    ui.label(label);
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .margin(widgets::FIELD)
                            .desired_width(width),
                    );
                }
                gradebook::period_combo(
                    ui,
                    "edit_grade_period",
                    &mut form.header.period,
                    &view.periods,
                    150.0,
                );
            });
            if !view.students.is_empty() {
                ui.add_space(10.0);
                edit_scores(ui, &mut form.scores, view, column.rubric);
            }
            ui.add_space(8.0);
            if !form.error.is_empty() {
                ui.label(RichText::new(&form.error).color(theme::urgent(dark)));
            }
            ui.horizontal_wrapped(|ui| {
                if Self::accent_button(ui, "Enregistrer") {
                    match self.save_edited_grade(&form, view, column) {
                        Ok(()) => {
                            keep_open = false;
                            self.toast("Notes enregistrées.");
                        }
                        Err(message) => form.error = message,
                    }
                }
                if ui.button("Annuler").clicked() {
                    keep_open = false;
                }
                if column.rubric && ui.button("Évaluer avec la grille").clicked() {
                    req.eval = Some((form.index, None));
                }
                if ui.button("Copier pour Pronote…").clicked() {
                    self.pronote_grade = Some(form.index);
                }
                if ui.button("Supprimer…").clicked() {
                    req.delete = Some(form.index);
                }
            });
        });
        ui.add_space(10.0);
        if keep_open {
            self.grades.edit = Some(form);
        }
    }

    /// Applique la carte : tout est valable, ou rien ne change.
    fn save_edited_grade(
        &mut self,
        form: &EditForm,
        view: &View,
        column: &Column,
    ) -> Result<(), String> {
        let Some(mut grade) = self
            .current()
            .and_then(|c| c.grades.get(form.index))
            .cloned()
        else {
            return Err("Cette évaluation n’existe plus.".into());
        };
        if !column.rubric
            && let Some(max) = parse_decimal(&form.header.max).filter(|m| *m > 0.0)
        {
            let typed = view.students.iter().map(|s| {
                let text = form.scores.get(&s.id).map_or("", String::as_str);
                (s.id, text)
            });
            let cells = grading::parse_cells(typed, max).map_err(|id| {
                format!(
                    "Note refusée pour {} : un nombre entre 0 et {}, ABS, DISP, NR, ou rien.",
                    view.name_of(id),
                    format_score(max)
                )
            })?;
            grading::apply_cells(&mut grade, &cells);
        }
        let today = dates::today();
        form.header.apply_all(&mut grade, today)?;
        self.push_undo_snapshot();
        if let Some(slot) = self
            .current_mut()
            .and_then(|c| c.grades.get_mut(form.index))
        {
            *slot = grade;
        }
        save(&self.data);
        Ok(())
    }
}

/// Une case par élève, aux mêmes places que dans la carte de l'évaluation. Les
/// notes calculées par une grille sont affichées seulement.
fn edit_scores(ui: &mut egui::Ui, scores: &mut HashMap<u64, String>, view: &View, rubric: bool) {
    const FIELD: f32 = 76.0;
    let place = summary::in_columns(ui, view.students.len(), 37.0);
    // Les cases se posent à part : elles ne déplacent pas la suite de la carte.
    let mut cells = ui.new_child(egui::UiBuilder::new().id_salt("edit_scores"));
    for (k, student) in view.students.iter().enumerate() {
        let line = place(k);
        summary::pupil_name(&cells, &student.name, line, FIELD + 12.0);
        let text = scores.entry(student.id).or_default();
        if rubric {
            summary::pupil_mark(&cells, text, line);
            continue;
        }
        let field = line
            .with_min_x(line.right() - FIELD)
            .shrink2(Vec2::new(0.0, 3.0));
        let edit = egui::TextEdit::singleline(text)
            .margin(widgets::FIELD)
            .horizontal_align(egui::Align::RIGHT)
            .hint_text("–");
        cells.put(field, edit);
    }
}

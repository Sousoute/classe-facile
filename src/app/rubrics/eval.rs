//! Écran d'évaluation : une case par critère, élève par élève.

use super::*;

impl ClasseFacileApp {
    pub(crate) fn open_rubric_eval(&mut self, grade_index: usize, student_id: Option<u64>) {
        let Some(class) = self.current() else { return };
        let Some(grade) = class.grades.get(grade_index) else {
            return;
        };
        // Par défaut : le premier élève pas encore évalué.
        let student = student_id.or_else(|| {
            class
                .students
                .iter()
                .find(|s| grade.score_for(s.id).is_none())
                .or(class.students.first())
                .map(|s| s.id)
        });
        if let Some(student) = student {
            self.rubric_eval = Some((grade_index, student));
            self.grades.stop_editing();
        }
    }

    pub(crate) fn rubric_eval_page(&mut self, ui: &mut egui::Ui) {
        let Some((grade_index, student_id)) = self.rubric_eval else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        let found = self.current().and_then(|class| {
            let grade = class.grades.get(grade_index)?;
            let students = class
                .students
                .iter()
                .map(|s| (s.id, s.display_name(order), s.photo.clone()))
                .collect::<Vec<_>>();
            let done = class
                .students
                .iter()
                .filter(|s| grade.score_for(s.id).is_some())
                .count();
            Some((
                grade.title.clone(),
                grade.max,
                grade.rubric.clone()?,
                grade.rubric_choices_of(student_id).to_vec(),
                grade.score_for(student_id),
                students,
                done,
            ))
        });
        let Some((title, max, rubric, choices, score, students, done)) = found else {
            self.rubric_eval = None;
            return;
        };
        let Some(position) = students.iter().position(|s| s.0 == student_id) else {
            self.rubric_eval = students.first().map(|s| (grade_index, s.0));
            return;
        };
        let go_to = |offset: isize| -> u64 {
            let len = students.len() as isize;
            students[((position as isize + offset).rem_euclid(len)) as usize].0
        };
        let mut next_student = None;
        let mut close = false;

        // Barre du haut.
        ui.horizontal(|ui| {
            if ui.button("← Carnet de notes").clicked() {
                close = true;
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(&title)
                    .size(22.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(format!("Grille « {} » • sur {max}", rubric.name))
                    .color(theme::muted(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Modifier la grille")
                    .on_hover_text("Corriger les intitulés, les descripteurs ou les poids")
                    .clicked()
                {
                    let locked = self
                        .current()
                        .and_then(|c| c.grades.get(grade_index))
                        .is_some_and(|g| !g.rubric_choices.is_empty());
                    self.rubric_editor = Some(RubricEditor {
                        target: RubricTarget::Grade(grade_index),
                        draft: rubric.clone(),
                        locked,
                        error: String::new(),
                    });
                }
                if ui
                    .add_enabled(!choices.is_empty(), egui::Button::new("Effacer"))
                    .on_hover_text("Retirer toutes les cases cochées pour cet élève")
                    .clicked()
                {
                    self.push_undo_snapshot();
                    if let Some(grade) = self
                        .current_mut()
                        .and_then(|c| c.grades.get_mut(grade_index))
                    {
                        grade.clear_rubric(student_id);
                    }
                    save(&self.data);
                }
            });
        });
        ui.add_space(10.0);

        // Un éditeur ouvert pour une autre évaluation ne vaut pas pour celle-ci.
        if self.rubric_editor.as_ref().is_some_and(|e| {
            e.is_for_grade() && !matches!(e.target, RubricTarget::Grade(i) if i == grade_index)
        }) {
            self.rubric_editor = None;
        }
        if self
            .rubric_editor
            .as_ref()
            .is_some_and(RubricEditor::is_for_grade)
        {
            self.rubric_editor_card(ui);
            ui.add_space(10.0);
        }

        // Élève évalué et navigation.
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(RichText::new("◀").size(18.0)).min_size(Vec2::splat(40.0)))
                .on_hover_text("Élève précédent (flèche gauche)")
                .clicked()
            {
                next_student = Some(go_to(-1));
            }
            self.show_photo(ui, students[position].2.as_deref(), 44.0);
            let mut picked = student_id;
            egui::ComboBox::from_id_salt("rubric_student")
                .width(230.0)
                .selected_text(
                    RichText::new(&students[position].1)
                        .size(18.0)
                        .family(theme::bold()),
                )
                .show_ui(ui, |ui| {
                    for (id, name, _) in &students {
                        ui.selectable_value(&mut picked, *id, name);
                    }
                });
            if picked != student_id {
                next_student = Some(picked);
            }
            if ui
                .add(egui::Button::new(RichText::new("▶").size(18.0)).min_size(Vec2::splat(40.0)))
                .on_hover_text("Élève suivant (flèche droite)")
                .clicked()
            {
                next_student = Some(go_to(1));
            }
            ui.label(
                RichText::new(format!(
                    "{} / {}   •   {done} élève{} évalué{} sur {}",
                    position + 1,
                    students.len(),
                    if done > 1 { "s" } else { "" },
                    if done > 1 { "s" } else { "" },
                    students.len()
                ))
                .color(theme::muted(dark)),
            );
        });
        if ui.memory(|m| m.focused().is_none()) {
            if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                next_student = Some(go_to(1));
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                next_student = Some(go_to(-1));
            }
        }
        ui.add_space(10.0);

        // La grille.
        let mut clicked = None;
        let footer = 70.0;
        // Place réservée à la barre de défilement, pour qu'elle ne morde pas
        // sur la dernière colonne ; l'en-tête reste visible en défilant.
        let width = ui.available_width() - 14.0;
        Self::paint_rubric_grid(ui, &rubric, &choices, width, true);
        egui::ScrollArea::vertical()
            .id_salt("rubric_grid")
            .max_height((ui.available_height() - footer).max(160.0))
            .show(ui, |ui| {
                clicked = Self::paint_rubric_grid(ui, &rubric, &choices, width, false);
            });

        // Note.
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} critère{} évalué{} sur {}",
                    rubric.evaluated(&choices),
                    if rubric.evaluated(&choices) > 1 {
                        "s"
                    } else {
                        ""
                    },
                    if rubric.evaluated(&choices) > 1 {
                        "s"
                    } else {
                        ""
                    },
                    rubric.criteria.len()
                ))
                .color(theme::muted(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Self::accent_button(ui, "Élève suivant  ▶") {
                    next_student = Some(go_to(1));
                }
                ui.add_space(16.0);
                ui.label(
                    RichText::new(match score {
                        Some(score) => format!("{}/{max}", format_score(score)),
                        None => format!("—/{max}"),
                    })
                    .size(30.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
                );
            });
        });

        if let Some((criterion, level)) = clicked {
            self.push_undo_snapshot();
            if let Some(grade) = self
                .current_mut()
                .and_then(|c| c.grades.get_mut(grade_index))
            {
                grade.toggle_rubric_level(student_id, criterion, level);
            }
            save(&self.data);
        }
        if let Some(id) = next_student {
            self.rubric_eval = Some((grade_index, id));
        }
        if close {
            self.rubric_eval = None;
            self.rubric_editor = None;
        }
    }
}

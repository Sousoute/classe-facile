//! Éditeur d'une grille : niveaux, critères, poids, descripteurs.

use super::*;

impl ClasseFacileApp {
    pub(super) fn rubric_editor_card(&mut self, ui: &mut egui::Ui) {
        let Some(mut editor) = self.rubric_editor.take() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let mut close = false;
        let mut submit = false;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(match editor.target {
                    RubricTarget::New => "Nouvelle grille",
                    RubricTarget::Template(..) => "Modifier la grille",
                    RubricTarget::Grade(_) => "Modifier la grille de cette évaluation",
                })
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
            );
            if editor.locked {
                ui.label(
                    RichText::new(
                        "Des élèves sont déjà évalués : vous pouvez corriger les textes et les poids \
                         (les notes sont recalculées), pas ajouter ni retirer de niveaux ou de critères.",
                    )
                    .size(12.0)
                    .color(theme::warn_text(dark)),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Nom");
                ui.add(
                    egui::TextEdit::singleline(&mut editor.draft.name)
                        .margin(widgets::FIELD)
                        .hint_text("Ex. Exposé oral")
                        .desired_width(280.0),
                );
            });
            ui.add_space(8.0);

            let draft = &mut editor.draft;
            ui.label(RichText::new("Niveaux, du meilleur au plus faible").family(theme::bold()));
            let level_count = draft.levels.len();
            let mut remove_level = None;
            for (i, level) in draft.levels.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let (swatch, _) =
                        ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(swatch, 4.0, level_color(i, level_count));
                    ui.add(
                        egui::TextEdit::singleline(&mut level.label)
                            .margin(widgets::FIELD)
                            .desired_width(200.0),
                    );
                    let mut percent = (level.value * 100.0).round();
                    ui.add(
                        egui::DragValue::new(&mut percent)
                            .range(0.0..=100.0)
                            .speed(1.0)
                            .suffix(" % des points"),
                    );
                    level.value = percent / 100.0;
                    if !editor.locked
                        && level_count > 1
                        && ui
                            .small_button("×")
                            .on_hover_text("Retirer ce niveau")
                            .clicked()
                    {
                        remove_level = Some(i);
                    }
                });
            }
            if let Some(i) = remove_level {
                draft.levels.remove(i);
                for criterion in &mut draft.criteria {
                    if i < criterion.descriptors.len() {
                        criterion.descriptors.remove(i);
                    }
                }
            }
            if !editor.locked
                && draft.levels.len() < MAX_LEVELS
                && ui.small_button("+ Niveau").clicked()
            {
                draft.levels.push(RubricLevel {
                    label: format!("Niveau {}", draft.levels.len() + 1),
                    value: 0.0,
                });
            }
            draft.normalize();

            ui.add_space(10.0);
            ui.label(RichText::new("Critères").family(theme::bold()));
            let total = draft.total_weight();
            let count = draft.criteria.len();
            let level_labels = draft
                .levels
                .iter()
                .map(|l| l.label.clone())
                .collect::<Vec<_>>();
            let mut remove_criterion = None;
            let mut move_up = None;
            let descriptor_width =
                ((ui.available_width() - 20.0) / level_labels.len().max(1) as f32 - 22.0)
                    .max(120.0);
            for (r, criterion) in draft.criteria.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(theme::subtle_fill(dark))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut criterion.name)
                                    .margin(widgets::FIELD)
                                    .hint_text("Nom du critère")
                                    .desired_width(240.0),
                            );
                            ui.label("Poids");
                            ui.add(
                                egui::DragValue::new(&mut criterion.weight)
                                    .range(0.0..=100.0)
                                    .speed(1.0),
                            );
                            let share = if total > 0.0 {
                                criterion.weight.max(0.0) / total * 100.0
                            } else {
                                0.0
                            };
                            ui.label(
                                RichText::new(format!("= {share:.0} % de la note"))
                                    .color(theme::muted(dark)),
                            );
                            if !editor.locked {
                                if r > 0 && ui.small_button("↑").on_hover_text("Monter").clicked()
                                {
                                    move_up = Some(r);
                                }
                                if r + 1 < count
                                    && ui.small_button("↓").on_hover_text("Descendre").clicked()
                                {
                                    move_up = Some(r + 1);
                                }
                                if count > 1
                                    && ui
                                        .small_button("×")
                                        .on_hover_text("Retirer ce critère")
                                        .clicked()
                                {
                                    remove_criterion = Some(r);
                                }
                            }
                        });
                        ui.horizontal_top(|ui| {
                            for (i, descriptor) in criterion.descriptors.iter_mut().enumerate() {
                                ui.add(
                                    egui::TextEdit::multiline(descriptor)
                                        .margin(widgets::FIELD)
                                        .hint_text(&level_labels[i])
                                        .desired_rows(2)
                                        .desired_width(descriptor_width),
                                );
                            }
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some(r) = remove_criterion {
                draft.criteria.remove(r);
            }
            if let Some(r) = move_up {
                draft.criteria.swap(r - 1, r);
            }
            if !editor.locked && ui.small_button("+ Critère").clicked() {
                draft.criteria.push(crate::rubric::Criterion {
                    name: String::new(),
                    weight: 10.0,
                    descriptors: vec![String::new(); draft.levels.len()],
                });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if Self::accent_button(ui, "Enregistrer la grille") {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    close = true;
                }
            });
            if !editor.error.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &editor.error);
            }
        });

        if submit {
            editor.draft.name = editor.draft.name.trim().to_owned();
            match editor.draft.check() {
                Err(error) => editor.error = error,
                Ok(()) => {
                    self.push_undo_snapshot();
                    let draft = editor.draft.clone();
                    let mut message = "Grille enregistrée.";
                    match &editor.target {
                        RubricTarget::New => self.data.rubrics.push(draft),
                        RubricTarget::Template(index, original) => {
                            match crate::rubric::find_template(&self.data.rubrics, *index, original)
                            {
                                Some(slot) => self.data.rubrics[slot] = draft,
                                // Supprimée ou défaite par « Annuler » pendant la
                                // modification : le travail n'est pas perdu.
                                None => {
                                    self.data.rubrics.push(draft);
                                    message = "La grille d'origine n'existe plus : \
                                               enregistrée comme nouvelle grille.";
                                }
                            }
                        }
                        RubricTarget::Grade(index) => {
                            let index = *index;
                            if let Some(grade) =
                                self.current_mut().and_then(|c| c.grades.get_mut(index))
                            {
                                grade.rubric = Some(draft);
                                grade.refresh_rubric_scores();
                            }
                        }
                    }
                    save(&self.data);
                    self.toast(message);
                    close = true;
                }
            }
        }
        if !close {
            self.rubric_editor = Some(editor);
        }
    }
}

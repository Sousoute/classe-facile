//! Saisie ou correction d'un bulletin.
use super::*;

impl ClasseFacileApp {
    pub(super) fn open_bulletin_editor(&mut self, student_id: u64, period: &str) {
        let bulletin = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == student_id))
            .and_then(|s| crate::bulletin::find(&s.bulletins, period))
            .cloned()
            .unwrap_or_default();
        self.meeting.draft = Some(Draft::new(student_id, period, &bulletin));
    }

    pub(super) fn bulletin_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut draft) = self.meeting.draft.take() else {
            return;
        };
        let mut close = false;
        let mut submit = false;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!("Bulletin du {}", draft.period))
                    .size(16.0)
                    .family(theme::bold()),
            );
            ui.label(
                RichText::new(
                    "Vérifiez avec le PDF. Case vide : pas de moyenne (absent, non noté).",
                )
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
            );
            ui.add_space(6.0);
            let mut remove = None;
            // Chaque matière : nom et moyennes sur une ligne, l'appréciation
            // dessous, sur toute la largeur (la carte peut être étroite).
            let full = ui.available_width().min(560.0);
            let name_w = (full - 66.0 * 2.0 - 8.0 * 3.0 - 24.0).clamp(120.0, 220.0);
            // Libellé calé à gauche sur la largeur de sa colonne.
            let header = |ui: &mut egui::Ui, text: &str, w: f32| {
                ui.allocate_ui_with_layout(
                    Vec2::new(w, 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(w);
                        ui.label(RichText::new(text).family(theme::bold()));
                    },
                );
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                header(ui, "Matière", name_w);
                header(ui, "Élève", 66.0);
                header(ui, "Classe", 66.0);
            });
            for (i, row) in draft.rows.iter_mut().enumerate() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_sized(
                        [name_w, 31.0],
                        egui::TextEdit::singleline(&mut row.name).margin(widgets::FIELD),
                    );
                    ui.add_sized(
                        [66.0, 31.0],
                        egui::TextEdit::singleline(&mut row.student)
                            .margin(widgets::FIELD)
                            .hint_text("—"),
                    );
                    ui.add_sized(
                        [66.0, 31.0],
                        egui::TextEdit::singleline(&mut row.class)
                            .margin(widgets::FIELD)
                            .hint_text("—"),
                    );
                    if ui
                        .small_button("×")
                        .on_hover_text("Retirer cette matière")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
                ui.add(
                    egui::TextEdit::multiline(&mut row.comment)
                        .margin(widgets::FIELD)
                        .hint_text("Appréciation du professeur")
                        .desired_rows(1)
                        .desired_width(full - 20.0),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                header(ui, "Moyenne générale", name_w);
                ui.add_sized(
                    [66.0, 31.0],
                    egui::TextEdit::singleline(&mut draft.general)
                        .margin(widgets::FIELD)
                        .hint_text("—"),
                );
                ui.add_sized(
                    [66.0, 31.0],
                    egui::TextEdit::singleline(&mut draft.class_general)
                        .margin(widgets::FIELD)
                        .hint_text("—"),
                );
            });
            if let Some(i) = remove {
                draft.rows.remove(i);
            }
            if ui.small_button("+ Matière").clicked() {
                draft.rows.push(crate::meeting::Row::default());
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Synthèse du trimestre").family(theme::bold()));
            let width = ui.available_width().min(520.0);
            ui.add(
                egui::TextEdit::multiline(&mut draft.summary)
                    .margin(widgets::FIELD)
                    .hint_text("Appréciation globale du conseil de classe")
                    .desired_rows(3)
                    .desired_width(width - 20.0),
            );
            egui::Grid::new("bulletin_synthesis")
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Mention");
                    ui.add_sized(
                        [width - 90.0, 31.0],
                        egui::TextEdit::singleline(&mut draft.mention)
                            .margin(widgets::FIELD)
                            .hint_text("Compliments, Encouragements…"),
                    );
                    ui.end_row();
                    ui.label("Assiduité");
                    ui.add_sized(
                        [width - 90.0, 31.0],
                        egui::TextEdit::singleline(&mut draft.attendance)
                            .margin(widgets::FIELD)
                            .hint_text("Absences, retards"),
                    );
                    ui.end_row();
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if Self::accent_button(ui, "Enregistrer") {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    close = true;
                }
            });
            if !draft.error.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &draft.error);
            }
        });
        if submit {
            match draft.parse() {
                Ok(filled) => match self.save_bulletin(&draft, filled) {
                    Ok(()) => {
                        self.toast("Bulletin enregistré.");
                        close = true;
                    }
                    Err(e) => draft.error = e,
                },
                Err(e) => draft.error = e,
            }
        }
        if !close {
            self.meeting.draft = Some(draft);
        }
    }

    /// Écrit la saisie dans le bulletin, s'il existe encore (il a pu être
    /// retiré, ou l'élève supprimé, pendant la saisie).
    fn save_bulletin(
        &mut self,
        draft: &Draft,
        filled: crate::meeting::Filled,
    ) -> Result<(), String> {
        let exists = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == draft.student))
            .is_some_and(|s| crate::bulletin::find(&s.bulletins, &draft.period).is_some());
        if !exists {
            return Err(format!(
                "Le bulletin du {} n’existe plus : rien n’a été enregistré.",
                draft.period
            ));
        }
        self.push_undo_snapshot();
        if let Some(b) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == draft.student))
            .and_then(|s| s.bulletins.iter_mut().find(|b| b.period == draft.period))
        {
            filled.apply_to(b);
        }
        save(&self.data);
        Ok(())
    }
}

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
            egui::Grid::new("bulletin_editor")
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Matière").family(theme::bold()));
                    ui.label(RichText::new("Élève").family(theme::bold()));
                    ui.label(RichText::new("Classe").family(theme::bold()));
                    ui.label("");
                    ui.end_row();
                    for (i, (name, own, class)) in draft.rows.iter_mut().enumerate() {
                        ui.add_sized([180.0, 24.0], egui::TextEdit::singleline(name));
                        ui.add_sized([66.0, 24.0], egui::TextEdit::singleline(own).hint_text("—"));
                        ui.add_sized(
                            [66.0, 24.0],
                            egui::TextEdit::singleline(class).hint_text("—"),
                        );
                        if ui
                            .small_button("×")
                            .on_hover_text("Retirer cette matière")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                    ui.label(RichText::new("Moyenne générale").family(theme::bold()));
                    ui.add_sized(
                        [66.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.general).hint_text("—"),
                    );
                    ui.add_sized(
                        [66.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.class_general).hint_text("—"),
                    );
                    ui.end_row();
                });
            if let Some(i) = remove {
                draft.rows.remove(i);
            }
            if ui.small_button("+ Matière").clicked() {
                draft
                    .rows
                    .push((String::new(), String::new(), String::new()));
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Synthèse du trimestre").family(theme::bold()));
            let width = ui.available_width().min(520.0);
            ui.add(
                egui::TextEdit::multiline(&mut draft.summary)
                    .hint_text("Appréciation globale du conseil de classe")
                    .desired_rows(3)
                    .desired_width(width),
            );
            egui::Grid::new("bulletin_synthesis")
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Mention");
                    ui.add_sized(
                        [width - 90.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.mention)
                            .hint_text("Compliments, Encouragements…"),
                    );
                    ui.end_row();
                    ui.label("Assiduité");
                    ui.add_sized(
                        [width - 90.0, 24.0],
                        egui::TextEdit::singleline(&mut draft.attendance)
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

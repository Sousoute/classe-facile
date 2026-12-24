//! Fiche élève : nom, prononciation, photo, pièces jointes, enregistrement.

use super::*;

impl ClasseFacileApp {
    pub(super) fn student_form(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.students.form.take() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let (mut submit, mut close) = (false, false);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if form.editing.is_some() {
                    "Modifier la fiche élève"
                } else {
                    "Nouvelle fiche élève"
                })
                .size(18.0)
                .family(theme::bold())
                .color(theme::text(dark)),
            );
            ui.add_space(12.0);
            self.student_names(ui, &mut form.draft);
            ui.add_space(14.0);
            self.student_photo(ui, &mut form.draft);
            ui.add_space(14.0);
            self.student_comment_and_lsu(ui, &mut form);
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                submit = ui
                    .add(
                        egui::Button::new(
                            RichText::new("Enregistrer l’élève")
                                .family(theme::bold())
                                .color(Color32::WHITE),
                        )
                        .fill(theme::accent(dark))
                        .corner_radius(10),
                    )
                    .clicked();
                close = ui.button("Annuler").clicked();
            });
            if !form.message.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &form.message);
            }
        });
        if submit {
            close = self.submit_student(&mut form);
        }
        if !close {
            self.students.form = Some(form);
        }
    }

    /// Enregistre la fiche ; `true` si elle peut se fermer.
    fn submit_student(&mut self, form: &mut StudentForm) -> bool {
        let new_id = self.data.next_student_id;
        let mut class = match self.current() {
            Some(class) => class.clone(),
            None => return true,
        };
        match save_student(&mut class, form.editing, &form.draft, new_id) {
            Err(message) => {
                form.message = message.to_owned();
                false
            }
            Ok(added) => {
                self.push_undo_snapshot();
                if added {
                    self.data.next_student_id = new_id.saturating_add(1);
                }
                if let Some(slot) = self.current_mut() {
                    *slot = class;
                }
                // Un élève ajouté ou renommé prend sa place dans l'ordre choisi.
                self.data.sort_students();
                save(&self.data);
                self.toast("Fiche élève enregistrée.");
                true
            }
        }
    }

    fn student_names(&mut self, ui: &mut egui::Ui, draft: &mut StudentDraft) {
        ui.vertical(|ui| {
            ui.label("Prénom");
            ui.add_sized(
                [ui.available_width(), 38.0],
                egui::TextEdit::singleline(&mut draft.first).margin(widgets::FIELD).vertical_align(egui::Align::Center).hint_text("Saisir le prénom"),
            );
            ui.add_space(8.0);
            ui.label("Nom");
            ui.add_sized(
                [ui.available_width(), 38.0],
                egui::TextEdit::singleline(&mut draft.last).margin(widgets::FIELD).vertical_align(egui::Align::Center)
                    .hint_text("Saisir le nom de famille"),
            );
            ui.add_space(8.0);
            ui.label("Prononciation du prénom (facultatif)");
            ui.horizontal(|ui| {
                let listen = 96.0;
                ui.add_sized(
                    [ui.available_width() - listen - 8.0, 38.0],
                    egui::TextEdit::singleline(&mut draft.spoken).margin(widgets::FIELD).vertical_align(egui::Align::Center)
                        .hint_text("Écrire le prénom comme il se dit, ex. « Soukaïna »"),
                );
                let text = voice::spoken_name(&draft.first, &draft.spoken);
                if ui
                    .add_enabled(
                        self.voice.available() && !text.is_empty(),
                        egui::Button::new("Écouter").min_size(Vec2::new(listen, 38.0)),
                    )
                    .on_disabled_hover_text("La voix n’est pas disponible sur cet ordinateur.")
                    .clicked()
                {
                    self.voice.say(&text);
                }
            });
            ui.label(
                RichText::new(
                    "Si la voix écorche le prénom, écrivez-le ici tel qu’il se prononce. Ce n’est jamais affiché.",
                )
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
            );
        });
    }

    fn student_photo(&mut self, ui: &mut egui::Ui, draft: &mut StudentDraft) {
        let dark = ui.visuals().dark_mode;
        ui.horizontal(|ui| {
            self.show_photo(ui, draft.photo.as_deref(), 64.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Photo de l’élève")
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(
                    RichText::new("Stockée sur cet ordinateur.")
                        .size(12.0)
                        .color(theme::muted(dark)),
                );
                if ui.button("📷 Choisir une photo…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &crate::media::IMAGE_EXTENSIONS)
                        .pick_file()
                {
                    match crate::media::store_photo(&path) {
                        Ok(stored) => {
                            draft.photo = Some(stored);
                            self.textures.clear();
                        }
                        Err(error) => self.toast(format!("Photo refusée : {error}.")),
                    }
                }
            });
        });
    }
}

//! Textes à lire : import d'un PDF, saisie ou correction, suppression.

use super::*;

impl ClasseFacileApp {
    pub(super) fn fluency_texts_card(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let chosen = self.fluency_text().map(|t| t.id);
        let texts: Vec<(u64, String, usize)> = self
            .data
            .fluency_texts
            .iter()
            .map(|t| (t.id, t.title.clone(), t.word_count()))
            .collect();
        let (mut pick, mut edit, mut remove) = (None, None, None);
        let (mut import, mut blank) = (false, false);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Textes à lire")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(
                    "Communs à toutes vos classes. Importez un PDF ou collez le texte ; \
                     le texte coché est celui des passations.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(6.0);
            for (id, title, count) in &texts {
                ui.horizontal(|ui| {
                    if ui.radio(chosen == Some(*id), "").clicked() {
                        pick = Some(*id);
                    }
                    ui.label(
                        RichText::new(title)
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    ui.label(
                        RichText::new(format!("{count} mots"))
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                    if Self::quiet_button(ui, "Modifier") {
                        edit = Some(*id);
                    }
                    if Self::quiet_button(ui, "Supprimer…") {
                        remove = Some(*id);
                    }
                });
            }
            if texts.is_empty() {
                ui.label(RichText::new("Aucun texte pour l'instant.").color(theme::muted(dark)));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                import = Self::accent_button(ui, "Importer un PDF…");
                blank = ui.button("Saisir un texte").clicked();
            });
        });
        if let Some(id) = pick {
            self.fluency.text = Some(id);
        }
        if let Some(text) = edit.and_then(|id| self.data.fluency_texts.iter().find(|t| t.id == id))
        {
            self.fluency.editor = Some(TextEditor {
                id: Some(text.id),
                title: text.title.clone(),
                text: text.text.clone(),
                error: String::new(),
            });
        }
        if let Some(id) = remove {
            self.remove_fluency_text(id);
        }
        if blank {
            self.fluency.editor = Some(TextEditor {
                id: None,
                title: String::new(),
                text: String::new(),
                error: String::new(),
            });
        }
        if import {
            self.import_fluency_pdf();
        }
        if self.fluency.editor.is_some() {
            ui.add_space(10.0);
            self.fluency_editor_card(ui);
        }
    }

    fn remove_fluency_text(&mut self, id: u64) {
        let Some(index) = self.data.fluency_texts.iter().position(|t| t.id == id) else {
            return;
        };
        self.push_undo_snapshot();
        let removed = self.data.fluency_texts.remove(index);
        save(&self.data);
        if self
            .fluency
            .editor
            .as_ref()
            .is_some_and(|e| e.id == Some(id))
        {
            self.fluency.editor = None;
        }
        if self.fluency.text == Some(id) {
            self.fluency.text = None;
        }
        self.toast(format!(
            "Texte « {} » supprimé ; les scores déjà enregistrés restent (Annuler pour le récupérer).",
            removed.title
        ));
    }

    fn import_fluency_pdf(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf", "PDF"])
            .pick_file()
        else {
            return;
        };
        let read = fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| fluency::read_pdf(&bytes));
        match read {
            Ok(text) => {
                let (title, body) = fluency::split_title(&text);
                let title = title.unwrap_or_else(|| {
                    path.file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                });
                self.fluency.editor = Some(TextEditor {
                    id: None,
                    title,
                    text: body,
                    error: String::new(),
                });
                self.toast(
                    "Texte lu : relisez-le avant de l'enregistrer (titre, en-têtes, mots coupés).",
                );
            }
            Err(error) => self.toast(format!("PDF refusé : {error}.")),
        }
    }

    fn fluency_editor_card(&mut self, ui: &mut egui::Ui) {
        let Some(mut editor) = self.fluency.editor.take() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let (mut submit, mut close) = (false, false);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(if editor.id.is_some() {
                    "Modifier le texte"
                } else {
                    "Nouveau texte"
                })
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Titre");
                ui.add(
                    egui::TextEdit::singleline(&mut editor.title)
                        .margin(widgets::FIELD)
                        .hint_text("Ex. Le phare de l'île aux Mouettes")
                        .desired_width(360.0),
                );
            });
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::multiline(&mut editor.text)
                    .margin(widgets::FIELD)
                    .hint_text("Collez ou tapez le texte. Une ligne vide sépare deux paragraphes.")
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );
            let count = fluency::words(&editor.text).len();
            ui.label(
                RichText::new(format!(
                    "{count} mots comptés (le titre n'est pas compté ; « l'enfant » compte pour un mot, \
                     un tiret ou une ponctuation seuls ne comptent pas)."
                ))
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                submit = Self::accent_button(ui, "Enregistrer le texte");
                close = ui.button("Annuler").clicked();
            });
            if !editor.error.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &editor.error);
            }
        });
        if submit {
            close = self.save_fluency_text(&mut editor);
        }
        if !close {
            self.fluency.editor = Some(editor);
        }
    }

    /// Enregistre le texte ; `true` si l'éditeur peut se fermer.
    fn save_fluency_text(&mut self, editor: &mut TextEditor) -> bool {
        let title = editor.title.trim().to_owned();
        let text = editor.text.trim().to_owned();
        if title.is_empty() || fluency::words(&text).is_empty() {
            editor.error = "Donnez un titre et un texte.".into();
            return false;
        }
        self.push_undo_snapshot();
        let texts = &mut self.data.fluency_texts;
        let id = match editor
            .id
            .and_then(|id| texts.iter_mut().find(|t| t.id == id))
        {
            Some(existing) => {
                existing.title = title;
                existing.text = text;
                existing.id
            }
            // Nouveau texte, ou texte supprimé entre-temps (Annuler).
            None => {
                let id = texts.iter().map(|t| t.id).max().unwrap_or(0) + 1;
                texts.push(FluencyText { id, title, text });
                id
            }
        };
        self.fluency.text = Some(id);
        save(&self.data);
        self.toast("Texte enregistré.");
        true
    }
}

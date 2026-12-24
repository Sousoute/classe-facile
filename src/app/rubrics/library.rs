//! Grilles modèles, communes à toutes les classes.

use super::*;

impl ClasseFacileApp {
    /// Modèles de grilles, communs à toutes les classes.
    pub(crate) fn rubric_library_card(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let mut edit = None;
        let mut duplicate = None;
        let mut remove = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Grilles d'évaluation")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(
                    "Des critères pondérés et des niveaux : en évaluant, on touche une case par critère et la note se calcule. \
                     Communes à toutes vos classes ; modifier une grille ne change pas les évaluations déjà créées.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            for (index, rubric) in self.data.rubrics.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&rubric.name)
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{} critère{} • {}",
                            rubric.criteria.len(),
                            if rubric.criteria.len() > 1 { "s" } else { "" },
                            rubric
                                .levels
                                .iter()
                                .map(|l| l.label.as_str())
                                .collect::<Vec<_>>()
                                .join(" / ")
                        ))
                        .size(12.0)
                        .color(theme::muted(dark)),
                    );
                    if Self::quiet_button(ui, "Modifier") {
                        edit = Some(index);
                    }
                    if Self::quiet_button(ui, "Dupliquer") {
                        duplicate = Some(index);
                    }
                    if Self::quiet_button(ui, "Supprimer…") {
                        remove = Some(index);
                    }
                });
            }
            if self.data.rubrics.is_empty() {
                ui.label(RichText::new("Aucune grille pour l'instant.").color(theme::muted(dark)));
            }
            ui.add_space(6.0);
            if ui.button("+ Nouvelle grille").clicked() {
                self.rubric_editor = Some(RubricEditor {
                    target: RubricTarget::New,
                    draft: Rubric::blank(),
                    locked: false,
                    error: String::new(),
                });
            }
        });
        if let Some(index) = edit {
            if let Some(rubric) = self.data.rubrics.get(index) {
                self.rubric_editor = Some(RubricEditor {
                    target: RubricTarget::Template(index, rubric.clone()),
                    draft: rubric.clone(),
                    locked: false,
                    error: String::new(),
                });
            }
        }
        if let Some(index) = duplicate {
            if let Some(mut rubric) = self.data.rubrics.get(index).cloned() {
                rubric.name = format!("{} (copie)", rubric.name);
                self.push_undo_snapshot();
                self.data.rubrics.insert(index + 1, rubric);
                save(&self.data);
            }
        }
        if let Some(index) = remove {
            if index < self.data.rubrics.len() {
                self.push_undo_snapshot();
                // L'éditeur ouvert sur une autre grille reste ouvert.
                let edited = match self.rubric_editor.as_ref().map(|e| &e.target) {
                    Some(RubricTarget::Template(at, original)) => {
                        crate::rubric::find_template(&self.data.rubrics, *at, original)
                    }
                    _ => None,
                };
                let removed = self.data.rubrics.remove(index);
                save(&self.data);
                if edited == Some(index) {
                    self.rubric_editor = None;
                }
                self.toast(format!(
                    "Grille « {} » supprimée (Annuler pour la récupérer).",
                    removed.name
                ));
            }
        }
        if self
            .rubric_editor
            .as_ref()
            .is_some_and(|e| !e.is_for_grade())
        {
            ui.add_space(10.0);
            self.rubric_editor_card(ui);
        }
    }
}

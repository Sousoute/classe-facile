//! Évaluation diagnostique de 6e sur la fiche : un niveau par épreuve, les
//! compétences à travailler et le profil de lecteur.
use super::*;
use crate::diagnostic::{self, Level};

impl ClasseFacileApp {
    /// Sous la fluence : rien si l'élève n'a passé aucune épreuve.
    pub(super) fn meeting_diagnostic(&self, ui: &mut egui::Ui, student_id: u64) {
        let Some(student) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == student_id))
        else {
            return;
        };
        if student.diagnostic.is_empty() {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let tasks = &self.data.diagnostic;
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Évaluation de début de 6e")
                .size(15.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new("Passée en septembre sur les attendus de fin de CM2 ; elle ne compte pas dans la moyenne.")
                .size(11.5)
                .color(theme::muted(dark)),
        );
        ui.add_space(4.0);
        // Lignes serrées : l'épreuve et ses points à travailler vont ensemble
        // (dans un scope, la synthèse qui suit lit la hauteur de ligne).
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            for task in tasks {
                let Some(result) = diagnostic::result_of(&student.diagnostic, task.kind) else {
                    continue;
                };
                let out = diagnostic::outcome(task, result);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(task.kind.label()).color(theme::text(dark)));
                    match out.level() {
                        Some(level) => {
                            let color = national::level_color(Some(level), dark);
                            badge(ui, level.label(), color, true, 11.5);
                        }
                        None => {
                            ui.label(
                                RichText::new("à corriger")
                                    .size(12.0)
                                    .color(theme::muted(dark)),
                            );
                        }
                    }
                });
                // Compétences en deçà du satisfaisant ; pour l'écrit, critères de
                // la grille.
                let mut weak: Vec<&str> = out
                    .skills
                    .iter()
                    .filter(|s| s.level().is_some_and(|l| l != Level::Satisfaisant))
                    .map(|s| s.skill.label())
                    .collect();
                weak.extend(
                    task.criteria
                        .iter()
                        .zip(&result.grid)
                        .filter(|(_, level)| level.is_some_and(|l| l != Level::Satisfaisant))
                        .map(|(criterion, _)| criterion.name.as_str()),
                );
                if !weak.is_empty() {
                    ui.label(
                        RichText::new(format!("À travailler : {}", weak.join(" ; ")))
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                }
                ui.add_space(6.0);
            }
        });
        let first = student.fluency.first().map(crate::fluency::Run::wcpm);
        if let Some(profile) = diagnostic::reader_profile(tasks, &student.diagnostic, first) {
            ui.label(
                RichText::new(format!("Profil de lecteur : {}", profile.label()))
                    .family(theme::bold())
                    .color(if profile.is_alert() {
                        theme::warn_text(dark)
                    } else {
                        theme::text(dark)
                    }),
            );
            ui.label(
                RichText::new(profile.advice())
                    .size(12.0)
                    .color(theme::muted(dark)),
            );
        }
    }
}

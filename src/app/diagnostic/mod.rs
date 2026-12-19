//! Écran « Évaluation diagnostique » (classes de 6e) : préparation des six
//! épreuves (enregistrements de l'enseignant), ouverture sur les PC de la
//! salle, correction et groupes de besoin.

use super::*;
use crate::diagnostic::{self, Skill, Task, TaskKind, TaskResult};
use crate::media;
use crate::national::Level;
use national::level_color;

mod copy;
mod editor;
mod results;
mod tasks;


#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    Tasks,
    Results,
    Groups,
}

/// Enregistrement attaché à une épreuve.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slot {
    /// Texte de l'oral, lecture intégrale de la dictée.
    Support,
    Item(usize),
    Segment(usize),
}

/// État de l'écran, gardé d'une image à l'autre.
#[derive(Default)]
pub(crate) struct DiagnosticUi {
    tab: Tab,
    /// Épreuve en cours de modification (copie de travail).
    draft: Option<Task>,
    /// Copie d'élève ouverte : (élève, épreuve).
    copy: Option<(u64, TaskKind)>,
    /// Enregistrement au micro en cours, pour l'épreuve en cours de modification.
    recording: Option<(Slot, media::Recording, std::time::Instant)>,
}

impl DiagnosticUi {
    /// La copie ouverte concernait un élève de l'autre classe.
    pub(crate) fn forget_class(&mut self) {
        self.copy = None;
    }
}

/// Pastille de niveau (couleur et libellé).
fn level_badge(ui: &mut egui::Ui, level: Option<Level>, text: &str) {
    let dark = ui.visuals().dark_mode;
    meeting::badge(ui, text, level_color(level, dark), level.is_some(), 12.0);
}

/// Pourcentage arrondi.
fn percent(ratio: f32) -> String {
    format!("{} %", (ratio * 100.0).round() as u32)
}

impl ClasseFacileApp {
    /// La classe affichée est une 6e (l'onglet n'existe que pour elles).
    pub(crate) fn is_sixth_grade(&self) -> bool {
        self.current().and_then(Classroom::school_year) == Some(6)
    }

    fn diag_task(&self, kind: TaskKind) -> Option<&Task> {
        self.data.diagnostic.iter().find(|t| t.kind == kind)
    }

    pub(crate) fn diagnostic_page(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        let class_name = self.current().map(|c| c.name.clone()).unwrap_or_default();
        if self.diagnostic.draft.is_some() {
            self.diag_editor(ui);
            return;
        }
        if self.diagnostic.copy.is_some() {
            self.diag_copy(ui);
            return;
        }
        Self::heading(
            ui,
            "Évaluation diagnostique",
            &format!("Début de 6e • {class_name} • attendus de fin de CM2"),
        );
        if !self.is_sixth_grade() {
            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "Cette évaluation est prévue pour les classes de 6e : le nom de la classe \
                     doit commencer par 6 (« 6e A », « 601 »…).",
                )
                .color(theme::warn_text(dark)),
            );
            return;
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            for (tab, label) in [
                (Tab::Tasks, "Épreuves"),
                (Tab::Results, "Résultats"),
                (Tab::Groups, "Groupes de besoin"),
            ] {
                if ui
                    .selectable_label(self.diagnostic.tab == tab, RichText::new(label).size(15.0))
                    .clicked()
                {
                    self.diagnostic.tab = tab;
                }
            }
        });
        ui.add_space(12.0);
        match self.diagnostic.tab {
            Tab::Tasks => self.diag_tasks(ui),
            Tab::Results => self.diag_results(ui),
            Tab::Groups => self.diag_groups(ui),
        }
    }

    /// Copies de la classe : (élève, nom, copies), dans l'ordre choisi.
    fn diag_rows(&self) -> Vec<(u64, String, Vec<TaskResult>, Option<u32>)> {
        let order = self.data.student_order;
        self.current()
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| {
                        (
                            s.id,
                            s.display_name(order),
                            s.diagnostic.clone(),
                            s.fluency.first().map(crate::fluency::Run::wcpm),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Range une copie modifiée (grille de l'écrit, correction de la dictée).
    fn update_copy(&mut self, student: u64, kind: TaskKind, change: impl FnOnce(&mut TaskResult)) {
        self.push_undo_snapshot();
        if let Some(result) = self
            .data
            .classes
            .iter_mut()
            .flat_map(|c| &mut c.students)
            .find(|s| s.id == student)
            .and_then(|s| s.diagnostic.iter_mut().find(|r| r.kind == kind))
        {
            change(result);
        }
        save(&self.data);
    }

    /// Efface une copie : l'élève peut repasser l'épreuve.
    fn remove_copy(&mut self, student: u64, kind: TaskKind) {
        self.push_undo_snapshot();
        if let Some(s) = self
            .data
            .classes
            .iter_mut()
            .flat_map(|c| &mut c.students)
            .find(|s| s.id == student)
        {
            s.diagnostic.retain(|r| r.kind != kind);
        }
        save(&self.data);
        if let Some(handle) = &self.portal
            && let Ok(mut state) = handle.state.lock()
        {
            state.forget_diagnostic(student, kind);
        }
        self.sync_portal(true);
    }
}

//! Bas de la fiche, en onglets : fluence, diagnostic, évaluations
//! nationales, mon carnet, note privée. Un seul sujet à l'écran à la fois.
use super::*;
use crate::meeting::MyPeriod;

impl ClasseFacileApp {
    pub(super) fn meeting_tabs(&mut self, ui: &mut egui::Ui, student_id: u64, comment: &str) {
        let Some(class) = self.current() else {
            return;
        };
        let Some(student) = class.students.iter().find(|s| s.id == student_id) else {
            return;
        };
        let mut tabs = Vec::new();
        let french = self.data.french;
        if french && class.students.iter().any(|s| !s.fluency.is_empty()) {
            tabs.push((Tab::Fluency, "Fluence"));
        }
        if french && !student.diagnostic.is_empty() {
            tabs.push((Tab::Diagnostic, "Diagnostic 6e"));
        }
        if french && !student.national.is_empty() {
            tabs.push((Tab::National, "Évaluations nationales"));
        }
        tabs.push((Tab::Mine, "Mon carnet"));
        if !comment.trim().is_empty() {
            tabs.push((Tab::Private, "Note privée"));
        }
        // L'onglet choisi n'existe pas pour cet élève : le premier. La note
        // privée ne s'ouvre jamais d'elle-même.
        if !tabs.iter().any(|(t, _)| *t == self.meeting.tab) {
            self.meeting.tab = tabs[0].0;
        }
        let dark = ui.visuals().dark_mode;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::tab_row(ui, |ui| {
                for (tab, label) in &tabs {
                    let response = widgets::tab_item(ui, label, self.meeting.tab == *tab);
                    let response = if *tab == Tab::Private {
                        response.on_hover_text(
                            "Votre commentaire, que les parents ne voient pas : il se referme \
                             en passant à l'élève suivant.",
                        )
                    } else {
                        response
                    };
                    if response.clicked() {
                        self.meeting.tab = *tab;
                    }
                }
            });
            ui.add_space(14.0);
            match self.meeting.tab {
                Tab::Fluency => self.meeting_fluency(ui, student_id),
                Tab::Diagnostic => self.meeting_diagnostic(ui, student_id),
                Tab::National => self.meeting_national(ui, student_id),
                Tab::Mine => {
                    self.term_panel(ui, student_id);
                    ui.add_space(10.0);
                    self.meeting_mine(ui, student_id);
                    self.meeting_bank(ui, student_id);
                }
                Tab::Private => {
                    ui.add(
                        egui::Label::new(RichText::new(comment).color(theme::text(dark))).wrap(),
                    );
                }
            }
        });
    }

    /// Ce que Classe Facile sait de l'élève dans votre matière.
    fn meeting_mine(&self, ui: &mut egui::Ui, student_id: u64) {
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let mine = self
            .current()
            .map(|class| crate::meeting::my_periods(class, student_id))
            .unwrap_or_default();
        if mine.is_empty() {
            ui.label(RichText::new("Pas encore de notes dans le carnet.").color(muted));
            return;
        }
        let round = |v: f32| crate::model::format_score((v * 100.0).round() / 100.0);
        egui::Grid::new("meeting_mine")
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                for MyPeriod {
                    period,
                    own,
                    class,
                    count,
                } in &mine
                {
                    ui.label(RichText::new(period).color(muted));
                    ui.label(
                        RichText::new(
                            own.map(|v| format!("{}/20", round(v)))
                                .unwrap_or_else(|| "—".into()),
                        )
                        .family(theme::bold())
                        .color(theme::text(dark)),
                    );
                    ui.label(
                        RichText::new(format!(
                            "classe {} · {count} évaluation{}",
                            class.map(round).unwrap_or_else(|| "—".into()),
                            if *count > 1 { "s" } else { "" }
                        ))
                        .color(muted),
                    );
                    ui.end_row();
                }
            });
    }
}

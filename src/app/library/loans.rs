//! Onglets « Prêts en cours » et « Historique ».

use super::*;

impl ClasseFacileApp {
    /// Une ligne de prêt, cellule par cellule dans un `egui::Grid` : (couverture,
    /// titre,) élève, classe, dates, retard, bouton « Rendu ».
    pub(super) fn loan_row(
        &mut self,
        ui: &mut egui::Ui,
        loan: &Loan,
        book: Option<&Book>,
        today: &str,
    ) {
        let dark = ui.visuals().dark_mode;
        {
            if let Some(book) = book {
                self.paint_cover(ui, book, Vec2::new(30.0, 43.0));
                ui.scope(|ui| {
                    ui.set_width(170.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&book.title)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&book.title);
                });
            }
            ui.label(RichText::new(&loan.student_name).color(theme::text(dark)));
            ui.label(
                RichText::new(&loan.class_name)
                    .size(12.0)
                    .color(theme::muted(dark)),
            );
            ui.label(
                RichText::new(format!("prêté le {}", library::display_date(&loan.out)))
                    .size(12.0)
                    .color(theme::muted(dark)),
            );
            let late = loan.days_late(today);
            if late > 0 {
                ui.label(
                    RichText::new(format!(
                        "à rendre le {} • {late} jour{} de retard",
                        library::display_date(&loan.due),
                        plural(late as usize)
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(180, 50, 40)),
                );
            } else {
                ui.label(
                    RichText::new(format!("à rendre le {}", library::display_date(&loan.due)))
                        .size(12.0)
                        .color(theme::muted(dark)),
                );
            }
            if ui.button("Rendu").clicked() {
                let id = loan.id;
                let today = library::today();
                self.edit_library(|lib| lib.give_back(id, &today));
                self.toast(format!("Retour enregistré : {}.", loan.student_name));
            }
            ui.end_row();
        }
    }

    pub(super) fn library_loans(&mut self, ui: &mut egui::Ui, lib: &Library, today: &str) {
        let dark = ui.visuals().dark_mode;
        // Les retards d'abord, puis par date de retour.
        let loans = lib.find_loans(&self.shelf.search, true);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            if loans.is_empty() {
                ui.label(RichText::new("Aucun prêt en cours.").color(theme::muted(dark)));
            }
            egui::Grid::new("open_loans")
                .num_columns(7)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    for loan in loans {
                        let book = lib.book(loan.book_id).cloned();
                        self.loan_row(ui, loan, book.as_ref(), today);
                    }
                });
        });
    }

    pub(super) fn library_history(&mut self, ui: &mut egui::Ui, lib: &Library) {
        let dark = ui.visuals().dark_mode;
        let past = lib.find_loans(&self.shelf.search, false);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            if past.is_empty() {
                ui.label(
                    RichText::new("Aucun livre rendu pour l’instant.").color(theme::muted(dark)),
                );
            }
            for loan in past {
                let title = lib
                    .book(loan.book_id)
                    .map_or("Livre supprimé", |b| b.title.as_str());
                ui.label(
                    RichText::new(format!(
                        "{title} — {} ({}) — du {} au {}",
                        loan.student_name,
                        loan.class_name,
                        library::display_date(&loan.out),
                        loan.back
                            .as_deref()
                            .map(library::display_date)
                            .unwrap_or_default()
                    ))
                    .size(13.0)
                    .color(theme::text(dark)),
                );
            }
        });
    }
}

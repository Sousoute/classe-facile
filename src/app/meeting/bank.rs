//! Onglet « Mon carnet » : la banque de la classe, gains d'abord.
use super::*;

impl ClasseFacileApp {
    /// Banque de la classe : ce que l'élève a gagné, et pourquoi. Les retraits
    /// restent masqués tant qu'on ne les demande pas : la réunion n'est pas un
    /// réquisitoire.
    pub(super) fn meeting_bank(&mut self, ui: &mut egui::Ui, student_id: u64) {
        let Some(bank) = self.current().map(|c| c.bank.clone()) else {
            return;
        };
        let counts = bank.motive_counts(student_id);
        let all = bank.summary(student_id, None);
        if counts.is_empty() && all.spent == 0 && all.given == 0 {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let red = Color32::from_rgb(214, 84, 84);
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Banque de la classe")
                .size(15.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        let line = crate::meeting::bank_line(&all, bank.balance(student_id));
        ui.label(RichText::new(line).color(theme::muted(dark)));
        let gains: Vec<_> = counts.iter().filter(|c| c.1).collect();
        let losses: Vec<_> = counts.iter().filter(|c| !c.1).collect();
        if gains.is_empty() {
            ui.label(RichText::new("Aucun gain pour l’instant.").color(theme::muted(dark)));
        } else {
            ui.horizontal_wrapped(|ui| {
                for (label, _, n) in gains.iter().take(8) {
                    badge(
                        ui,
                        &format!("{label} × {n}"),
                        theme::accent(dark),
                        false,
                        12.0,
                    );
                }
            });
        }
        if !losses.is_empty() {
            ui.add_space(4.0);
            // Case propre à l'élève : en passant au suivant, les retraits sont de nouveau masqués.
            let mut shown = self.meeting.bank_losses == Some(student_id);
            if ui
                .checkbox(
                    &mut shown,
                    format!("Afficher aussi les retraits ({} €)", all.lost),
                )
                .changed()
            {
                self.meeting.bank_losses = shown.then_some(student_id);
            }
            if shown {
                ui.horizontal_wrapped(|ui| {
                    for (label, _, n) in losses.iter().take(8) {
                        badge(ui, &format!("{label} × {n}"), red, false, 12.0);
                    }
                });
            }
        }
    }
}

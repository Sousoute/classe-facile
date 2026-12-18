//! Fenêtre d’un élève : solde, bilan de la semaine, motifs, historique.
use super::*;

impl ClasseFacileApp {
    /// Fenêtre d'un élève : solde, bilan de la semaine, motifs, historique.
    pub(super) fn bank_student_window(
        &mut self,
        ctx: &egui::Context,
        class: &Classroom,
        day: &str,
    ) {
        let Some(id) = self.bank_ui.student else {
            return;
        };
        let Some(student) = class.students.iter().find(|s| s.id == id) else {
            self.bank_ui.student = None;
            return;
        };
        let bank = &class.bank;
        let order = self.data.student_order;
        let mut open = true;
        let week_start = bank::week_start(day);
        egui::Window::new(format!("Porte-monnaie de {}", student.display_name(order)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                let dark = ui.visuals().dark_mode;
                ui.spacing_mut().interact_size.y = 0.0;
                let balance = bank.balance(id);
                ui.label(
                    RichText::new(euros(balance))
                        .size(30.0)
                        .family(theme::bold())
                        .color(theme::accent_text(dark)),
                );
                ui.label(RichText::new(bank::split(balance)).color(theme::muted(dark)));
                ui.add_space(8.0);
                let week = bank.summary(id, week_start.as_deref());
                let all = bank.summary(id, None);
                egui::Grid::new("bank-summary")
                    .num_columns(3)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("");
                        ui.label(title("Cette semaine", dark));
                        ui.label(title("Depuis le début", dark));
                        ui.end_row();
                        for (label, w, a) in [
                            ("Gagné", week.gained, all.gained),
                            ("Retiré", week.lost, all.lost),
                            ("Dépensé", week.spent, all.spent),
                            ("Donné au coffre", week.given, all.given),
                        ] {
                            ui.label(label);
                            ui.label(euros(w));
                            ui.label(euros(a));
                            ui.end_row();
                        }
                    });
                let counts = bank.motive_counts(id);
                if !counts.is_empty() {
                    ui.add_space(10.0);
                    ui.label(title("Motifs", dark));
                    ui.horizontal_wrapped(|ui| {
                        for (label, gain, n) in counts.iter().take(10) {
                            let color = if *gain {
                                theme::accent(dark)
                            } else {
                                Color32::from_rgb(214, 84, 84)
                            };
                            crate::app::meeting::badge(
                                ui,
                                &format!("{label} × {n}"),
                                color,
                                false,
                                12.0,
                            );
                        }
                    });
                }
                ui.add_space(10.0);
                ui.label(title("Derniers mouvements", dark));
                let entries = bank.student_history(id, 40);
                if entries.is_empty() {
                    ui.label(
                        RichText::new("Aucun mouvement pour l’instant.").color(theme::muted(dark)),
                    );
                }
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for e in entries {
                            let (sign, what) = e.student_line();
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(display_date(&e.date))
                                        .size(12.0)
                                        .color(theme::muted(dark)),
                                );
                                ui.label(
                                    RichText::new(format!("{sign}{} €", e.amount))
                                        .family(theme::bold())
                                        .color(if sign == "+" {
                                            theme::accent_text(dark)
                                        } else {
                                            Color32::from_rgb(214, 84, 84)
                                        }),
                                );
                                ui.label(what);
                            });
                        }
                    });
            });
        if !open {
            self.bank_ui.student = None;
        }
    }
}

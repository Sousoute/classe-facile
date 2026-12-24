//! Onglet « Porte-monnaie » : fiches des élèves, gains et absents.
use super::*;

impl ClasseFacileApp {
    pub(super) fn bank_wallets(
        &mut self,
        ui: &mut egui::Ui,
        class: &Classroom,
        day: &str,
        dark: bool,
    ) {
        let bank = &class.bank;
        let order = self.data.student_order;
        let absents = bank.absents_on(day).len();
        let present: Vec<u64> = class
            .students
            .iter()
            .map(|s| s.id)
            .filter(|&id| !bank.is_absent(id, day))
            .collect();
        let mut action = None;
        if class.students.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Ajoutez d’abord des élèves dans la page Élèves.")
                        .color(theme::muted(dark)),
                );
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let mode = self.bank_ui.mode;
            if ui
                .selectable_label(
                    mode == CardMode::Absent,
                    format!("Absents du jour ({absents})"),
                )
                .on_hover_text("Les absents ne reçoivent rien des gains collectifs. La liste se vide le lendemain.")
                .clicked()
            {
                self.bank_ui.mode = if mode == CardMode::Absent {
                    CardMode::Normal
                } else {
                    CardMode::Absent
                };
            }
            if ui
                .selectable_label(mode == CardMode::Select, "Choisir des élèves")
                .clicked()
            {
                self.bank_ui.mode = if mode == CardMode::Select {
                    CardMode::Normal
                } else {
                    CardMode::Select
                };
                self.bank_ui.selection.clear();
            }
            ui.separator();
            if mode == CardMode::Select {
                let n = self.bank_ui.selection.len();
                if ui.button("Tout sélectionner").clicked() {
                    self.bank_ui.selection = present.clone();
                }
                if ui.button("Aucun").clicked() {
                    self.bank_ui.selection.clear();
                }
                ui.add_enabled_ui(n > 0, |ui| {
                    let s = if n > 1 { "s" } else { "" };
                    ui.menu_button(format!("Gain pour {n} élève{s}…"), |ui| {
                        if let Some(m) = motive_menu(ui, bank, true) {
                            action = Some(Action::Apply(self.bank_ui.selection.clone(), m));
                        }
                    });
                });
            } else {
                ui.menu_button(
                    format!("Gain pour toute la classe ({})…", present.len()),
                    |ui| {
                        if let Some(m) = motive_menu(ui, bank, true) {
                            action = Some(Action::Apply(present.clone(), m));
                        }
                    },
                )
                .response
                .on_hover_text("Les absents du jour ne reçoivent rien.");
            }
        });
        ui.add_space(4.0);
        let hint = match self.bank_ui.mode {
            CardMode::Normal => {
                "« + » et « − » : choisir le motif. Cliquer sur un nom ouvre l’historique de l’élève."
            }
            CardMode::Select => "Cliquer sur les fiches des élèves à récompenser ensemble.",
            CardMode::Absent => {
                "Cliquer sur les élèves absents aujourd’hui, puis refermer « Absents du jour »."
            }
        };
        ui.label(RichText::new(hint).size(13.0).color(theme::muted(dark)));
        ui.add_space(12.0);

        self.bank_ui
            .flashes
            .retain(|(_, _, t)| t.elapsed().as_secs_f32() < FLASH_SECONDS);
        if !self.bank_ui.flashes.is_empty() {
            ui.ctx().request_repaint();
        }
        let students: Vec<&Student> = class.students.iter().collect();
        let per_row = (((ui.available_width() + GAP) / (CARD_W + GAP)) as usize).max(1);
        for (r, row) in students.chunks(per_row).enumerate() {
            if r > 0 {
                ui.add_space(GAP);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                for &student in row {
                    let card = ui.allocate_ui_with_layout(
                        Vec2::new(CARD_W, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.wallet_card(ui, bank, student, day, order, dark),
                    );
                    if let Some(a) = card.inner {
                        action = Some(a);
                    }
                }
            });
        }

        if let Some(action) = action {
            self.bank_action(class, action, day);
        }
    }

    pub(super) fn wallet_card(
        &mut self,
        ui: &mut egui::Ui,
        bank: &Bank,
        student: &Student,
        day: &str,
        order: StudentOrder,
        dark: bool,
    ) -> Option<Action> {
        let id = student.id;
        let mode = self.bank_ui.mode;
        let absent = bank.is_absent(id, day);
        let selected = mode == CardMode::Select && self.bank_ui.selection.contains(&id);
        let balance = bank.balance(id);
        let mut action = None;
        let frame = egui::Frame::new()
            .fill(if selected {
                theme::selected_fill(dark)
            } else if absent {
                theme::subtle_fill(dark)
            } else {
                theme::card_fill(dark)
            })
            .stroke(Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    theme::accent(dark)
                } else {
                    theme::border(dark)
                },
            ))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(CARD_W - 24.0);
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                let faded = |c: Color32| if absent { c.gamma_multiply(0.5) } else { c };
                let name = ui.add(
                    egui::Label::new(
                        RichText::new(student.display_name(order))
                            .size(15.0)
                            .family(theme::bold())
                            .color(faded(theme::text(dark))),
                    )
                    .truncate()
                    .sense(egui::Sense::click()),
                );
                if mode == CardMode::Normal && name.on_hover_text("Voir l’historique").clicked() {
                    action = Some(Action::Open(id));
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(euros(balance))
                            .size(30.0)
                            .family(theme::bold())
                            .color(faded(theme::accent_text(dark))),
                    );
                    if absent {
                        crate::app::meeting::badge(ui, "Absent", theme::muted(dark), false, 11.0);
                    }
                });
                ui.label(
                    RichText::new(bank::split(balance))
                        .size(11.5)
                        .color(theme::muted(dark)),
                );
                ui.add_space(4.0);
                if mode == CardMode::Normal {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add_enabled_ui(!absent, |ui| {
                            ui.menu_button(RichText::new("  +  ").family(theme::bold()), |ui| {
                                if let Some(m) = motive_menu(ui, bank, true) {
                                    action = Some(Action::Apply(vec![id], m));
                                }
                            });
                        });
                        if bank.withdrawals {
                            ui.add_enabled_ui(balance > 0, |ui| {
                                ui.menu_button(
                                    RichText::new("  −  ").family(theme::bold()),
                                    |ui| {
                                        if let Some(m) = motive_menu(ui, bank, false) {
                                            action = Some(Action::Apply(vec![id], m));
                                        }
                                    },
                                );
                            });
                        }
                    });
                } else {
                    // Même hauteur de fiche quel que soit le mode.
                    ui.add_space(ui.spacing().interact_size.y);
                }
            });
        let rect = frame.response.rect;
        if mode != CardMode::Normal {
            let response = ui.interact(rect, ui.id().with(("bank-card", id)), egui::Sense::click());
            if response.clicked() {
                action = Some(if mode == CardMode::Absent {
                    Action::ToggleAbsent(id)
                } else {
                    Action::ToggleSelect(id)
                });
            }
            if mode == CardMode::Select && !absent {
                crate::app::library::paint_check(
                    ui,
                    rect.shrink(4.0),
                    selected,
                    theme::accent(dark),
                );
            }
        }
        // « +1 € » qui monte et s'efface au-dessus de la fiche.
        for (_, delta, started) in self.bank_ui.flashes.iter().filter(|f| f.0 == id) {
            let t = started.elapsed().as_secs_f32() / FLASH_SECONDS;
            let (text, color) = if *delta >= 0 {
                (format!("+{} €", delta), theme::accent_text(dark))
            } else {
                (
                    format!("−{} €", delta.unsigned_abs()),
                    Color32::from_rgb(214, 84, 84),
                )
            };
            ui.painter().text(
                Pos2::new(rect.right() - 40.0, rect.top() + 62.0 - 24.0 * t),
                egui::Align2::CENTER_CENTER,
                text,
                theme::bold_font(22.0),
                color.gamma_multiply(1.0 - t),
            );
        }
        action
    }
}

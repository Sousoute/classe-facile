//! Onglet « Coffre-fort » : objectif collectif, dons et élève mystère.
use super::*;

impl ClasseFacileApp {
    pub(super) fn bank_safe(
        &mut self,
        ui: &mut egui::Ui,
        class: &Classroom,
        day: &str,
        dark: bool,
    ) {
        let bank = &class.bank;
        let order = self.data.student_order;
        let safe = &bank.safe;
        let mut edit: Option<Edit> = None;
        Self::card(ui, |ui| {
            let mut goal_name = safe.goal_name.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut goal_name)
                        .margin(widgets::FIELD)
                        .font(theme::bold_font(18.0))
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                edit = Some(typed(("goal-name", 0), move |b: &mut Bank| {
                    b.safe.goal_name = goal_name
                }));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Objectif");
                let mut goal = safe.goal;
                if ui
                    .add(egui::DragValue::new(&mut goal).range(1..=9999).suffix(" €"))
                    .changed()
                {
                    edit = Some(typed(("goal", 0), move |b: &mut Bank| b.safe.goal = goal));
                }
            });
            ui.add_space(10.0);
            let progress = safe.progress();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} / {}", euros(safe.total), euros(safe.goal)))
                        .size(28.0)
                        .family(theme::bold())
                        .color(theme::accent_text(dark)),
                );
                ui.label(RichText::new(bank::split(safe.total)).color(theme::muted(dark)));
            });
            ui.add(
                egui::ProgressBar::new(progress)
                    .desired_height(14.0)
                    .fill(theme::accent(dark)),
            );
            ui.add_space(6.0);
            if bank.goal_reached() {
                ui.label(
                    RichText::new("★ Objectif atteint ! La classe a gagné sa récompense.")
                        .size(16.0)
                        .family(theme::bold())
                        .color(theme::accent_text(dark)),
                );
                if ui.button("Récompense donnée : vider le coffre").clicked() {
                    let goal = safe.goal;
                    let name = safe.goal_name.clone();
                    edit = Some(clicked(move |b: &mut Bank| {
                        b.safe_change(-i64::from(goal), &format!("Récompense : {name}"), &today())
                    }));
                }
            } else {
                ui.label(
                    RichText::new(format!(
                        "Encore {} pour atteindre l’objectif.",
                        euros(safe.missing())
                    ))
                    .color(theme::muted(dark)),
                );
            }
        });
        ui.add_space(14.0);
        let present: Vec<&Student> = class
            .students
            .iter()
            .filter(|s| !bank.is_absent(s.id, day))
            .collect();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let width = ((ui.available_width() - 36.0) / 3.0).max(220.0);
            let column = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        Self::card(ui, |ui| {
                            ui.set_width(width - 40.0);
                            add(ui)
                        })
                    },
                );
            };
            column(ui, &mut |ui| {
                ui.label(title("Euro collectif", dark));
                ui.label(
                    RichText::new("Pour la classe entière, sans toucher aux porte-monnaie.")
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                ui.horizontal(|ui| {
                    if Self::accent_button(ui, "+1 € pour la classe") {
                        edit = Some(clicked(|b: &mut Bank| {
                            b.safe_change(1, "Euro collectif", &today())
                        }));
                    }
                    if ui.button("−1 €").clicked() {
                        edit = Some(clicked(|b: &mut Bank| {
                            b.safe_change(-1, "Retrait du coffre", &today())
                        }));
                    }
                });
            });
            column(ui, &mut |ui| {
                ui.label(title("Don d’un élève", dark));
                ui.label(
                    RichText::new("L’argent passe du porte-monnaie au coffre.")
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                let donor = self.bank_ui.donor;
                let label = donor
                    .map(|id| Self::student_name(class, id, order))
                    .unwrap_or_else(|| "Choisir un élève".into());
                egui::ComboBox::from_id_salt("bank-donor")
                    .selected_text(label)
                    .width(width - 60.0)
                    .show_ui(ui, |ui| {
                        for s in &present {
                            let text = format!(
                                "{}   {}",
                                s.display_name(order),
                                euros(bank.balance(s.id))
                            );
                            ui.selectable_value(&mut self.bank_ui.donor, Some(s.id), text);
                        }
                    });
                ui.horizontal(|ui| {
                    if self.bank_ui.donation == 0 {
                        self.bank_ui.donation = 1;
                    }
                    ui.add(
                        egui::DragValue::new(&mut self.bank_ui.donation)
                            .range(1..=999)
                            .suffix(" €"),
                    );
                    if ui
                        .add_enabled(donor.is_some(), egui::Button::new("Déposer"))
                        .clicked()
                        && let Some(id) = donor
                    {
                        let amount = self.bank_ui.donation;
                        let name = Self::student_name(class, id, order);
                        match self.try_edit_bank(|b| b.donate(id, amount, &today())) {
                            Some(Ok(())) => self.toast(format!(
                                "{name} a déposé {} dans le coffre. Merci !",
                                euros(amount)
                            )),
                            Some(Err(e)) => self.toast(e),
                            None => {}
                        }
                    }
                });
            });
            column(ui, &mut |ui| {
                ui.label(title("Élève mystère", dark));
                ui.label(
                    RichText::new("Tirage parmi les présents ; rien n’est ajouté tout seul.")
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                let text = self
                    .bank_ui
                    .mystery
                    .map(|id| Self::student_name(class, id, order))
                    .unwrap_or_else(|| "Prêt pour un tirage…".into());
                ui.label(RichText::new(text).size(18.0).family(theme::bold()));
                if ui
                    .add_enabled(
                        !present.is_empty(),
                        egui::Button::new("Tirer un élève mystère"),
                    )
                    .clicked()
                {
                    let mut random = [0u8; 8];
                    if getrandom::fill(&mut random).is_ok() {
                        let i = (u64::from_ne_bytes(random) % present.len() as u64) as usize;
                        self.bank_ui.mystery = Some(present[i].id);
                    }
                }
            });
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            ui.label(card_title("Historique du coffre", dark));
            ui.add_space(6.0);
            let lines = bank.latest(&[Kind::Coffre, Kind::Don], 30);
            if lines.is_empty() {
                ui.label(RichText::new("Le coffre est encore vide.").color(theme::muted(dark)));
            }
            for e in lines {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(display_date(&e.date))
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                    let (out, label) = e.safe_line();
                    ui.label(
                        RichText::new(format!("{}{} €", if out { "−" } else { "+" }, e.amount))
                            .family(theme::bold()),
                    );
                    if e.kind == Kind::Don {
                        ui.label(format!(
                            "Don de {}",
                            Self::student_name(class, e.student_id.unwrap_or(0), order)
                        ));
                    } else {
                        ui.label(label);
                    }
                });
            }
        });
        if let Some(edit) = edit {
            self.bank_edit(edit);
        }
    }
}

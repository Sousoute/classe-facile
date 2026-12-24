//! Onglet « Récompenses » : magasin et derniers achats.
use super::*;

impl ClasseFacileApp {
    pub(super) fn bank_shop(
        &mut self,
        ui: &mut egui::Ui,
        class: &Classroom,
        day: &str,
        dark: bool,
    ) {
        let bank = &class.bank;
        let order = self.data.student_order;
        let mut action = None;
        let mut edit: Option<Edit> = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(card_title("Magasin des récompenses", dark));
            ui.label(
                RichText::new("Les noms et les prix se modifient directement. « Acheter » ne propose que les élèves qui ont assez.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
            ui.add_space(10.0);
            egui::Grid::new("bank-rewards")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    for (i, reward) in bank.rewards.iter().enumerate() {
                        let mut name = reward.name.clone();
                        let r = ui.add_sized(
                            [300.0, 30.0],
                            egui::TextEdit::singleline(&mut name).margin(widgets::FIELD),
                        );
                        if r.changed() {
                            edit = Some(typed(("reward-name", i), move |b: &mut Bank| {
                                b.rewards[i].name = name
                            }));
                        }
                        let mut price = reward.price;
                        if ui
                            .add(egui::DragValue::new(&mut price).range(0..=999).suffix(" €"))
                            .changed()
                        {
                            edit = Some(typed(("reward-price", i), move |b: &mut Bank| {
                                b.rewards[i].price = price
                            }));
                        }
                        let buyers: Vec<&Student> = class
                            .students
                            .iter()
                            .filter(|s| {
                                bank.balance(s.id) >= reward.price && !bank.is_absent(s.id, day)
                            })
                            .collect();
                        ui.add_enabled_ui(!buyers.is_empty(), |ui| {
                            ui.menu_button(format!("Acheter ({})…", buyers.len()), |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(320.0)
                                    .show(ui, |ui| {
                                        for s in &buyers {
                                            if ui
                                                .button(format!(
                                                    "{}   {}",
                                                    s.display_name(order),
                                                    euros(bank.balance(s.id))
                                                ))
                                                .clicked()
                                            {
                                                action = Some(Action::Buy(s.id, i));
                                                ui.close();
                                            }
                                        }
                                    });
                            })
                            .response
                            .on_disabled_hover_text("Aucun élève présent n’a assez d’argent.");
                        });
                        if ui
                            .small_button("×")
                            .on_hover_text("Supprimer la récompense")
                            .clicked()
                        {
                            edit = Some(clicked(move |b: &mut Bank| {
                                b.rewards.remove(i);
                            }));
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            if ui.button("+ Ajouter une récompense").clicked() {
                edit = Some(clicked(|b: &mut Bank| {
                    b.rewards.push(bank::Reward {
                        name: "Nouvelle récompense".into(),
                        price: 5,
                    })
                }));
            }
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            ui.label(card_title("Derniers achats", dark));
            ui.add_space(6.0);
            let purchases = bank.latest(&[Kind::Achat], 30);
            if purchases.is_empty() {
                ui.label(RichText::new("Aucun achat pour l’instant.").color(theme::muted(dark)));
            }
            for e in purchases {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(display_date(&e.date))
                            .size(12.0)
                            .color(theme::muted(dark)),
                    );
                    ui.label(
                        RichText::new(Self::student_name(class, e.student_id.unwrap_or(0), order))
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    ui.label(format!("« {} » · {}", e.label, euros(e.amount)));
                });
            }
        });
        if let Some(edit) = edit {
            self.bank_edit(edit);
        }
        if let Some(a) = action {
            self.bank_action(class, a, day);
        }
    }
}

//! Onglet « Motifs et réglages », musique de la banque comprise.
use super::*;

impl ClasseFacileApp {
    pub(super) fn bank_settings(&mut self, ui: &mut egui::Ui, class: &Classroom, dark: bool) {
        let bank = &class.bank;
        let mut edit: Option<Edit> = None;
        self.bank_music_card(ui, dark);
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(card_title("Motifs", dark));
            ui.label(
                RichText::new("Un motif nomme un comportement observable. Montant positif : gain ; négatif : retrait.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            egui::Grid::new("bank-motives")
                .num_columns(3)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    for (i, m) in bank.motives.iter().enumerate() {
                        let mut label = m.label.clone();
                        if ui
                            .add_sized(
                                [280.0, 30.0],
                                egui::TextEdit::singleline(&mut label).margin(widgets::FIELD),
                            )
                            .changed()
                        {
                            edit = Some(typed(("motive-label", i), move |b: &mut Bank| {
                                b.motives[i].label = label
                            }));
                        }
                        let mut amount = m.amount;
                        if ui
                            .add(
                                egui::DragValue::new(&mut amount)
                                    .range(-10..=10)
                                    .suffix(" €"),
                            )
                            .changed()
                            && amount != 0
                        {
                            edit = Some(typed(("motive-amount", i), move |b: &mut Bank| {
                                b.motives[i].amount = amount
                            }));
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text("Supprimer le motif")
                            .clicked()
                        {
                            edit = Some(clicked(move |b: &mut Bank| {
                                b.motives.remove(i);
                            }));
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.bank_ui.new_motive)
                        .margin(widgets::FIELD)
                        .hint_text("Nouveau motif (ex. : Prise de parole)")
                        .desired_width(280.0),
                );
                if self.bank_ui.new_motive_amount == 0 {
                    self.bank_ui.new_motive_amount = 1;
                }
                ui.add(
                    egui::DragValue::new(&mut self.bank_ui.new_motive_amount)
                        .range(-10..=10)
                        .suffix(" €"),
                );
                let label = self.bank_ui.new_motive.trim().to_owned();
                let amount = self.bank_ui.new_motive_amount;
                if ui
                    .add_enabled(
                        !label.is_empty() && amount != 0,
                        egui::Button::new("Ajouter"),
                    )
                    .clicked()
                {
                    self.bank_ui.new_motive.clear();
                    edit = Some(clicked(move |b: &mut Bank| {
                        b.motives.push(Motive { label, amount })
                    }));
                }
            });
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut withdrawals = bank.withdrawals;
            if ui
                .checkbox(
                    &mut withdrawals,
                    "Autoriser les retraits (bouton « − » sur les fiches)",
                )
                .changed()
            {
                edit = Some(clicked(move |b: &mut Bank| b.withdrawals = withdrawals));
            }
            ui.label(
                RichText::new("Sans retraits, la banque ne fait que reconnaître ce qui va bien.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
        });
        ui.add_space(14.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(card_title("Remise à zéro", dark));
            ui.label(
                RichText::new("Vide les porte-monnaie, le coffre et l’historique de cette classe. Les motifs et le magasin sont gardés ; « Annuler » permet de revenir en arrière.")
                    .size(13.0)
                    .color(theme::muted(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                toggle(ui, &mut self.bank_ui.confirm_reset, "Je confirme");
                if ui
                    .add_enabled(
                        self.bank_ui.confirm_reset,
                        egui::Button::new("Tout remettre à zéro"),
                    )
                    .clicked()
                {
                    self.bank_ui.confirm_reset = false;
                    self.edit_bank(Bank::reset_money);
                    self.toast(format!("Banque de la {} remise à zéro.", class.name));
                }
            });
        });
        if let Some(edit) = edit {
            self.bank_edit(edit);
        }
    }

    /// Lance la musique en entrant dans l'onglet Banque, l'arrête en sortant.
    pub(crate) fn update_music(&mut self) {
        if self.podium_music() {
            return;
        }
        let wanted = (self.page == Page::Banque && self.data.bank_music_on)
            .then(|| self.data.bank_music.clone())
            .flatten();
        match wanted {
            Some(path) => {
                let volume = self.data.bank_music_volume.clamp(0.0, 1.0);
                if let Some(error) = self.music.play_loop(std::path::Path::new(&path), volume) {
                    self.toast(format!("Musique de la banque : {error}."));
                }
            }
            None => self.music.stop(),
        }
    }

    pub(super) fn bank_music_card(&mut self, ui: &mut egui::Ui, dark: bool) {
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(card_title("Musique de la banque", dark));
            ui.label(
                RichText::new(
                    "Jouée en boucle tant que l’onglet Banque est ouvert. Le fichier est recopié sur cet ordinateur.",
                )
                .size(13.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if self.data.bank_music.is_some() {
                    "Changer de musique…"
                } else {
                    "Choisir une musique…"
                };
                if ui.button(label).clicked()
                    && let Some(source) = rfd::FileDialog::new()
                        .add_filter("Musique", &crate::media::MUSIC_EXTENSIONS)
                        .pick_file()
                {
                    match crate::media::store_music(&source) {
                        Ok(path) => {
                            if let Some(old) = self.data.bank_music.replace(path) {
                                let _ = fs::remove_file(old);
                            }
                            self.data.bank_music_on = true;
                            self.music.reset_failure();
                            save(&self.data);
                            self.toast("Musique enregistrée : elle joue dans l’onglet Banque.");
                        }
                        Err(error) => self.toast(format!("Musique non ajoutée : {error}.")),
                    }
                }
                if self.data.bank_music.is_some() && ui.button("Retirer la musique").clicked() {
                    if let Some(old) = self.data.bank_music.take() {
                        let _ = fs::remove_file(old);
                    }
                    save(&self.data);
                }
            });
            if self.data.bank_music.is_some() {
                ui.add_space(6.0);
                let mut on = self.data.bank_music_on;
                if toggle(ui, &mut on, "Jouer la musique").changed() {
                    self.data.bank_music_on = on;
                    save(&self.data);
                }
                ui.horizontal(|ui| {
                    ui.label("Volume");
                    let mut volume = (self.data.bank_music_volume * 100.0).round();
                    let slider = ui.add(egui::Slider::new(&mut volume, 0.0..=100.0).suffix(" %"));
                    if slider.changed() {
                        self.data.bank_music_volume = volume / 100.0;
                    }
                    if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                        save(&self.data);
                    }
                });
            }
        });
    }
}

//! Paramètres : apparence, voix, protection des données. Une fenêtre en
//! sections, comme les réglages du système.

use super::*;

impl ClasseFacileApp {
    pub(super) fn settings_section(ui: &mut egui::Ui, title: &str) {
        let dark = ui.visuals().dark_mode;
        ui.add_space(6.0);
        ui.label(
            RichText::new(title)
                .size(13.0)
                .family(theme::bold())
                .color(theme::muted(dark)),
        );
        ui.add_space(2.0);
    }

    /// Groupe de réglages : un fond légèrement teinté aux coins arrondis.
    pub(super) fn settings_group<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let dark = ui.visuals().dark_mode;
        egui::Frame::new()
            .fill(theme::subtle_fill(dark))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Sur le fond gris du groupe, les champs sont blancs.
                ui.visuals_mut().text_edit_bg_color = Some(theme::card_fill(dark));
                add(ui)
            })
            .inner
    }

    pub(crate) fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new("Paramètres")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            // Centrée sous la barre du haut, sans la recouvrir.
            .anchor(egui::Align2::CENTER_CENTER, [0.0, navbar::HEIGHT / 2.0])
            .show(ctx, |ui| {
                ui.set_width(520.0);
                let max_height = ctx.content_rect().height() - navbar::HEIGHT - 130.0;
                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .min_scrolled_height(max_height.min(560.0))
                    .show(ui, |ui| self.settings_content(ui));
            });
        if !open {
            self.settings_open = false;
        }
    }

    fn settings_content(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        Self::settings_section(ui, "Apparence");
        Self::settings_group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Thème");
                ui.add_space(8.0);
                if let Some(i) =
                    widgets::segmented(ui, &["Clair", "Sombre"], usize::from(self.dark_theme))
                {
                    let value = i == 1;
                    self.dark_theme = value;
                    self.data.dark_theme = value;
                    save(&self.data);
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Couleur d’accent");
                ui.add_space(8.0);
                for (index, color) in theme::ACCENTS.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                    theme::set_accent(index);
                    let fill = theme::accent(dark);
                    theme::set_accent(self.data.accent);
                    let selected = self.data.accent == index;
                    let hover = ui.ctx().animate_bool_with_time(
                        response.id,
                        response.hovered() || selected,
                        theme::motion(0.14),
                    );
                    let center = rect.center();
                    ui.painter().circle_filled(center, 8.5 + 1.5 * hover, fill);
                    if selected {
                        ui.painter().circle_filled(center, 3.0, Color32::WHITE);
                    }
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if response.on_hover_text(color.name).clicked() {
                        self.data.accent = index;
                        theme::set_accent(index);
                        save(&self.data);
                    }
                }
            });
            ui.add_space(8.0);
            self.backdrop_settings(ui);
            ui.add_space(8.0);
            if toggle(ui, &mut self.data.reduce_motion, "Réduire les animations").changed() {
                theme::set_reduce_motion(self.data.reduce_motion);
                save(&self.data);
            }
        });

        ui.add_space(10.0);
        Self::settings_section(ui, "Matière");
        Self::settings_group(ui, |ui| {
            let mut french = self.data.french;
            if toggle(ui, &mut french, "Module Français").changed() {
                self.set_french(french);
            }
            ui.label(
                RichText::new(
                    "Bibliothèque, rallye lecture, fluence, diagnostic de 6e et évaluations \
                     nationales. L’éteindre masque ces outils sans rien effacer.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
        });

        ui.add_space(10.0);
        Self::settings_section(ui, "Collège");
        Self::settings_group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Nom de l’établissement");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.data.school_name)
                            .margin(widgets::FIELD)
                            .hint_text("Collège des Tilleuls")
                            .desired_width(260.0),
                    )
                    .changed()
                {
                    save(&self.data);
                }
            });
            ui.label(
                RichText::new("Affiché en tête des bulletins souvenirs (Réunion parents).")
                    .size(12.0)
                    .color(theme::muted(dark)),
            );
        });

        ui.add_space(10.0);
        Self::settings_section(ui, "Liste du collège");
        Self::settings_group(ui, |ui| {
            if ui.button("Partage et mes classes…").clicked() {
                self.open_roster();
            }
        });

        ui.add_space(10.0);
        Self::settings_section(ui, "Voix");
        Self::settings_group(ui, |ui| self.voice_settings(ui));

        ui.add_space(10.0);
        Self::settings_section(ui, "Sauvegardes");
        Self::settings_group(ui, |ui| self.backup_settings(ui));

        ui.add_space(10.0);
        Self::settings_section(ui, "Changer d’ordinateur");
        Self::settings_group(ui, |ui| self.transfer_settings(ui));

        ui.add_space(10.0);
        Self::settings_section(ui, "Chiffrement du fichier de données");
        Self::settings_group(ui, |ui| {
            if secure_store_exists() {
                ui.label(
                    "La sauvegarde chiffrée est active ; un mot de passe sera demandé au \
                     prochain démarrage.",
                );
                ui.label(
                    RichText::new("Perdre ce mot de passe rendra les données irrécupérables.")
                        .color(theme::warn_text(dark)),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.password_disable_confirm)
                        .password(true)
                        .hint_text("Mot de passe actuel pour désactiver")
                        .margin(egui::Margin::symmetric(10, 7))
                        .desired_width(340.0),
                );
                if ui
                    .button("Désactiver le chiffrement (créer une copie JSON)")
                    .clicked()
                {
                    self.disable_encryption();
                }
            } else {
                ui.label(
                    RichText::new(
                        "Optionnel. Le mot de passe ne peut pas être récupéré : conservez-le \
                         avant d’activer.",
                    )
                    .color(theme::muted(dark)),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.password_first)
                        .password(true)
                        .hint_text("Mot de passe (10 caractères minimum)")
                        .margin(egui::Margin::symmetric(10, 7))
                        .desired_width(340.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.password_confirm)
                        .password(true)
                        .hint_text("Confirmer le mot de passe")
                        .margin(egui::Margin::symmetric(10, 7))
                        .desired_width(340.0),
                );
                if ui.button("Activer le chiffrement").clicked() {
                    self.save_encrypted();
                }
            }
            if !self.secure_message.is_empty() {
                ui.colored_label(GREEN, &self.secure_message);
            }
        });

        ui.add_space(10.0);
        Self::settings_section(ui, "Effacer les données personnelles d’un élève");
        Self::settings_group(ui, |ui| {
            let names = self
                .current()
                .map(|c| {
                    c.students
                        .iter()
                        .map(|s| (s.id, format!("{} {}", s.first, s.last)))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let pending = self
                .erase_student_pending
                .and_then(|id| names.iter().find(|(i, _)| *i == id));
            if let Some((id, name)) = pending {
                let id = *id;
                ui.label(format!("Confirmez l’effacement complet de {name} ?"));
                ui.horizontal(|ui| {
                    if ui.button("Annuler").clicked() {
                        self.erase_student_pending = None;
                    }
                    if ui.button("Effacer définitivement").clicked() {
                        self.student_erase_confirmed = true;
                    }
                });
                if self.student_erase_confirmed {
                    self.erase_student_personal_data(id);
                }
            } else {
                egui::ComboBox::from_id_salt("erase_student")
                    .selected_text("Choisir un élève à effacer…")
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for (id, name) in &names {
                            if ui.selectable_label(false, name).clicked() {
                                self.erase_student_pending = Some(*id);
                                self.student_erase_confirmed = false;
                            }
                        }
                    });
            }
        });
        ui.add_space(12.0);
        ui.label(
            RichText::new(concat!("Classe Facile ", env!("CARGO_PKG_VERSION")))
                .size(12.0)
                .color(theme::muted(dark)),
        );
    }

    /// Repasse du fichier chiffré à une copie JSON en clair.
    fn disable_encryption(&mut self) {
        let encrypted = fs::read(secure_store_path()).ok();
        let has_password = store_password().lock().ok().is_some_and(|p| p.is_some());
        let Some(bytes) = encrypted.filter(|_| has_password) else {
            self.secure_message = "Mot de passe incorrect ou fichier indisponible.".into();
            return;
        };
        let Some(plain) = decrypt_store(&bytes, self.password_disable_confirm.as_bytes()) else {
            self.secure_message = "Mot de passe incorrect.".into();
            return;
        };
        let temp = data_path().with_extension("json.tmp");
        if fs::write(&temp, plain).is_ok() && fs::rename(temp, data_path()).is_ok() {
            let _ = fs::remove_file(secure_store_path());
            if let Ok(mut saved) = store_password().lock() {
                *saved = None;
            }
            self.password_disable_confirm.clear();
            self.encryption_enabled = false;
            self.account_follows_encryption();
            self.secure_message = "Une copie JSON non chiffrée est maintenant active.".into();
        } else {
            self.secure_message = "Impossible d’écrire le fichier JSON en clair.".into();
        }
    }
}

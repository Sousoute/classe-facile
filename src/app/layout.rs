use super::*;

impl ClasseFacileApp {
    pub(crate) fn top_bar(&mut self, root_ui: &mut egui::Ui) {
        egui::Panel::top("top_v2")
            .frame(
                egui::Frame::new()
                    .fill(theme::card_fill(self.dark_theme))
                    .inner_margin(egui::Margin::symmetric(26, 15))
                    .stroke(Stroke::new(1.0, theme::border(self.dark_theme))),
            )
            .show(root_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("✦ Classe Facile")
                            .size(19.0)
                            .strong()
                            .color(theme::accent(self.dark_theme)),
                    );
                    if let Some(class) = self.current() {
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{}  {}", class.icon, class.name))
                                .size(13.0)
                                .strong()
                                .color(theme::text(self.dark_theme)),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(theme::selected_fill(self.dark_theme))
                            .corner_radius(CornerRadius::same(20))
                            .inner_margin(egui::Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("●  Données locales")
                                        .size(11.0)
                                        .strong()
                                        .color(if self.dark_theme {
                                            theme::accent(true)
                                        } else {
                                            GREEN
                                        }),
                                );
                            });
                    });
                });
                if !self.data.classes.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let mut active = self.data.active_class;
                        egui::ComboBox::from_id_salt("select_class")
                            .selected_text(self.data.classes.get(active)
                                .map(|class| format!("{}  {}", class.icon, class.name))
                                .unwrap_or_else(|| "Choisir une classe".into()))
                            .show_ui(ui, |ui| {
                                for (index, class) in self.data.classes.iter().enumerate() {
                                    ui.selectable_value(&mut active, index, format!("{}  {}", class.icon, class.name));
                                }
                            });
                        if active != self.data.active_class {
                            if self.server.is_some() {
                                self.toast("Fermez d’abord la session QCM réseau avant de changer de classe.");
                            } else {
                                self.push_undo_snapshot();
                                self.data.active_class = active;
                                self.selected_student = None;
                                self.page = Page::Accueil;
                                save(&self.data);
                            }
                        }
                        let mut icon = self.current().map(|class| class.icon.clone()).unwrap_or_else(|| "📘".into());
                        egui::ComboBox::from_id_salt("class_icon")
                            .selected_text(format!("Icône {icon}"))
                            .show_ui(ui, |ui| {
                                for option in ["📘", "🧪", "🎨", "🌍", "📐", "🧬", "🎵", "⭐", "⚽", "💻"] {
                                    ui.selectable_value(&mut icon, option.into(), option);
                                }
                            });
                        if self.current().is_some_and(|class| class.icon != icon) {
                            if let Some(class) = self.current_mut() { class.icon = icon; }
                            save(&self.data);
                        }
                        if ui.button("⚙ Gérer les classes").clicked() {
                            self.class_manager_open = true;
                            self.class_edit_index = None;
                            self.class_delete_pending = None;
                        }
                    });
                }
            });
    }
    pub(crate) fn sidebar(&mut self, root_ui: &mut egui::Ui) {
        // New panel ID resets any stale persisted width/position from earlier layouts.
        egui::Panel::left("sidebar_v4")
            .resizable(false)
            .exact_size(236.0)
            .frame(
                egui::Frame::new()
                    .fill(if self.dark_theme {
                        Color32::from_rgb(26, 35, 49)
                    } else {
                        theme::SIDEBAR
                    })
                    .inner_margin(egui::Margin::symmetric(16, 22))
                    .stroke(Stroke::new(1.0, theme::border(self.dark_theme))),
            )
            .show(root_ui, |ui| {
                ui.set_clip_rect(ui.max_rect());
                ui.label(
                    RichText::new("ESPACE ENSEIGNANT")
                        .size(10.0)
                        .strong()
                        .color(MUTED),
                );
                ui.add_space(14.0);
                for (page, icon, label) in [
                    (Page::Accueil, "⌂", "Vue d’ensemble"),
                    (Page::Eleves, "♙", "Élèves"),
                    (Page::Notes, "▤", "Carnet de notes"),
                    (Page::Plan, "▦", "Plan de classe"),
                    (Page::Roulette, "◉", "Roulette élèves"),
                    (Page::Qcm, "☷", "QCM en ligne"),
                ] {
                    let selected = self.page == page;
                    let button = egui::Button::new(
                        RichText::new(format!("{icon}     {label}"))
                            .size(14.0)
                            .color(if selected {
                                theme::accent(self.dark_theme)
                            } else {
                                theme::text(self.dark_theme)
                            }),
                    )
                    .fill(if selected {
                        theme::selected_fill(self.dark_theme)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .corner_radius(11)
                    .stroke(if selected {
                        Stroke::new(1.0, theme::border(self.dark_theme))
                    } else {
                        Stroke::NONE
                    });
                    if ui.add_sized([ui.available_width(), 44.0], button).clicked() {
                        self.page = page;
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(12.0);
                if ui.button("⚙ Paramètres").clicked() {
                    self.settings_open = !self.settings_open;
                }
                ui.vertical(|ui| {
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::Button::new("↶ Annuler  ·  Ctrl+Z"),
                        )
                        .clicked()
                    {
                        self.undo();
                    }
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::Button::new("↷ Rétablir  ·  Ctrl+Y"),
                        )
                        .clicked()
                    {
                        self.redo();
                    }
                });
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);
                if !self.data.classes.is_empty()
                    && ui.button("⚙ Gérer les classes existantes").clicked()
                {
                    self.class_manager_open = true;
                }
                ui.add_space(8.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 43.0],
                        egui::Button::new(
                            RichText::new("＋ Nouvelle classe")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(BLUE)
                        .corner_radius(11),
                    )
                    .clicked()
                {
                    self.new_class_name.clear();
                    self.class_icon = "📘".into();
                    self.new_class_dialog = true;
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        RichText::new(concat!(
                            "Version ",
                            env!("CARGO_PKG_VERSION"),
                            " • conçue pour les enseignants"
                        ))
                        .size(10.0)
                        .color(MUTED),
                    );
                });
            });
    }
    pub(crate) fn draw(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.sync_from_server();
        self.sync_portal(false);
        if self.portal.is_some() {
            // Sans interaction, egui ne redessine pas : on se réveille pour recevoir les notes.
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            self.undo();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) {
            self.redo();
        }
        theme::apply(&ctx, self.dark_theme);
        // egui clears unpainted panel gaps with the renderer's black clear color.
        // Paint the whole client area first so stale panel geometry cannot leave a black strip.
        let client_rect = ctx.content_rect();
        let background = if self.dark_theme {
            Color32::from_rgb(23, 31, 44)
        } else {
            BACKGROUND
        };
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            client_rect,
            CornerRadius::ZERO,
            background,
        );
        self.top_bar(root_ui);
        self.sidebar(root_ui);
        if self.settings_open {
            egui::Window::new("Paramètres et protection des données").collapsible(false).resizable(true).show(&ctx,|ui|{ui.checkbox(&mut self.dark_theme,"Thème sombre");ui.separator();ui.label(RichText::new("Chiffrement optionnel du fichier de données").strong());if secure_store_exists(){ui.label("La sauvegarde chiffrée est active; un mot de passe sera demandé au prochain démarrage.");ui.label("⚠ Perdre ce mot de passe rendra les données irrécupérables.");ui.add(egui::TextEdit::singleline(&mut self.password_disable_confirm).password(true).hint_text("Mot de passe actuel pour désactiver"));if ui.button("Désactiver le chiffrement (créer une copie JSON)").clicked(){let encrypted=fs::read(secure_store_path()).ok();let has_password=store_password().lock().ok().is_some_and(|p|p.is_some());if let Some(bytes)=encrypted.filter(|_|has_password){if let Some(plain)=decrypt_store(&bytes,self.password_disable_confirm.as_bytes()){let temp=data_path().with_extension("json.tmp");if fs::write(&temp,plain).is_ok()&&fs::rename(temp,data_path()).is_ok(){let _=fs::remove_file(secure_store_path());if let Ok(mut saved)=store_password().lock(){*saved=None;}self.password_disable_confirm.clear();self.encryption_enabled=false;self.secure_message="Une copie JSON non chiffrée est maintenant active.".into();}else{self.secure_message="Impossible d’écrire le fichier JSON en clair.".into();}}else{self.secure_message="Mot de passe incorrect.".into();}}else{self.secure_message="Mot de passe incorrect ou fichier indisponible.".into();}}}else{ui.label("Le mot de passe ne peut pas être récupéré. Conservez-le avant activation.");ui.add(egui::TextEdit::singleline(&mut self.password_first).password(true).hint_text("Mot de passe (10 caractères minimum)"));ui.add(egui::TextEdit::singleline(&mut self.password_confirm).password(true).hint_text("Confirmer le mot de passe"));if ui.button("Activer le chiffrement").clicked(){self.save_encrypted();}}
            ui.separator();ui.label(RichText::new("Effacer les données personnelles d’un élève").strong());let names=self.current().map(|c|c.students.iter().map(|s|format!("{} {}",s.first,s.last)).collect::<Vec<_>>()).unwrap_or_default();if let Some(index)=self.erase_student_pending{ui.label(format!("Confirmez l’effacement complet de {} ?",names.get(index).map(String::as_str).unwrap_or("cet élève")));ui.horizontal(|ui|{if ui.button("Annuler").clicked(){self.erase_student_pending=None;}if ui.button("Effacer définitivement").clicked(){self.student_erase_confirmed=true;}});if self.student_erase_confirmed{self.erase_student_personal_data(index);}}else{egui::ComboBox::from_id_salt("erase_student").selected_text("Choisir un élève à effacer…").show_ui(ui,|ui|{for (i,name) in names.iter().enumerate(){if ui.selectable_label(false,name).clicked(){self.erase_student_pending=Some(i);}}});}
            if !self.secure_message.is_empty(){ui.colored_label(GREEN,&self.secure_message);}
        });
        }
        if self.class_manager_open {
            egui::Window::new("Gérer les classes")
                .collapsible(false)
                .resizable(true)
                .show(&ctx, |ui| {
                    ui.label("Renommez ou supprimez une classe. La suppression retire aussi les élèves, notes, plans et QCM de cette classe.");
                    ui.separator();
                    let classes = self.data.classes.iter().enumerate().map(|(index, class)| (index, class.name.clone(), class.icon.clone())).collect::<Vec<_>>();
                    for (index, name, icon) in classes {
                        ui.horizontal(|ui| {
                            ui.label(format!("{icon}  {name}"));
                            if self.class_edit_index == Some(index) {
                                ui.add(egui::TextEdit::singleline(&mut self.class_edit_name).desired_width(180.0));
                                if ui.button("Enregistrer").clicked() {
                                    let renamed = self.class_edit_name.trim().to_owned();
                                    if !renamed.is_empty() {
                                        self.push_undo_snapshot();
                                        if let Some(class) = self.data.classes.get_mut(index) { class.name = renamed; }
                                        save(&self.data);
                                        self.class_edit_index = None;
                                    }
                                }
                                if ui.button("Annuler").clicked() { self.class_edit_index = None; }
                            } else {
                                if ui.button("✎ Renommer").clicked() {
                                    self.class_edit_name = name.clone();
                                    self.class_edit_index = Some(index);
                                }
                                if ui.button("🗑 Supprimer").clicked() { self.class_delete_pending = Some(name.clone()); }
                            }
                        });
                        if self.class_delete_pending.as_deref() == Some(name.as_str()) {
                            ui.horizontal(|ui| {
                                ui.colored_label(Color32::from_rgb(180, 55, 55), format!("Supprimer « {name} » et toutes ses données ?"));
                                if ui.button("Confirmer").clicked() {
                                    if self.server.is_some() {
                                        self.toast("Arrêtez d’abord le serveur QCM avant de supprimer une classe.");
                                    } else {
                                        self.push_undo_snapshot();
                                        let remove_index = self.data.classes.iter().position(|class| class.name == name);
                                        if let Some(remove_index) = remove_index {
                                            self.data.classes.remove(remove_index);
                                            if self.data.classes.is_empty() { self.data.active_class = 0; }
                                            else if self.data.active_class > remove_index { self.data.active_class -= 1; }
                                            else if self.data.active_class == remove_index { self.data.active_class = remove_index.min(self.data.classes.len() - 1); }
                                        }
                                        self.page = Page::Accueil;
                                        self.selected_student = None;
                                        save(&self.data);
                                        self.class_delete_pending = None;
                                    }
                                }
                                if ui.button("Garder").clicked() { self.class_delete_pending = None; }
                            });
                        }
                    }
                    ui.separator();
                    if ui.button("Fermer").clicked() { self.class_manager_open = false; }
                });
        }
        if self.new_class_dialog {
            egui::Window::new("Créer une classe")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.label("Nom de la classe");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_class_name)
                            .hint_text("Ex. 6e A")
                            .desired_width(300.0),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Icône");
                        egui::ComboBox::from_id_salt("new_class_icon")
                            .selected_text(&self.class_icon)
                            .show_ui(ui, |ui| {
                                for icon in
                                    ["📘", "🧪", "🎨", "🌍", "📐", "🧬", "🎵", "⭐", "⚽", "💻"]
                                {
                                    ui.selectable_value(&mut self.class_icon, icon.into(), icon);
                                }
                            });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Créer la classe")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(BLUE)
                                .corner_radius(10),
                            )
                            .clicked()
                        {
                            let name = self.new_class_name.trim().to_owned();
                            if !name.is_empty() {
                                self.push_undo_snapshot();
                                let mut class = Classroom::new(name);
                                class.icon = self.class_icon.clone();
                                self.data.classes.push(class);
                                self.data.active_class = self.data.classes.len() - 1;
                                self.page = Page::Accueil;
                                save(&self.data);
                                self.toast("Votre classe est prête !");
                                self.new_class_dialog = false;
                            }
                        }
                        if ui.button("Annuler").clicked() {
                            self.new_class_dialog = false;
                        }
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(if self.dark_theme {
                        Color32::from_rgb(23, 31, 44)
                    } else {
                        BACKGROUND
                    })
                    .inner_margin(egui::Margin::symmetric(32, 30)),
            )
            .show(root_ui, |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| match self.page {
                        Page::Accueil => self.home(ui),
                        Page::Eleves => self.students_page(ui),
                        Page::Notes => self.grades_page(ui),
                        Page::Plan => self.seating_page(ui),
                        Page::Roulette => self.wheel_page(ui),
                        Page::Qcm => self.quiz_page(ui),
                    });
            });
        if let Some(alert) = take_storage_alert() {
            self.storage_alert = Some(alert);
        }
        if let Some(alert) = self.storage_alert.clone() {
            egui::Window::new("⚠ Problème de données")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 40.0])
                .show(&ctx, |ui| {
                    ui.set_max_width(460.0);
                    ui.label(RichText::new(alert).color(Color32::from_rgb(174, 52, 52)));
                    ui.add_space(8.0);
                    if ui.button("J’ai compris").clicked() {
                        self.storage_alert = None;
                    }
                });
        }
        if let Some(message) = self.notice.clone() {
            if !message.starts_with("seat:") && !message.starts_with("student:") {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-24.0, -20.0])
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(28, 47, 75))
                            .corner_radius(12)
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.label(RichText::new(message).color(Color32::WHITE));
                            });
                    });
            }
        }
    }
}

impl eframe::App for ClasseFacileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui, _frame);
    }
}

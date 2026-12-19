use super::*;

impl ClasseFacileApp {
    /// Entrée de la barre latérale : icône teintée d'accent, libellé, survol
    /// adouci. La pastille de sélection est dessinée à part, sous les entrées.
    fn nav_row(ui: &mut egui::Ui, height: f32) -> (egui::Rect, egui::Response) {
        ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            egui::Sense::click(),
        )
    }

    /// Dessine une entrée ; `selected` (0 à 1) : part de la pastille qui la couvre.
    fn paint_nav(
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
        icon: Icon,
        label: &str,
        selected: f32,
    ) {
        let dark = ui.visuals().dark_mode;
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            response.hovered(),
            theme::motion(0.12),
        );
        if hover > 0.0 && selected < 0.5 {
            ui.painter().rect_filled(
                rect,
                7.0,
                theme::hover_fill(dark).gamma_multiply(hover * (1.0 - selected)),
            );
        }
        let icon_color = theme::mix(theme::accent(dark), Color32::WHITE, selected);
        let text_color = theme::mix(theme::nav_text(dark), Color32::WHITE, selected);
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(
                Pos2::new(rect.left() + 19.0, rect.center().y),
                Vec2::splat(17.0),
            ),
            icon,
            icon_color,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 37.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            text_color,
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    /// Notification en pastille, en bas au centre : elle glisse vers le haut
    /// en apparaissant, reste le temps de la lire puis s'efface.
    fn show_toast(&mut self, ctx: &egui::Context, message: &str) {
        let dark = self.dark_theme;
        let shown = self.notice_at.elapsed().as_secs_f32();
        let stay = (2.6 + message.chars().count() as f32 * 0.035).min(7.0);
        let fade = theme::motion(0.3).max(0.01);
        if shown > stay + fade {
            self.notice = None;
            return;
        }
        let enter = widgets::progress(ctx, self.notice_at, 0.28);
        let leave = ((shown - stay) / fade).clamp(0.0, 1.0);
        let opacity = enter * (1.0 - leave);
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let offset = (1.0 - enter) * 18.0 + leave * 8.0;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -26.0 + offset])
            .interactable(false)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                ui.multiply_opacity(opacity);
                egui::Frame::new()
                    .fill(if dark {
                        Color32::from_rgb(58, 58, 62)
                    } else {
                        Color32::from_rgb(36, 36, 40)
                    })
                    .corner_radius(20)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(60),
                    })
                    .inner_margin(egui::Margin::symmetric(18, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0);
                        ui.label(RichText::new(message).color(Color32::WHITE));
                    });
            });
    }

    pub(crate) fn sidebar(&mut self, root_ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        // New panel ID resets any stale persisted width/position from earlier layouts.
        egui::Panel::left("sidebar_mac")
            .resizable(false)
            .exact_size(232.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::sidebar_fill(dark))
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 18,
                        bottom: 12,
                    })
                    .stroke(Stroke::new(1.0, theme::border(dark))),
            )
            .show(root_ui, |ui| {
                ui.set_clip_rect(ui.max_rect());
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    let logo = self.logo_texture(ui.ctx());
                    ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(30.0)));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Classe Facile")
                            .size(16.0)
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                });
                ui.add_space(16.0);
                self.class_switcher(ui);
                // Les entrées d'abord (pour connaître leur place), puis la
                // pastille qui glisse vers la page choisie, puis les libellés.
                let pill = ui.painter().add(egui::Shape::Noop);
                let mut rows = Vec::new();
                // L'évaluation diagnostique n'existe que pour les classes de 6e.
                let mut follow_up = vec![
                    (Page::Evaluations, Icon::Levels, "Évaluations nationales"),
                    (Page::Fluence, Icon::Fluency, "Fluence de lecture"),
                ];
                if self.is_sixth_grade() {
                    follow_up.push((Page::Diagnostic, Icon::Diagnostic, "Diagnostic 6e"));
                }
                follow_up.push((Page::Reunion, Icon::Radar, "Réunion parents"));
                let sections = [
                    (
                        "Classe",
                        &[
                            (Page::Accueil, Icon::Home, "Vue d’ensemble"),
                            (Page::Eleves, Icon::Users, "Élèves"),
                            (Page::Notes, Icon::Grades, "Carnet de notes"),
                            (Page::Plan, Icon::Seating, "Plan de classe"),
                        ][..],
                    ),
                    (
                        "En classe",
                        &[
                            (Page::Roulette, Icon::Wheel, "Roulette"),
                            (Page::Minuteur, Icon::Timer, "Minuteur"),
                            (Page::Banque, Icon::Bank, "Banque"),
                            (Page::Qcm, Icon::Book, "QCM & rallye"),
                            (Page::Bibliotheque, Icon::Library, "Bibliothèque"),
                        ][..],
                    ),
                    (
                        "Suivi",
                        &follow_up[..],
                    ),
                ];
                // Tout doit tenir au-dessus de Paramètres, même sur l'écran
                // d'un portable (768 px) : titres et lignes se resserrent au
                // besoin. Le haut du bas de barre est mesuré à l'image précédente.
                let footer_id = egui::Id::new("sidebar_footer_top");
                let footer = ui
                    .ctx()
                    .data(|d| d.get_temp::<f32>(footer_id))
                    .unwrap_or(ui.max_rect().bottom() - 130.0);
                let free = footer - ui.cursor().top() - 4.0;
                let entries = sections.iter().map(|s| s.1.len()).sum::<usize>() as f32;
                let n = sections.len() as f32;
                let roomy = ui.spacing().interact_size.y;
                let (gap, title) = if free >= n * (14.0 + roomy + 4.0) + entries * 30.0 {
                    (14.0, roomy)
                } else {
                    let title = 18.0;
                    let gap = (free - n * (title + 4.0) - entries * 30.0) / n;
                    (gap.clamp(6.0, 14.0), title)
                };
                let row = ((free - n * (gap + title + 4.0)) / entries).clamp(24.0, 30.0);
                for (section, pages) in sections {
                    ui.add_space(gap);
                    ui.scope(|ui| {
                        ui.spacing_mut().interact_size.y = title;
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(section)
                                    .size(11.5)
                                    .family(theme::bold())
                                    .color(theme::muted(dark)),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    for &(page, icon, label) in pages {
                        let (rect, response) = Self::nav_row(ui, row);
                        if response.clicked() {
                            self.page = page;
                        }
                        rows.push((page, icon, label, rect, response));
                    }
                }
                let target = rows
                    .iter()
                    .find(|r| r.0 == self.page)
                    .map(|r| r.3)
                    .unwrap_or(rows[0].3);
                let ctx = ui.ctx().clone();
                let y = ctx.animate_value_with_time(
                    egui::Id::new("nav_pill"),
                    target.top(),
                    theme::motion(0.22),
                );
                let pill_rect =
                    egui::Rect::from_min_size(Pos2::new(target.left(), y), target.size());
                ui.painter().set(
                    pill,
                    egui::Shape::rect_filled(pill_rect, 7.0, theme::accent(dark)),
                );
                for (page, icon, label, rect, response) in &rows {
                    // Minuteur en marche : le temps restant reste visible partout.
                    let running;
                    let label = if *page == Page::Minuteur && self.timer.is_running() {
                        running = format!("Minuteur · {}", self.timer.clock());
                        running.as_str()
                    } else {
                        label
                    };
                    let overlap = 1.0 - ((rect.top() - y).abs() / rect.height()).min(1.0);
                    Self::paint_nav(ui, *rect, response, *icon, label, overlap);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION")))
                                .size(11.0)
                                .color(theme::muted(dark)),
                        );
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let half = (ui.available_width() - 6.0) / 2.0;
                        for (icon, label, tip, redo) in [
                            (Icon::Undo, "Annuler", "Annuler · Ctrl+Z", false),
                            (Icon::Redo, "Rétablir", "Rétablir · Ctrl+Y", true),
                        ] {
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::new(half, 30.0), egui::Sense::click());
                            let hover = ui.ctx().animate_bool_with_time(
                                response.id.with("hover"),
                                response.hovered(),
                                theme::motion(0.12),
                            );
                            ui.painter().rect_filled(
                                rect,
                                7.0,
                                theme::mix(
                                    theme::control_fill(dark),
                                    theme::hover_fill(dark),
                                    hover,
                                )
                                .gamma_multiply(if dark {
                                    1.0
                                } else {
                                    0.9
                                }),
                            );
                            let color = theme::nav_text(dark);
                            icons::paint(
                                ui.painter(),
                                egui::Rect::from_center_size(
                                    Pos2::new(rect.left() + 17.0, rect.center().y),
                                    Vec2::splat(14.0),
                                ),
                                icon,
                                color,
                            );
                            ui.painter().text(
                                Pos2::new(rect.left() + 30.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(13.0),
                                color,
                            );
                            if response.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if response.on_hover_text(tip).clicked() {
                                if redo {
                                    self.redo();
                                } else {
                                    self.undo();
                                }
                            }
                        }
                    });
                    ui.add_space(6.0);
                    let (rect, response) = Self::nav_row(ui, 30.0);
                    if response.clicked() {
                        self.settings_open = !self.settings_open;
                    }
                    let open = ui.ctx().animate_bool_with_time(
                        egui::Id::new("settings_open"),
                        self.settings_open,
                        theme::motion(0.16),
                    );
                    if open > 0.0 {
                        ui.painter().rect_filled(
                            rect,
                            7.0,
                            theme::accent(dark).gamma_multiply(open),
                        );
                    }
                    Self::paint_nav(ui, rect, &response, Icon::Settings, "Paramètres", open);
                    ui.add_space(6.0);
                    ui.separator();
                    let top = ui.min_rect().top();
                    if (top - footer).abs() > 0.5 {
                        // Fenêtre redimensionnée : le menu se replace aussitôt.
                        ui.ctx().data_mut(|d| d.insert_temp(footer_id, top));
                        ui.ctx().request_repaint();
                    }
                });
            });
    }

    /// Sélecteur de classe façon « carte » : nom, effectif, et menu des actions de classe.
    fn class_switcher(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        if self.data.classes.is_empty() {
            if Self::primary(ui, "Créer une classe") {
                self.new_class_name.clear();
                self.class_icon = "📘".into();
                self.new_class_dialog = true;
            }
            return;
        }
        let (name, count) = self
            .current()
            .map(|c| (format!("{}  {}", c.icon, c.name), c.students.len()))
            .unwrap_or_default();
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), egui::Sense::click());
        ui.painter().rect(
            rect,
            10.0,
            if response.hovered() {
                theme::hover_fill(dark)
            } else {
                theme::subtle_fill(dark)
            },
            Stroke::new(1.0, theme::border(dark)),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 12.0, rect.top() + 17.0),
            egui::Align2::LEFT_CENTER,
            name,
            theme::bold_font(14.0),
            theme::text(dark),
        );
        ui.painter().text(
            Pos2::new(rect.left() + 12.0, rect.top() + 36.0),
            egui::Align2::LEFT_CENTER,
            format!("{count} élève{}", if count > 1 { "s" } else { "" }),
            FontId::proportional(12.0),
            theme::muted(dark),
        );
        icons::paint(
            ui.painter(),
            egui::Rect::from_center_size(
                Pos2::new(rect.right() - 18.0, rect.center().y),
                Vec2::splat(16.0),
            ),
            Icon::ChevronDown,
            theme::muted(dark),
        );
        let mut chosen = None;
        egui::Popup::menu(&response).width(rect.width()).show(|ui| {
            for (index, class) in self.data.classes.iter().enumerate() {
                if ui
                    .selectable_label(
                        index == self.data.active_class,
                        format!("{}  {}", class.icon, class.name),
                    )
                    .clicked()
                {
                    chosen = Some(index);
                }
            }
            ui.separator();
            if ui.button("Nouvelle classe…").clicked() {
                self.new_class_name.clear();
                self.class_icon = "📘".into();
                self.new_class_dialog = true;
            }
            if ui.button("Gérer les classes…").clicked() {
                self.class_manager_open = true;
                self.class_edit_index = None;
                self.class_delete_pending = None;
            }
        });
        if let Some(active) = chosen.filter(|index| *index != self.data.active_class) {
            if self.server.is_some() {
                self.toast("Fermez d’abord la session QCM réseau avant de changer de classe.");
            } else {
                self.push_undo_snapshot();
                self.data.active_class = active;
                self.class_changed();
                self.page = Page::Accueil;
                save(&self.data);
            }
        }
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
        self.tick_timer(&ctx);
        theme::apply(&ctx, self.dark_theme);
        // egui clears unpainted panel gaps with the renderer's black clear color.
        // Paint the whole client area first so stale panel geometry cannot leave a black strip.
        let client_rect = ctx.content_rect();
        let background = if self.dark_theme {
            theme::canvas(true)
        } else {
            theme::canvas(self.dark_theme)
        };
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            client_rect,
            CornerRadius::ZERO,
            background,
        );
        if !(self.timer.projection && self.page == Page::Minuteur) {
            self.sidebar(root_ui);
        }
        if self.settings_open {
            self.settings_window(&ctx);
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
                            let mut chosen_icon = icon.clone();
                            egui::ComboBox::from_id_salt(("class_icon", index))
                                .width(44.0)
                                .selected_text(&chosen_icon)
                                .show_ui(ui, |ui| {
                                    for option in ["📘", "📚", "🎨", "🌍", "📐", "🔬", "🎵", "⭐", "⚽", "💻"] {
                                        ui.selectable_value(&mut chosen_icon, option.into(), option);
                                    }
                                });
                            if chosen_icon != icon {
                                if let Some(class) = self.data.classes.get_mut(index) { class.icon = chosen_icon; }
                                save(&self.data);
                            }
                            ui.label(&name);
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
                                if ui.button("✏ Renommer").clicked() {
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
                                        self.class_changed();
                                        self.page = Page::Accueil;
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
                                    ["📘", "📚", "🎨", "🌍", "📐", "🔬", "🎵", "⭐", "⚽", "💻"]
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
                                        .family(theme::bold())
                                        .color(Color32::WHITE),
                                )
                                .fill(theme::accent(self.dark_theme))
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
                                self.class_changed();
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
        self.update_music();
        if self.page != self.shown_page {
            self.shown_page = self.page;
            self.page_since = std::time::Instant::now();
        }
        // Changement de page : la nouvelle apparaît en fondu en remontant un peu.
        let appear = widgets::progress(&ctx, self.page_since, 0.32);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::canvas(self.dark_theme))
                    .inner_margin(egui::Margin::symmetric(32, 28)),
            )
            .show(root_ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("page", self.page as u8))
                    .show(ui, |ui| {
                        ui.multiply_opacity(appear);
                        ui.add_space((1.0 - appear) * 14.0);
                        match self.page {
                            Page::Accueil => self.home(ui),
                            Page::Eleves => self.students_page(ui),
                            Page::Notes => self.grades_page(ui),
                            Page::Plan => self.seating_page(ui),
                            Page::Roulette => self.wheel_page(ui),
                            Page::Qcm => self.quiz_page(ui),
                            Page::Bibliotheque => self.library_page(ui),
                            Page::Banque => self.bank_page(ui),
                            Page::Minuteur => self.timer_page(ui),
                            Page::Evaluations => self.national_page(ui),
                            Page::Fluence => self.fluency_page(ui),
                            Page::Diagnostic => self.diagnostic_page(ui),
                            Page::Reunion => self.meeting_page(ui),
                        }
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
                self.show_toast(&ctx, &message);
            }
        }
    }
}

impl eframe::App for ClasseFacileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui, _frame);
    }
}

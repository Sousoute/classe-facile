use super::*;

impl ClasseFacileApp {
    pub(crate) fn home(&mut self, ui: &mut egui::Ui) {
        let Some(class) = self.current() else {
            Self::heading(
                ui,
                "Bienvenue dans Classe Facile",
                "Votre espace de classe, simple et privé.",
            );
            ui.add_space(24.0);
            Self::card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Commençons par créer votre classe")
                            .size(20.0)
                            .family(theme::bold())
                            .color(theme::text(ui.visuals().dark_mode)),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Ajoutez vos élèves, gérez les notes et dessinez votre plan de classe.",
                        )
                        .color(theme::muted(ui.visuals().dark_mode)),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.label("Nom de la classe");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_class_name)
                                .hint_text("Ex. 6e A")
                                .desired_width(220.0),
                        );
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Créer ma classe  →")
                                        .family(theme::bold())
                                        .color(Color32::WHITE),
                                )
                                .fill(theme::accent(ui.visuals().dark_mode))
                                .corner_radius(10),
                            )
                            .clicked()
                        {
                            let name = self.new_class_name.trim().to_owned();
                            if !name.is_empty() {
                                self.push_undo_snapshot();
                                self.data.classes.push(Classroom::new(name));
                                self.data.active_class = self.data.classes.len() - 1;
                                self.class_changed();
                                save(&self.data);
                                self.toast("Votre classe est prête !");
                            }
                        }
                    });
                });
            });
            ui.add_space(14.0);
            Self::card(ui, |ui| self.welcome_import(ui));
            return;
        };
        let name = class.name.clone();
        let today = crate::library::today();
        let todos = crate::today::todos(&self.data, class, &today);
        let ids: Vec<u64> = class.students.iter().map(|s| s.id).collect();
        let lent = self
            .data
            .library
            .loans
            .iter()
            .filter(|l| l.is_open() && ids.contains(&l.student_id))
            .count();
        // Médiane de fluence du dernier trimestre où la classe a lu.
        let fluency = crate::bulletin::PERIODS.iter().rev().find_map(|p| {
            let values: Vec<u32> = class
                .students
                .iter()
                .filter_map(|s| crate::fluency::find(&s.fluency, p).map(|r| r.wcpm()))
                .collect();
            crate::fluency::median(values).map(|m| (crate::meeting::short_period(p), m))
        });
        let sixth = class.school_year() == Some(6);
        let dark = ui.visuals().dark_mode;
        let mut go = None;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let date = crate::library::long_date(&today);
                let mut date_chars = date.chars();
                let date = date_chars
                    .next()
                    .map(|c| c.to_uppercase().collect::<String>() + date_chars.as_str())
                    .unwrap_or_default();
                ui.label(RichText::new(date).size(13.0).color(theme::muted(dark)));
                ui.label(
                    RichText::new(format!("{name} — aujourd’hui"))
                        .size(26.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Minuteur").clicked() {
                    go = Some(Page::Minuteur);
                }
                if ui.button("Roulette").clicked() {
                    go = Some(Page::Roulette);
                }
            });
        });
        ui.add_space(20.0);

        let gap = 20.0;
        let total = ui.available_width();
        let side = ((total - gap) / 3.0).clamp(240.0, 340.0);
        let main = total - gap - side;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(main, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(main);
                    Self::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let title = match todos.len() {
                            0 => "Rien n’attend aujourd’hui".to_owned(),
                            1 => "1 chose attend".to_owned(),
                            n => format!("{n} choses attendent"),
                        };
                        ui.label(
                            RichText::new(title)
                                .size(15.0)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        if todos.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "Notes saisies, copies corrigées, livres rendus : tout est à jour.",
                                )
                                .color(theme::muted(dark)),
                            );
                        }
                        for (i, todo) in todos.iter().enumerate() {
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);
                            if Self::todo_row(ui, todo, i == 0) {
                                go = Some(match todo.target {
                                    crate::today::Target::Grades => Page::Notes,
                                    crate::today::Target::Library => Page::Bibliotheque,
                                    crate::today::Target::Diagnostic => Page::Diagnostic,
                                    crate::today::Target::Fluency => Page::Fluence,
                                    crate::today::Target::Meeting => Page::Reunion,
                                });
                            }
                        }
                    });
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(side, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(side);
                    ui.spacing_mut().item_spacing.y = 16.0;
                    self.home_portal(ui);
                    if let Some((period, median)) = &fluency {
                        Self::card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.label(
                                RichText::new("Fluence de la classe")
                                    .size(15.0)
                                    .family(theme::bold())
                                    .color(theme::text(dark)),
                            );
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(median.to_string())
                                        .size(28.0)
                                        .family(theme::bold())
                                        .color(theme::text(dark)),
                                );
                                ui.label(
                                    RichText::new(format!("mots/min, médiane {period}"))
                                        .size(13.0)
                                        .color(theme::muted(dark)),
                                );
                            });
                            if sixth {
                                let goal = crate::fluency::END_OF_SIXTH as f32;
                                let scale = 150.0;
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 16.0),
                                    egui::Sense::hover(),
                                );
                                let track = egui::Rect::from_min_size(
                                    Pos2::new(rect.left(), rect.center().y - 4.0),
                                    Vec2::new(rect.width(), 8.0),
                                );
                                let painter = ui.painter();
                                painter.rect_filled(track, 4.0, theme::track(dark));
                                let filled = track.width() * (*median as f32 / scale).min(1.0);
                                painter.rect_filled(
                                    egui::Rect::from_min_size(track.min, Vec2::new(filled, 8.0)),
                                    4.0,
                                    theme::accent(dark),
                                );
                                let x = track.left() + track.width() * goal / scale;
                                painter.line_segment(
                                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                                    Stroke::new(2.0, theme::text(dark)),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "Repère de fin de 6e : {}",
                                        crate::fluency::END_OF_SIXTH
                                    ))
                                    .size(13.0)
                                    .color(theme::muted(dark)),
                                );
                            }
                        });
                    }
                    if lent > 0 {
                        Self::card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new("Bibliothèque")
                                            .size(15.0)
                                            .family(theme::bold())
                                            .color(theme::text(dark)),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{lent} livre{} prêté{}",
                                            if lent > 1 { "s" } else { "" },
                                            if lent > 1 { "s" } else { "" }
                                        ))
                                        .size(13.0)
                                        .color(theme::muted(dark)),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if Self::quiet_button(ui, "Voir") {
                                            go = Some(Page::Bibliotheque);
                                        }
                                    },
                                );
                            });
                        });
                    }
                },
            );
        });
        if let Some(page) = go {
            self.page = page;
        }
    }

    /// Bouton discret : texte d'accent, sans fond ni filet.
    pub(crate) fn quiet_button(ui: &mut egui::Ui, text: &str) -> bool {
        let dark = ui.visuals().dark_mode;
        ui.add(
            egui::Button::new(
                RichText::new(text)
                    .family(theme::bold())
                    .color(theme::accent_text(dark)),
            )
            .frame(false),
        )
        .clicked()
    }

    /// Une tâche : pastille, titre, détail, et son bouton à droite (le
    /// premier de la liste est l'action principale de l'écran).
    fn todo_row(ui: &mut egui::Ui, todo: &crate::today::Todo, primary: bool) -> bool {
        let dark = ui.visuals().dark_mode;
        let mut clicked = false;
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 36.0), egui::Sense::hover());
            ui.painter().circle_filled(
                dot.center(),
                4.0,
                if todo.urgent {
                    theme::urgent(dark)
                } else {
                    theme::muted(dark).gamma_multiply(0.6)
                },
            );
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                clicked = if primary {
                    Self::accent_button(ui, todo.action)
                } else {
                    ui.button(todo.action).clicked()
                };
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(&todo.title)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&todo.detail)
                                .size(13.0)
                                .color(theme::muted(dark)),
                        )
                        .truncate(),
                    );
                });
            });
        });
        clicked
    }

    /// Carte du portail élèves : ouvert ou fermé, et le bouton qui bascule.
    fn home_portal(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let address = self.portal_address();
        let mut toggle = false;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(
                RichText::new("Portail élèves")
                    .size(15.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    dot.center(),
                    4.0,
                    if address.is_some() {
                        theme::accent(dark)
                    } else {
                        theme::muted(dark).gamma_multiply(0.6)
                    },
                );
                ui.label(
                    RichText::new(match &address {
                        Some(a) => format!("Ouvert · {}", a.trim_start_matches("http://")),
                        None => "Fermé".to_owned(),
                    })
                    .color(theme::muted(dark)),
                );
            });
            let label = if address.is_some() {
                "Fermer le portail"
            } else {
                "Ouvrir le portail"
            };
            toggle = ui
                .add_sized([ui.available_width(), 34.0], egui::Button::new(label))
                .clicked();
            if let Some(error) = &self.portal_error {
                ui.label(
                    RichText::new(error)
                        .size(13.0)
                        .color(theme::warn_text(dark)),
                );
            }
        });
        if toggle {
            if self.portal.is_some() {
                self.stop_portal();
            } else {
                self.start_portal();
            }
        }
    }
}

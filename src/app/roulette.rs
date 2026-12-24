use super::*;

/// Durée d'un tirage : assez longue pour le suspense, assez courte pour ne pas lasser.
const SPIN_SECONDS: f32 = 5.0;

impl ClasseFacileApp {
    fn start_spin(&mut self, ids: &[u64]) {
        if ids.is_empty() || self.wheel_spin.is_some() {
            return;
        }
        let mut random = [0u8; 8];
        if getrandom::fill(&mut random).is_err() {
            return;
        }
        let start = self.wheel_angle.rem_euclid(std::f32::consts::TAU);
        let value = u64::from_ne_bytes(random);
        let selected_index = (value % ids.len() as u64) as usize;
        let slice = std::f32::consts::TAU / ids.len() as f32;
        // Arrêt à un endroit variable du quartier, jamais pile sur une frontière.
        let offset = 0.2 + 0.6 * ((value >> 40) % 1000) as f32 / 1000.0;
        let desired = (-(selected_index as f32 + offset) * slice).rem_euclid(std::f32::consts::TAU);
        let alignment = (desired - start).rem_euclid(std::f32::consts::TAU);
        let turns = 5.0 + (value.rotate_left(17) % 3) as f32;
        let travel = turns * std::f32::consts::TAU + alignment;
        self.wheel_spin = Some((
            std::time::Instant::now(),
            start,
            travel,
            ids[selected_index],
        ));
        self.wheel_winner_id = None;
    }

    pub(crate) fn wheel_page(&mut self, ui: &mut egui::Ui) {
        let class = self.current().cloned();
        let Some(class) = class else {
            Self::heading(
                ui,
                "Roulette des élèves",
                "Créez une classe pour tirer un élève au sort.",
            );
            return;
        };
        let dark = ui.visuals().dark_mode;
        let students = class
            .students
            .iter()
            .filter(|student| {
                // Le dernier tiré reste visible sur la roue jusqu'au tirage suivant.
                !class.wheel_excluded_ids.contains(&student.id)
                    || self.wheel_winner_id == Some(student.id)
            })
            .collect::<Vec<_>>();
        let ids = students
            .iter()
            .map(|s| s.id)
            .filter(|id| !class.wheel_excluded_ids.contains(id))
            .collect::<Vec<_>>();
        let drawn = class
            .wheel_excluded_ids
            .iter()
            .filter_map(|id| class.students.iter().find(|s| s.id == *id))
            .collect::<Vec<_>>();

        Self::heading(
            ui,
            "Roulette des élèves",
            &format!(
                "{} · {} élève{} en jeu sur {}",
                class.name,
                ids.len(),
                if ids.len() > 1 { "s" } else { "" },
                class.students.len()
            ),
        );
        ui.add_space(10.0);

        // Animation.
        let mut finished = None;
        if let Some((started, start, travel, selected_id)) = self.wheel_spin {
            let progress = (started.elapsed().as_secs_f32() / SPIN_SECONDS).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - progress).powi(4);
            self.wheel_angle = start + travel * eased;
            if progress >= 1.0 {
                finished = Some(selected_id);
                self.wheel_spin = None;
            } else {
                ui.ctx().request_repaint();
            }
        }

        let choices = students
            .iter()
            .map(|student| wheel::WheelChoice {
                id: student.id,
                label: format!("{} {}", student.first, student.last),
                initials: format!(
                    "{}{}",
                    student.first.chars().next().unwrap_or(' '),
                    student.last.chars().next().unwrap_or(' ')
                )
                .trim()
                .to_uppercase(),
                photo: student
                    .photo
                    .as_deref()
                    .and_then(|path| self.load_photo_texture(ui.ctx(), path)),
            })
            .collect::<Vec<_>>();

        let space_pressed =
            ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input();
        let available = ui.available_size();
        let wide = available.x >= 860.0;
        let panel_width = if wide { 300.0 } else { available.x };
        let side = if wide {
            (available.x - panel_width - 24.0).min(available.y - 8.0)
        } else {
            available.x.min(available.y * 0.75)
        }
        .clamp(260.0, 760.0);

        let mut spin_requested = space_pressed;
        let mut restore = None;
        let mut reset = false;
        let layout = if wide {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Center)
        };
        ui.with_layout(layout, |ui| {
            let wheel_response = wheel::draw(
                ui,
                &choices,
                self.wheel_angle,
                if self.wheel_spin.is_none() { self.wheel_winner_id } else { None },
                side,
            );
            if wheel_response.clicked() {
                spin_requested = true;
            }
            if wide {
                ui.add_space(24.0);
            }
            ui.allocate_ui_with_layout(
                Vec2::new(panel_width, side),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(panel_width);
                    let spinning = self.wheel_spin.is_some();
                    let label = if spinning { "La roue tourne…" } else { "Lancer la roulette" };
                    let button = egui::Button::new(
                        RichText::new(label)
                            .family(theme::bold())
                            .size(17.0)
                            .color(theme::on_accent(dark)),
                    )
                    .fill(theme::accent(dark))
                    .corner_radius(10)
                    .min_size(Vec2::new(panel_width, 46.0));
                    ui.vertical_centered_justified(|ui| {
                        if ui.add_enabled(!ids.is_empty() && !spinning, button).clicked() {
                            spin_requested = true;
                        }
                    });
                    ui.label(
                        RichText::new("Ou cliquez sur la roue, ou appuyez sur Espace.")
                            .size(12.5)
                            .color(theme::muted(dark)),
                    );
                    ui.add_space(14.0);

                    let winner = self
                        .wheel_winner_id
                        .filter(|_| !spinning)
                        .and_then(|id| class.students.iter().find(|s| s.id == id));
                    Self::card(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match winner {
                            Some(student) => {
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("C’est au tour de")
                                            .size(13.0)
                                            .color(theme::muted(dark)),
                                    );
                                    ui.add_space(6.0);
                                    if student.photo.is_some() {
                                        self.show_photo(ui, student.photo.as_deref(), 110.0);
                                        ui.add_space(6.0);
                                    }
                                    ui.label(
                                        RichText::new(&student.first)
                                            .family(theme::bold())
                                            .size(28.0)
                                            .color(theme::text(dark)),
                                    );
                                    ui.label(
                                        RichText::new(&student.last)
                                            .size(16.0)
                                            .color(theme::muted(dark)),
                                    );
                                });
                            }
                            None => {
                                ui.label(
                                    RichText::new(if spinning {
                                        "Suspense…"
                                    } else if ids.is_empty() {
                                        "Tout le monde est passé."
                                    } else {
                                        "Personne n’a encore été tiré."
                                    })
                                    .size(15.0)
                                    .color(theme::muted(dark)),
                                );
                            }
                        }
                    });

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Déjà passés ({})", drawn.len()))
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !drawn.is_empty() && !spinning,
                                    egui::Button::new("Tout remettre"),
                                )
                                .clicked()
                            {
                                reset = true;
                            }
                        });
                    });
                    ui.label(
                        RichText::new(
                            "Un élève tiré sort de la roue : chacun passe une fois avant que l’on recommence.",
                        )
                        .size(12.5)
                        .color(theme::muted(dark)),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("wheel_drawn")
                        .max_height((side - 300.0).max(120.0))
                        .show(ui, |ui| {
                            for student in drawn.iter().rev() {
                                ui.horizontal(|ui| {
                                    ui.label(format!("{} {}", student.first, student.last));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add_enabled(!spinning, egui::Button::new("Remettre").small())
                                                .on_hover_text("Remettre cet élève dans la roue")
                                                .clicked()
                                            {
                                                restore = Some(student.id);
                                            }
                                        },
                                    );
                                });
                            }
                        });
                },
            );
        });

        if spin_requested {
            self.start_spin(&ids);
            // Le gagnant est connu dès le départ : on prépare sa voix pendant que la roue
            // tourne, pour que le prénom tombe pile à l'arrêt.
            if let Some((_, _, _, id)) = self.wheel_spin
                && self.data.voice_enabled
                && let Some(student) = class.students.iter().find(|s| s.id == id)
            {
                self.voice
                    .prepare(&voice::spoken_name(&student.first, &student.spoken));
            }
        }
        if let Some(id) = restore {
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                class.wheel_excluded_ids.retain(|x| *x != id);
            }
            if self.wheel_winner_id == Some(id) {
                self.wheel_winner_id = None;
            }
            save(&self.data);
        }
        if reset {
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                class.wheel_excluded_ids.clear();
            }
            self.wheel_elapsed_ids.clear();
            self.wheel_winner_id = None;
            save(&self.data);
        }
        if let Some(id) = finished {
            let winner = class.students.iter().find(|student| student.id == id);
            let winner_name = winner
                .map(|student| format!("{} {}", student.first, student.last))
                .unwrap_or_else(|| "Élève".into());
            if let Some(student) = winner
                && self.data.voice_enabled
            {
                self.voice
                    .say(&voice::spoken_name(&student.first, &student.spoken));
            }
            // Le gagnant sort du tirage tout de suite, mais reste affiché sur la roue
            // jusqu'au tirage suivant.
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                class.wheel_excluded_ids.push(id);
            }
            save(&self.data);
            self.wheel_winner_id = Some(id);
            self.wheel_elapsed_ids.push(id);
            self.toast(format!("La roulette a choisi {winner_name} !"));
        }
    }
}

impl ClasseFacileApp {
    /// Section « Voix » de la fenêtre Paramètres.
    pub(crate) fn voice_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Voix").family(theme::bold()));
        if !self.voice.available() {
            ui.label(
                RichText::new(
                    "La voix est livrée avec l’AppImage ; elle n’est pas disponible dans cette version.",
                )
                .color(theme::muted(ui.visuals().dark_mode)),
            );
            return;
        }
        let mut changed = ui
            .checkbox(
                &mut self.data.voice_enabled,
                "Message d’accueil et prénom annoncé par la roulette",
            )
            .changed();
        ui.add_enabled_ui(self.data.voice_enabled, |ui| {
            ui.label("Message d’accueil à l’ouverture");
            ui.horizontal(|ui| {
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.data.welcome_text)
                            .margin(widgets::FIELD)
                            .hint_text("Bienvenue, Madame Dupont")
                            .desired_width(260.0),
                    )
                    .changed();
                if ui.button("Écouter").clicked() {
                    self.voice
                        .say(&voice::welcome_with_pause(&self.data.welcome_text));
                }
            });
            ui.label(
                RichText::new(
                    "La voix est synthétisée sur cet ordinateur : aucun nom ne part sur Internet.",
                )
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
            );
        });
        if changed {
            save(&self.data);
        }
    }
}

//! Haut de l'écran : titre et état du portail, chiffres de la classe, carte
//! de la session en réseau ; colonne « Dernières réponses ».

use super::*;
use crate::app::portal_ui::score_color_text;

impl ClasseFacileApp {
    pub(super) fn rallye_header(&mut self, ui: &mut egui::Ui, view: &View) {
        let (class_name, quizzes) = (&view.class_name, &view.quizzes);
        let dark = self.dark_theme;
        let french = self.data.french;
        let open = quizzes.iter().filter(|q| q.portal).count();
        let total = quizzes.len();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                Self::heading(
                    ui,
                    if french { "Rallye lecture" } else { "QCM" },
                    &format!(
                        "{class_name} · {total} {}{} · {open} ouvert{} · une tentative par élève",
                        if french { "livre" } else { "questionnaire" },
                        if total > 1 { "s" } else { "" },
                        if open > 1 { "s" } else { "" },
                    ),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+  Nouveau QCM")
                                .family(theme::bold())
                                .color(theme::on_accent(dark)),
                        )
                        .fill(theme::accent(dark))
                        .corner_radius(10)
                        .min_size(Vec2::new(0.0, 40.0)),
                    )
                    .clicked()
                {
                    self.begin_new_quiz();
                }
                if ui
                    .add(
                        egui::Button::new("Codes élèves")
                            .selected(self.portal_codes_open)
                            .min_size(Vec2::new(0.0, 40.0)),
                    )
                    .clicked()
                {
                    self.portal_codes_open = !self.portal_codes_open;
                }
                let (fill, color, label) = match self.portal_address() {
                    Some(address) => (
                        theme::selected_fill(dark),
                        theme::accent_text(dark),
                        format!("Portail ouvert · {}", address.trim_start_matches("http://")),
                    ),
                    None => (
                        theme::subtle_fill(dark),
                        theme::muted(dark),
                        "Portail fermé".to_owned(),
                    ),
                };
                egui::Frame::new()
                    .fill(fill)
                    .corner_radius(CornerRadius::same(20))
                    .inner_margin(egui::Margin::symmetric(14, 1))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            // Mise en page de droite à gauche : le texte d’abord, la pastille ensuite.
                            ui.label(RichText::new(label).family(theme::bold()).color(color));
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, color);
                        });
                    });
            });
        });
    }

    pub(super) fn rallye_kpis(&mut self, ui: &mut egui::Ui, view: &View) {
        let dark = self.dark_theme;
        let french = self.data.french;
        let (quizzes, students) = (&view.quizzes, &view.students);
        let stats = rallye::class_stats(quizzes, students);
        let (average, idle) = (stats.average, &stats.idle);
        let open = quizzes.iter().filter(|q| q.portal).count();
        let kpi = |ui: &mut egui::Ui, label: &str, value: String, suffix: &str, warn: bool| {
            // Toutes les tuiles se ressemblent ; seul le chiffre qui alerte
            // prend la couleur d'urgence.
            let (fill, stroke, label_color) = (
                theme::card_fill(dark),
                theme::border(dark),
                theme::muted(dark),
            );
            let value_color = if warn {
                theme::urgent(dark)
            } else {
                theme::text(dark)
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0, stroke))
                .shadow(theme::card_shadow(dark))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(18, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(label).size(13.0).color(label_color));
                    let width = ui.available_width();
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 34.0),
                        egui::Layout::left_to_right(egui::Align::Max),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                RichText::new(value)
                                    .size(26.0)
                                    .family(theme::bold())
                                    .color(value_color),
                            );
                            ui.label(RichText::new(suffix).size(15.0).color(label_color));
                        },
                    );
                })
                .response
        };
        ui.columns(4, |cols| {
            kpi(
                &mut cols[0],
                if french {
                    "Livres ouverts"
                } else {
                    "QCM ouverts"
                },
                open.to_string(),
                &format!("/ {}", quizzes.len()),
                false,
            );
            kpi(
                &mut cols[1],
                "Réponses reçues",
                stats.answers.to_string(),
                "",
                false,
            );
            kpi(
                &mut cols[2],
                "Moyenne de la classe",
                average.map(format_decimal).unwrap_or_else(|| "—".into()),
                if average.is_some() { "/ 20" } else { "" },
                false,
            );
            let response = kpi(
                &mut cols[3],
                if french {
                    "Aucun livre lu"
                } else {
                    "Aucune réponse"
                },
                idle.len().to_string(),
                if idle.len() > 1 {
                    "élèves"
                } else {
                    "élève"
                },
                !idle.is_empty() && !students.is_empty(),
            );
            if !idle.is_empty() {
                response.on_hover_text(idle.join("\n"));
            }
        });
    }

    pub(super) fn live_session_card(&mut self, ui: &mut egui::Ui, quizzes: &[Quiz]) {
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("QCM en réseau — démarrage rapide")
                    .family(theme::bold())
                    .color(theme::text(ui.visuals().dark_mode)),
            );
            ui.label(RichText::new("1. Cliquez sur « Nouveau QCM ».  2. Ajoutez vos questions et enregistrez.  3. Démarrez le QCM en réseau et communiquez l’adresse et le code aux élèves.").size(12.0).color(theme::muted(ui.visuals().dark_mode)));
            let active = self.server.is_some();
            if !self.server_error.as_deref().unwrap_or("").is_empty() {
                ui.colored_label(
                    Color32::from_rgb(190, 67, 67),
                    self.server_error.as_deref().unwrap_or(""),
                );
            }
            if active {
                if let Some(started) = self.session_started {
                    if let Some(seconds) = quizzes
                        .iter()
                        .flat_map(|q| &q.sessions)
                        .find(|s| s.code == self.quiz_session_code)
                        .and_then(|_| {
                            quizzes.iter().find(|q| {
                                q.sessions
                                    .iter()
                                    .any(|s| s.code == self.quiz_session_code && s.active)
                            })
                        })
                        .map(|q| q.timer_seconds)
                        .filter(|n| *n > 0)
                    {
                        let elapsed = started.elapsed().as_secs() as u32;
                        let left = seconds.saturating_sub(elapsed);
                        ui.label(
                            RichText::new(format!(
                                "Temps restant : {:02}:{:02}",
                                left / 60,
                                left % 60
                            ))
                            .family(theme::bold())
                            .color(if left < 30 {
                                Color32::from_rgb(200, 50, 50)
                            } else {
                                theme::accent(ui.visuals().dark_mode)
                            }),
                        );
                        if left == 0 {
                            if let Some(index) = quizzes.iter().position(|q| {
                                q.sessions
                                    .iter()
                                    .any(|s| s.code == self.quiz_session_code && s.active)
                            }) {
                                let code = self.quiz_session_code.clone();
                                self.stop_quiz_session(index, &code);
                                self.toast("Temps écoulé, la session est terminée.");
                            }
                        }
                    }
                }
            }
            ui.label(
                RichText::new(if active {
                    "● Le serveur élève est actif"
                } else {
                    "○ Aucune session en cours"
                })
                .family(theme::bold())
                .color(if active {
                    GREEN
                } else {
                    theme::muted(ui.visuals().dark_mode)
                }),
            );
            if self.server.is_some() {
                if let Some(results) = self
                    .current()
                    .and_then(|c| {
                        c.quizzes
                            .iter()
                            .find(|q| q.sessions.iter().any(|s| s.code == self.quiz_session_code))
                    })
                    .and_then(|q| q.sessions.iter().find(|s| s.code == self.quiz_session_code))
                {
                    ui.label(format!(
                        "Réponses reçues : {} / {}",
                        results.results.len(),
                        self.current().map(|c| c.students.len()).unwrap_or(0)
                    ));
                }
            }
            if let Some(address) = &self.server_address {
                ui.label(
                    RichText::new(format!("Adresse élève : {address}"))
                        .family(theme::bold())
                        .color(theme::accent(ui.visuals().dark_mode)),
                );
                ui.label(
                    RichText::new(format!("Code à communiquer : {}", self.quiz_session_code))
                        .size(18.0)
                        .family(theme::bold())
                        .color(theme::accent(ui.visuals().dark_mode)),
                );
                if self.qr_texture.is_none() {
                    self.qr_texture = draw_qr(ui.ctx(), address);
                }
                if let Some(qr) = &self.qr_texture {
                    ui.add(egui::Image::new(qr).fit_to_exact_size(Vec2::splat(148.0)));
                }
            }
            if !self.lan_ip.starts_with("127.") {
                ui.label(
                    RichText::new(format!("Adresse réseau de ce poste : {}", self.lan_ip))
                        .size(11.0)
                        .color(theme::muted(ui.visuals().dark_mode)),
                );
            }
        });
    }

    pub(super) fn recent_answers(&self, ui: &mut egui::Ui, view: &View) {
        let dark = self.dark_theme;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Dernières réponses")
                    .size(15.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            let recent = rallye::recent(&view.quizzes, &view.students, 8);
            if recent.is_empty() {
                ui.label(
                    RichText::new(
                        "Les réponses apparaîtront ici dès qu’un élève aura rendu un QCM.",
                    )
                    .size(13.0)
                    .color(theme::muted(dark)),
                );
            }
            for (quiz, attempt, name) in recent {
                ui.horizontal(|ui| {
                    let width = ui.available_width() - 60.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 38.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(name)
                                        .size(13.5)
                                        .family(theme::bold())
                                        .color(theme::text(dark)),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} · {}",
                                        quiz.title,
                                        ago(attempt.submitted_at)
                                    ))
                                    .size(12.0)
                                    .color(theme::muted(dark)),
                                )
                                .truncate(),
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}/{}", attempt.score, attempt.total))
                                .family(theme::bold())
                                .color(score_color_text(attempt.score, attempt.total)),
                        );
                    });
                });
            }
        });
    }
}

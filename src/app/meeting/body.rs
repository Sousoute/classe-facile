//! Corps de la fiche : araignée, tableau des moyennes, carnet, banque.
use super::*;
use crate::meeting::{MyPeriod, Trend};

impl ClasseFacileApp {
    pub(super) fn meeting_body(
        &mut self,
        ui: &mut egui::Ui,
        student_id: u64,
        bulletins: &[Bulletin],
        comment: &str,
    ) {
        let dark = ui.visuals().dark_mode;
        let axes = crate::bulletin::subject_names(bulletins);
        let value = crate::meeting::subject_value;
        let mut series = Vec::new();
        let mut last_shown = None;
        for (i, period) in PERIODS.iter().enumerate() {
            if let Some(b) = crate::bulletin::find(bulletins, period)
                && self.meeting.shown[i]
            {
                series.push(Series {
                    label: short_period(period),
                    color: SERIES[i],
                    values: axes.iter().map(|a| value(b, a, false)).collect(),
                    dashed: false,
                });
                last_shown = Some(b);
            }
        }
        if self.meeting.class
            && let Some(b) = last_shown
        {
            series.insert(
                0,
                Series {
                    label: format!("Classe ({})", short_period(&b.period)),
                    color: CLASS,
                    values: axes.iter().map(|a| value(b, a, true)).collect(),
                    dashed: true,
                },
            );
        }

        let wide = ui.available_width() >= 840.0;
        let chart = if wide {
            (ui.available_width() * 0.5).min(560.0)
        } else {
            ui.available_width().min(560.0)
        };
        let layout = |ui: &mut egui::Ui, this: &mut Self| {
            Self::card(ui, |ui| {
                ui.set_width(chart - 40.0);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i, period) in PERIODS.iter().enumerate() {
                            if crate::bulletin::find(bulletins, period).is_none() {
                                continue;
                            }
                            let on = this.meeting.shown[i];
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(*period)
                                            .color(if on { Color32::WHITE } else { SERIES[i] })
                                            .family(theme::bold()),
                                    )
                                    .fill(if on {
                                        SERIES[i]
                                    } else {
                                        theme::card_fill(dark)
                                    })
                                    .stroke(Stroke::new(1.5, SERIES[i]))
                                    .corner_radius(14),
                                )
                                .clicked()
                            {
                                this.meeting.shown[i] = !on;
                            }
                        }
                        toggle(ui, &mut this.meeting.class, "Moyenne de la classe");
                    });
                    ui.add_space(6.0);
                    if axes.len() < 3 {
                        ui.label(
                            RichText::new(
                                "Il faut au moins 3 matières pour dessiner le graphique : \
                             corrigez les moyennes ci-contre.",
                            )
                            .color(theme::muted(dark)),
                        );
                    } else {
                        paint_radar(ui, chart - 40.0, &axes, &series);
                    }
                    this.meeting_fluency(ui, student_id);
                    this.meeting_diagnostic(ui, student_id);
                    this.meeting_synthesis(ui, student_id, bulletins);
                });
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                layout(ui, self);
                ui.add_space(12.0);
                ui.vertical(|ui| self.meeting_table(ui, student_id, bulletins, &axes, comment));
            });
        } else {
            layout(ui, self);
            ui.add_space(12.0);
            self.meeting_table(ui, student_id, bulletins, &axes, comment);
        }
    }

    pub(super) fn meeting_table(
        &mut self,
        ui: &mut egui::Ui,
        student_id: u64,
        bulletins: &[Bulletin],
        axes: &[String],
        comment: &str,
    ) {
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let present = PERIODS
            .iter()
            .enumerate()
            .filter_map(|(i, p)| crate::bulletin::find(bulletins, p).map(|b| (i, b)))
            .collect::<Vec<_>>();
        let latest = present.last().map(|(_, b)| *b);
        let mut edit = None;
        let mut remove = None;
        Self::card(ui, |ui| {
            egui::Grid::new("meeting_table")
                .striped(true)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Matière").family(theme::bold()));
                    for (i, b) in &present {
                        ui.label(
                            RichText::new(short_period(&b.period))
                                .family(theme::bold())
                                .color(SERIES[*i]),
                        );
                    }
                    ui.label(RichText::new("Classe").family(theme::bold()).color(muted));
                    ui.label(RichText::new("Évolution").family(theme::bold()));
                    ui.end_row();
                    let row = |ui: &mut egui::Ui,
                               label: &str,
                               values: Vec<Option<f32>>,
                               class: Option<f32>,
                               bold: bool| {
                        let text = |s: String| {
                            let r = RichText::new(s);
                            if bold { r.family(theme::bold()) } else { r }
                        };
                        ui.label(text(label.to_owned()));
                        for v in &values {
                            ui.label(text(
                                v.map(crate::model::format_score)
                                    .unwrap_or_else(|| "—".into()),
                            ));
                        }
                        ui.label(
                            RichText::new(
                                class
                                    .map(crate::model::format_score)
                                    .unwrap_or_else(|| "—".into()),
                            )
                            .color(muted),
                        );
                        match crate::meeting::evolution(&values) {
                            Some((trend, text)) => {
                                let color = match trend {
                                    Trend::Up => GREEN,
                                    Trend::Down => Color32::from_rgb(200, 60, 50),
                                    Trend::Same | Trend::About => muted,
                                };
                                ui.label(RichText::new(text).color(color));
                            }
                            None => {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    };
                    for axis in axes {
                        let values = present
                            .iter()
                            .map(|(_, b)| crate::meeting::subject_value(b, axis, false))
                            .collect();
                        let class =
                            latest.and_then(|b| crate::meeting::subject_value(b, axis, true));
                        row(ui, axis, values, class, false);
                    }
                    row(
                        ui,
                        "Moyenne générale",
                        present.iter().map(|(_, b)| b.general).collect(),
                        latest.and_then(|b| b.class_general),
                        true,
                    );
                });
            ui.add_space(8.0);
            for (_, b) in &present {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&b.period).color(muted));
                    let exists = Path::new(&b.path).is_file();
                    if ui
                        .add_enabled(exists, egui::Button::new("PDF"))
                        .on_disabled_hover_text("Fichier introuvable sur cet ordinateur.")
                        .clicked()
                    {
                        crate::desktop::open_with_system(&b.path);
                    }
                    if ui
                        .button("Corriger")
                        .on_hover_text("Vérifier ce qui a été lu dans le PDF")
                        .clicked()
                    {
                        edit = Some(b.period.clone());
                    }
                    if ui.button("Retirer").clicked() {
                        remove = Some(b.period.clone());
                    }
                });
            }
        });
        if let Some(period) = edit {
            self.open_bulletin_editor(student_id, &period);
        }
        if let Some(period) = remove {
            self.push_undo_snapshot();
            if let Some(student) = self
                .current_mut()
                .and_then(|c| c.students.iter_mut().find(|s| s.id == student_id))
            {
                student.bulletins.retain(|b| b.period != period);
            }
            if self
                .meeting
                .draft
                .as_ref()
                .is_some_and(|d| d.period == period)
            {
                self.meeting.draft = None;
            }
            save(&self.data);
            self.toast(format!(
                "Bulletin du {period} retiré (Annuler pour le récupérer)."
            ));
        }
        if self.meeting.draft.is_some() {
            ui.add_space(10.0);
            self.bulletin_editor(ui);
        }

        // Ce que Classe Facile sait de l'élève dans votre matière.
        ui.add_space(10.0);
        let mine = self
            .current()
            .map(|class| crate::meeting::my_periods(class, student_id))
            .unwrap_or_default();
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Dans mon carnet de notes")
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            if mine.is_empty() {
                ui.label(RichText::new("Pas encore de notes.").color(muted));
            }
            egui::Grid::new("meeting_mine")
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for MyPeriod {
                        period,
                        own,
                        class,
                        count,
                    } in &mine
                    {
                        ui.label(period);
                        ui.label(
                            RichText::new(
                                own.map(|v| {
                                    format!(
                                        "{}/20",
                                        crate::model::format_score((v * 100.0).round() / 100.0)
                                    )
                                })
                                .unwrap_or_else(|| "—".into()),
                            )
                            .family(theme::bold()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "classe {} • {count} évaluation{}",
                                class
                                    .map(|v| crate::model::format_score(
                                        (v * 100.0).round() / 100.0
                                    ))
                                    .unwrap_or_else(|| "—".into()),
                                if *count > 1 { "s" } else { "" }
                            ))
                            .color(muted),
                        );
                        ui.end_row();
                    }
                });
            if !comment.trim().is_empty() {
                ui.add_space(6.0);
                let mut shown = self.meeting.comment == Some(student_id);
                if toggle(ui, &mut shown, "Afficher mon commentaire privé").changed() {
                    self.meeting.comment = shown.then_some(student_id);
                }
                if shown {
                    ui.label(RichText::new(comment).color(theme::text(dark)));
                }
            }
            self.meeting_bank(ui, student_id);
            self.meeting_national(ui, student_id);
        });
    }

    /// Banque de la classe : ce que l'élève a gagné, et pourquoi. Les retraits
    /// restent masqués tant qu'on ne les demande pas : la réunion n'est pas un
    /// réquisitoire.
    pub(super) fn meeting_bank(&mut self, ui: &mut egui::Ui, student_id: u64) {
        let Some(bank) = self.current().map(|c| c.bank.clone()) else {
            return;
        };
        let counts = bank.motive_counts(student_id);
        let all = bank.summary(student_id, None);
        if counts.is_empty() && all.spent == 0 && all.given == 0 {
            return;
        }
        let dark = ui.visuals().dark_mode;
        let red = Color32::from_rgb(214, 84, 84);
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new("Banque de la classe")
                .size(15.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        let line = crate::meeting::bank_line(&all, bank.balance(student_id));
        ui.label(RichText::new(line).color(theme::muted(dark)));
        let gains: Vec<_> = counts.iter().filter(|c| c.1).collect();
        let losses: Vec<_> = counts.iter().filter(|c| !c.1).collect();
        if gains.is_empty() {
            ui.label(RichText::new("Aucun gain pour l’instant.").color(theme::muted(dark)));
        } else {
            ui.horizontal_wrapped(|ui| {
                for (label, _, n) in gains.iter().take(8) {
                    badge(
                        ui,
                        &format!("{label} × {n}"),
                        theme::accent(dark),
                        false,
                        12.0,
                    );
                }
            });
        }
        if !losses.is_empty() {
            ui.add_space(4.0);
            // Case propre à l'élève : en passant au suivant, les retraits sont de nouveau masqués.
            let mut shown = self.meeting.bank_losses == Some(student_id);
            if ui
                .checkbox(
                    &mut shown,
                    format!("Afficher aussi les retraits ({} €)", all.lost),
                )
                .changed()
            {
                self.meeting.bank_losses = shown.then_some(student_id);
            }
            if shown {
                ui.horizontal_wrapped(|ui| {
                    for (label, _, n) in losses.iter().take(8) {
                        badge(ui, &format!("{label} × {n}"), red, false, 12.0);
                    }
                });
            }
        }
    }
}

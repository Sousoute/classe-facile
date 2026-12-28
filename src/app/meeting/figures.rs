//! Chiffres clés en tête de fiche : moyenne générale, conseil de classe,
//! fluence, profil de lecteur. Ce qu'un parent retient en entrant.
use super::*;

/// Une case de chiffre clé.
struct Figure {
    label: String,
    value: String,
    /// Le chiffre en grand (une moyenne, un score) ; sinon un mot, en gras.
    big: bool,
    note: Option<(String, Color32)>,
    /// Repère en couleur d'alerte (profil de lecteur fragile).
    alert: bool,
}

impl ClasseFacileApp {
    pub(super) fn meeting_figures(
        &self,
        ui: &mut egui::Ui,
        student_id: u64,
        shown: Option<&Bulletin>,
    ) {
        let Some(class) = self.current() else {
            return;
        };
        let Some(student) = class.students.iter().find(|s| s.id == student_id) else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let mut figures = Vec::new();
        if let Some(b) = shown {
            if let Some(general) = b.general {
                figures.push(Figure {
                    label: "Moyenne générale".into(),
                    value: crate::model::format_score(general),
                    big: true,
                    note: b
                        .class_general
                        .map(|c| (format!("classe : {}", crate::model::format_score(c)), muted)),
                    alert: false,
                });
            }
            if !b.mention.is_empty() {
                figures.push(Figure {
                    label: "Conseil de classe".into(),
                    value: b.mention.clone(),
                    big: false,
                    note: None,
                    alert: false,
                });
            }
        }
        let runs: Vec<(usize, &crate::fluency::Run)> = PERIODS
            .iter()
            .enumerate()
            .filter(|_| self.data.french)
            .filter_map(|(i, p)| crate::fluency::find(&student.fluency, p).map(|r| (i, r)))
            .collect();
        if let (Some(&(first_i, first)), Some(&(last_i, last))) = (runs.first(), runs.last()) {
            let delta = i64::from(last.wcpm()) - i64::from(first.wcpm());
            let since = short_period(PERIODS[first_i]);
            let note = (runs.len() > 1).then(|| match delta {
                d if d > 0 => (format!("+{d} depuis le {since}"), theme::accent_text(dark)),
                d if d < 0 => (format!("−{} depuis le {since}", -d), theme::warn_text(dark)),
                _ => (format!("stable depuis le {since}"), muted),
            });
            figures.push(Figure {
                label: format!("Fluence ({})", short_period(PERIODS[last_i])),
                value: last.wcpm().to_string(),
                big: true,
                note: note.or(Some(("mots/min".into(), muted))),
                alert: false,
            });
        }
        let first_run = student.fluency.first().map(crate::fluency::Run::wcpm);
        if self.data.french
            && let Some(profile) = crate::diagnostic::reader_profile(
                &self.data.diagnostic,
                &student.diagnostic,
                first_run,
            )
        {
            figures.push(Figure {
                label: "Profil de lecteur".into(),
                value: profile.label().to_owned(),
                big: false,
                note: None,
                alert: profile.is_alert(),
            });
        }
        if figures.is_empty() {
            return;
        }
        let gap = 12.0;
        let n = figures.len() as f32;
        let width = ((ui.available_width() - gap * (n - 1.0)) / n).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for figure in figures {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        Self::card(ui, |ui| {
                            ui.set_width(width - 42.0);
                            ui.set_min_height(58.0);
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(RichText::new(&figure.label).size(12.5).color(muted));
                            ui.horizontal(|ui| {
                                let color = if figure.alert {
                                    theme::warn_text(dark)
                                } else if figure.big {
                                    theme::accent_text(dark)
                                } else {
                                    theme::text(dark)
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&figure.value)
                                            .size(if figure.big { 28.0 } else { 15.5 })
                                            .family(theme::bold())
                                            .color(color),
                                    )
                                    .truncate(),
                                );
                                if let Some((note, color)) = &figure.note {
                                    ui.label(RichText::new(note).size(12.5).color(*color));
                                }
                            });
                        });
                    },
                );
            }
        });
    }
}

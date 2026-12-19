//! Résultats de la classe : tableau des niveaux par épreuve, profils de
//! lecteur et groupes de besoin par compétence.
use super::*;
use crate::diagnostic::ReaderProfile;

/// Ce qu'on sait d'un élève pour les groupes : nom et niveau.
type Named = (u64, String);

impl ClasseFacileApp {
    pub(super) fn diag_results(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        let rows = self.diag_rows();
        let tasks = self.data.diagnostic.clone();
        if rows.iter().all(|r| r.2.is_empty()) {
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Aucune copie pour l'instant.")
                        .size(15.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(
                    RichText::new(
                        "Ouvrez une épreuve dans l'onglet « Épreuves » : les copies arrivent ici \
                         dès que les élèves les envoient.",
                    )
                    .size(12.5)
                    .color(theme::muted(dark)),
                );
            });
            return;
        }
        let mut open = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(
                    "Moins de 50 % de réussite : à besoins ; de 50 à 79 % : fragile ; 80 % et plus : \
                     satisfaisant. Cliquez sur un résultat pour voir la copie.",
                )
                .size(12.5)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            egui::ScrollArea::horizontal()
                .id_salt("diag_results")
                .show(ui, |ui| {
                    egui::Grid::new("diag_results_grid")
                        .striped(true)
                        .spacing([14.0, 8.0])
                        .min_col_width(64.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new("Élève").family(theme::bold()));
                            for task in &tasks {
                                ui.label(RichText::new(task.kind.short()).family(theme::bold()))
                                    .on_hover_text(task.kind.label());
                            }
                            ui.label(RichText::new("Fluence").family(theme::bold()))
                                .on_hover_text("Première passation de l'année (mots/min)");
                            ui.label(RichText::new("Profil de lecteur").family(theme::bold()));
                            ui.end_row();
                            for (id, name, results, wcpm) in &rows {
                                ui.label(name);
                                for task in &tasks {
                                    match diagnostic::result_of(results, task.kind) {
                                        Some(result) => {
                                            let out = diagnostic::outcome(task, result);
                                            let text = out.ratio.map_or_else(
                                                || "À évaluer".to_owned(),
                                                percent,
                                            );
                                            let level = out.level();
                                            let color = if level.is_some() {
                                                level_color(level, dark)
                                            } else {
                                                theme::accent_text(dark)
                                            };
                                            let button = egui::Button::new(
                                                RichText::new(text)
                                                    .color(color)
                                                    .family(theme::bold()),
                                            )
                                            .frame(false);
                                            let hover = level.map_or(
                                                "Production à évaluer avec la grille",
                                                Level::label,
                                            );
                                            if ui.add(button).on_hover_text(hover).clicked() {
                                                open = Some((*id, task.kind));
                                            }
                                        }
                                        None => {
                                            ui.label(RichText::new("—").color(theme::muted(dark)));
                                        }
                                    }
                                }
                                match wcpm {
                                    Some(w) => ui.label(w.to_string()),
                                    None => ui.label(RichText::new("—").color(theme::muted(dark))),
                                };
                                match diagnostic::reader_profile(&tasks, results, *wcpm) {
                                    Some(profile) => {
                                        let color = if profile.is_alert() {
                                            theme::warn_text(dark)
                                        } else {
                                            theme::text(dark)
                                        };
                                        ui.label(RichText::new(profile.label()).color(color))
                                            .on_hover_text(profile.advice());
                                    }
                                    None => {
                                        ui.label(RichText::new("—").color(theme::muted(dark)))
                                            .on_hover_text(
                                                "Il faut l'épreuve orale et une passation de fluence.",
                                            );
                                    }
                                }
                                ui.end_row();
                            }
                        });
                });
        });
        if let Some(copy) = open {
            self.diagnostic.copy = Some(copy);
        }
    }

    pub(super) fn diag_groups(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        let rows = self.diag_rows();
        let tasks = self.data.diagnostic.clone();
        // Profils de lecteur.
        let mut profiles: Vec<(ReaderProfile, Vec<String>)> = [
            ReaderProfile::Both,
            ReaderProfile::Decoding,
            ReaderProfile::Comprehension,
            ReaderProfile::Fluent,
        ]
        .into_iter()
        .map(|p| (p, Vec::new()))
        .collect();
        let mut incomplete = Vec::new();
        for (_, name, results, wcpm) in &rows {
            match diagnostic::reader_profile(&tasks, results, *wcpm) {
                Some(profile) => {
                    if let Some(group) = profiles.iter_mut().find(|(p, _)| *p == profile) {
                        group.1.push(name.clone());
                    }
                }
                None => incomplete.push(name.clone()),
            }
        }
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Profils de lecteur")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(format!(
                    "Comprendre un texte écrit, c'est décoder et comprendre la langue. On croise \
                     la fluence (sous {} mots/min, repère de fin de CM1, la lecture n'est pas \
                     automatisée) et la compréhension de l'oral (moins de 50 %).",
                    diagnostic::DECODING_ALERT
                ))
                .size(12.5)
                .color(theme::muted(dark)),
            );
            for (profile, names) in &profiles {
                if names.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} ({})", profile.label(), names.len()))
                        .family(theme::bold())
                        .color(if profile.is_alert() {
                            theme::warn_text(dark)
                        } else {
                            theme::text(dark)
                        }),
                );
                ui.label(names.join(", "));
                ui.label(
                    RichText::new(profile.advice())
                        .size(12.0)
                        .color(theme::muted(dark)),
                );
            }
            if !incomplete.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "Profil incomplet ({}) : il manque l'épreuve orale ou la fluence de début \
                         d'année.",
                        incomplete.len()
                    ))
                    .size(12.5)
                    .color(theme::muted(dark)),
                );
                ui.label(
                    RichText::new(incomplete.join(", "))
                        .size(12.5)
                        .color(theme::muted(dark)),
                );
            }
        });
        ui.add_space(12.0);

        // Groupes par compétence.
        for task in &tasks {
            let mut groups: Vec<(String, String, Vec<Named>, Vec<Named>)> = Vec::new();
            if task.kind == TaskKind::Writing {
                for (c, criterion) in task.criteria.iter().enumerate() {
                    let (mut weak, mut fragile) = (Vec::new(), Vec::new());
                    for (id, name, results, _) in &rows {
                        let level = diagnostic::result_of(results, task.kind)
                            .and_then(|r| r.grid.get(c).copied().flatten());
                        match level {
                            Some(Level::ABesoins) => weak.push((*id, name.clone())),
                            Some(Level::Fragile) => fragile.push((*id, name.clone())),
                            _ => {}
                        }
                    }
                    groups.push((
                        criterion.name.clone(),
                        criterion.detail.clone(),
                        weak,
                        fragile,
                    ));
                }
            } else {
                for skill in task.kind.skills() {
                    let (mut weak, mut fragile) = (Vec::new(), Vec::new());
                    for (id, name, results, _) in &rows {
                        let level = diagnostic::result_of(results, task.kind).and_then(|r| {
                            diagnostic::outcome(task, r)
                                .skills
                                .iter()
                                .find(|s| s.skill == *skill)
                                .and_then(diagnostic::SkillScore::level)
                        });
                        match level {
                            Some(Level::ABesoins) => weak.push((*id, name.clone())),
                            Some(Level::Fragile) => fragile.push((*id, name.clone())),
                            _ => {}
                        }
                    }
                    groups.push((
                        skill.label().to_owned(),
                        skill.remedy().to_owned(),
                        weak,
                        fragile,
                    ));
                }
            }
            if groups.iter().all(|g| g.2.is_empty() && g.3.is_empty()) {
                continue;
            }
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(task.kind.label())
                        .size(17.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                for (title, hint, weak, fragile) in &groups {
                    if weak.is_empty() && fragile.is_empty() {
                        continue;
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(title)
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    for (level, names) in [(Level::ABesoins, weak), (Level::Fragile, fragile)] {
                        if names.is_empty() {
                            continue;
                        }
                        ui.horizontal_wrapped(|ui| {
                            level_badge(ui, Some(level), level.label());
                            let list = names.iter().map(|n| n.1.as_str()).collect::<Vec<_>>();
                            ui.label(list.join(", "));
                        });
                    }
                    if !hint.is_empty() {
                        ui.label(RichText::new(hint).size(12.0).color(theme::muted(dark)));
                    }
                }
            });
            ui.add_space(10.0);
        }
    }
}

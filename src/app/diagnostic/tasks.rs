//! Les six épreuves : état de préparation, ouverture aux élèves, copies reçues.
use super::*;

impl ClasseFacileApp {
    pub(super) fn diag_tasks(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark_theme;
        self.portal_card(ui);
        // Le mode d'emploi s'ouvre tant qu'aucune copie n'est arrivée ;
        // ensuite, il reste replié : on le connaît.
        let started = self
            .current()
            .is_some_and(|c| c.students.iter().any(|s| !s.diagnostic.is_empty()));
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::CollapsingHeader::new(
                RichText::new("Déroulement conseillé")
                    .size(15.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            )
            .id_salt("diag_howto")
            .default_open(!started)
            .show(ui, |ui| {
                for line in [
                    "1. Préparez les épreuves : l'oral et la dictée sont lus avec votre voix (enregistrez-vous une fois, au calme).",
                    "2. Le jour venu, ouvrez une épreuve et le portail ; les élèves se connectent avec leur code, casque sur les oreilles.",
                    "3. Trois séances suffisent : oral + vocabulaire ; lecture + langue ; dictée + écrit. Refermez l'épreuve après la séance.",
                    "Pas de note au carnet : des niveaux par compétence, pour former des groupes de besoin dès septembre.",
                ] {
                    ui.label(RichText::new(line).size(12.5).color(theme::muted(dark)));
                }
            });
        });
        ui.add_space(12.0);
        let students: Vec<Vec<TaskKind>> = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .map(|s| s.diagnostic.iter().map(|r| r.kind).collect())
                    .collect()
            })
            .unwrap_or_default();
        let open = self
            .current()
            .map(|c| c.diagnostic_open.clone())
            .unwrap_or_default();
        let tasks = self.data.diagnostic.clone();
        for (n, task) in tasks.iter().enumerate() {
            let copies = students.iter().filter(|k| k.contains(&task.kind)).count();
            let is_open = open.contains(&task.kind);
            let missing = task.missing();
            Self::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 360.0).max(240.0));
                        ui.label(
                            RichText::new(format!("{}. {}", n + 1, task.kind.label()))
                                .size(16.0)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        let detail = match task.kind {
                            kind if kind.is_quiz() => {
                                format!("{} questions", task.items.len())
                            }
                            TaskKind::Dictation => format!(
                                "{} mots en {} morceaux",
                                task.segments
                                    .iter()
                                    .map(|s| diagnostic::words(&s.text).len())
                                    .sum::<usize>(),
                                task.segments.len()
                            ),
                            _ => format!("grille de {} critères", task.criteria.len()),
                        };
                        ui.label(
                            RichText::new(format!(
                                "« {} » • {detail} • environ {} min",
                                task.title,
                                task.kind.minutes()
                            ))
                            .size(12.5)
                            .color(theme::muted(dark)),
                        );
                        if missing.is_empty() {
                            let received = match copies {
                                0 => "aucune copie reçue".to_owned(),
                                1 => "1 copie reçue".to_owned(),
                                n => format!("{n} copies reçues"),
                            };
                            let state = if is_open {
                                "Ouverte aux élèves"
                            } else {
                                "Prête"
                            };
                            let status = format!("{state} • {received}");
                            ui.label(RichText::new(status).size(12.5).color(if is_open {
                                theme::accent_text(dark)
                            } else {
                                theme::text(dark)
                            }));
                        } else {
                            ui.label(
                                RichText::new(format!("À préparer : {}", missing.join(", ")))
                                    .size(12.5)
                                    .color(theme::warn_text(dark)),
                            );
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut on = is_open;
                        let toggle = ui.add_enabled_ui(missing.is_empty() || is_open, |ui| {
                            widgets::toggle(ui, &mut on, "Ouverte")
                        });
                        let toggle = toggle.inner.on_hover_text(
                            "Les élèves de cette classe la voient sur le portail. \
                             Refermez-la après la séance.",
                        );
                        if toggle.changed() {
                            self.set_task_open(task.kind, on);
                        }
                        ui.add_space(12.0);
                        let label = if missing.is_empty() {
                            "Modifier"
                        } else {
                            "Préparer"
                        };
                        if ui.button(label).clicked() {
                            self.diagnostic.draft = Some(task.clone());
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }
    }

    fn set_task_open(&mut self, kind: TaskKind, on: bool) {
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            class.diagnostic_open.retain(|k| *k != kind);
            if on {
                class.diagnostic_open.push(kind);
                class.diagnostic_open.sort();
            }
        }
        save(&self.data);
        if on && self.portal.is_none() {
            self.start_portal();
        }
        self.sync_portal(true);
        self.toast(if on {
            format!("{} ouverte aux élèves.", kind.label())
        } else {
            format!("{} refermée.", kind.label())
        });
    }
}

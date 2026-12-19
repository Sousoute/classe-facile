//! Copie d'un élève : réponses aux questions, dictée annotée (corrigeable
//! au clic), production d'écrit évaluée avec la grille.
use super::editor::skill_color;
use super::*;

const WRONG: Color32 = Color32::from_rgb(200, 60, 55);

/// Date d'envoi lisible (JJ/MM/AAAA).
fn day_of(timestamp: u64) -> String {
    let iso = crate::library::format_iso((timestamp / 86_400) as i64);
    let parts: Vec<&str> = iso.split('-').collect();
    match parts.as_slice() {
        [y, m, d] => format!("{d}/{m}/{y}"),
        _ => iso,
    }
}

impl ClasseFacileApp {
    pub(super) fn diag_copy(&mut self, ui: &mut egui::Ui) {
        let Some((student, kind)) = self.diagnostic.copy else {
            return;
        };
        let dark = self.dark_theme;
        let order = self.data.student_order;
        // Élèves de la classe qui ont rendu cette épreuve, pour passer de l'un à l'autre.
        let with_copy: Vec<(u64, String, TaskResult)> = self
            .current()
            .map(|c| {
                c.students
                    .iter()
                    .filter_map(|s| {
                        diagnostic::result_of(&s.diagnostic, kind)
                            .map(|r| (s.id, s.display_name(order), r.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (Some(position), Some(task)) = (
            with_copy.iter().position(|c| c.0 == student),
            self.diag_task(kind).cloned(),
        ) else {
            self.diagnostic.copy = None;
            return;
        };
        let (_, name, result) = with_copy[position].clone();
        let out = diagnostic::outcome(&task, &result);

        let mut back = false;
        let mut go_to = None;
        let mut erase = false;
        ui.horizontal(|ui| {
            if ui.button("← Résultats").clicked() {
                back = true;
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{name} — {}", kind.label()))
                    .size(22.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        position + 1 < with_copy.len(),
                        egui::Button::new("Suivant →"),
                    )
                    .clicked()
                {
                    go_to = Some(with_copy[position + 1].0);
                }
                if ui
                    .add_enabled(position > 0, egui::Button::new("← Précédent"))
                    .clicked()
                {
                    go_to = Some(with_copy[position - 1].0);
                }
                ui.label(
                    RichText::new(format!("{} / {}", position + 1, with_copy.len()))
                        .color(theme::muted(dark)),
                );
            });
        });
        ui.label(
            RichText::new(format!(
                "Envoyée le {} • {} min",
                day_of(result.submitted_at),
                result.seconds.div_ceil(60)
            ))
            .size(12.5)
            .color(theme::muted(dark)),
        );
        ui.add_space(10.0);

        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Réussite")
                        .size(16.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                match out.ratio {
                    Some(ratio) => {
                        let level = out.level();
                        level_badge(
                            ui,
                            level,
                            &format!("{} • {}", percent(ratio), level.map_or("", Level::label)),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new("À évaluer avec la grille ci-dessous")
                                .color(theme::accent_text(dark)),
                        );
                    }
                }
                if out.unknown > 0 {
                    ui.label(
                        RichText::new(format!("{} « Je ne sais pas »", out.unknown))
                            .size(12.5)
                            .color(theme::muted(dark)),
                    )
                    .on_hover_text(
                        "L'élève a préféré dire qu'il ne savait pas plutôt que de répondre au hasard.",
                    );
                }
            });
            for score in &out.skills {
                ui.horizontal(|ui| {
                    let level = score.level();
                    level_badge(ui, level, &format!("{} / {}", score.right, score.total));
                    ui.label(score.skill.label());
                    if level.is_none() {
                        ui.label(
                            RichText::new("(trop peu de points pour situer l'élève)")
                                .size(12.0)
                                .color(theme::muted(dark)),
                        );
                    }
                });
            }
        });
        ui.add_space(10.0);

        match kind {
            TaskKind::Dictation => self.dictation_copy(ui, &task, &result, student),
            TaskKind::Writing => self.writing_copy(ui, &task, &result, student),
            _ => Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, item) in task.items.iter().enumerate() {
                    let answer = result.choices.get(i).copied().flatten();
                    let right = answer == Some(item.correct);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(if right { "✓" } else { "✗" })
                                .family(theme::bold())
                                .color(if right { theme::GREEN } else { WRONG }),
                        );
                        ui.label(
                            RichText::new(format!("{}. {}", i + 1, item.prompt))
                                .color(theme::text(dark)),
                        );
                    });
                    let given = match answer {
                        Some(c) => item.choices.get(c).cloned().unwrap_or_default(),
                        None if result.choices.get(i).is_some() => "Je ne sais pas".to_owned(),
                        None => "Pas de réponse".to_owned(),
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(22.0);
                        ui.label(
                            RichText::new(format!("Réponse : {given}"))
                                .size(13.0)
                                .color(if right { theme::muted(dark) } else { WRONG }),
                        );
                        if !right {
                            ui.label(
                                RichText::new(format!(
                                    "• attendu : {}",
                                    item.choices.get(item.correct).cloned().unwrap_or_default()
                                ))
                                .size(13.0)
                                .color(theme::muted(dark)),
                            );
                        }
                        ui.label(
                            RichText::new(format!("• {}", item.skill.label()))
                                .size(12.0)
                                .color(theme::muted(dark)),
                        );
                    });
                    ui.add_space(4.0);
                }
            }),
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui
                .button("Effacer cette copie")
                .on_hover_text("L'élève pourra repasser l'épreuve (Ctrl+Z pour annuler).")
                .clicked()
            {
                erase = true;
            }
        });

        if erase {
            self.remove_copy(student, kind);
            self.toast(format!(
                "Copie de {name} effacée : l'élève peut recommencer."
            ));
            self.diagnostic.copy = None;
        } else if let Some(next) = go_to {
            self.diagnostic.copy = Some((next, kind));
        } else if back {
            self.diagnostic.copy = None;
        }
    }

    fn dictation_copy(
        &mut self,
        ui: &mut egui::Ui,
        task: &Task,
        result: &TaskResult,
        student: u64,
    ) {
        let dark = self.dark_theme;
        let marks = diagnostic::dictation_marks(task, result);
        let mut toggle = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Copie corrigée")
                    .size(16.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(
                    "En rouge, ce que l'élève a écrit à la place du mot attendu (survolez pour le \
                     voir). Cliquez sur un mot si la correction automatique se trompe ; en \
                     italique, ce que vous avez accepté. Mots soulignés : points évalués.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            // Interligne aéré : chaque trait de couleur reste sous sa ligne. La
            // hauteur de la première ligne est lue avant la mise en page, d'où
            // le réglage sur le parent, rétabli ensuite.
            let spacing = ui.spacing().clone();
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.spacing_mut().interact_size.y = 0.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for mark in marks.iter().flatten() {
                    // Accepté à la main : on montre ce que l'élève a tapé.
                    let shown = if mark.right && !mark.overridden {
                        mark.expected.clone()
                    } else {
                        mark.typed.clone().unwrap_or_else(|| "∅".to_owned())
                    };
                    let mut text = RichText::new(shown).size(17.0).color(if mark.right {
                        theme::text(dark)
                    } else {
                        WRONG
                    });
                    if mark.overridden {
                        text = text.italics();
                    }
                    let mut hover = if mark.right && !mark.overridden {
                        "Juste".to_owned()
                    } else {
                        format!("Attendu : {}", mark.expected)
                    };
                    if let Some(skill) = mark.skill {
                        hover.push_str(&format!("\n{}", skill.label()));
                    }
                    if mark.overridden {
                        hover.push_str("\nCorrigé à la main");
                    }
                    let response = ui.add(
                        egui::Label::new(text)
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .sense(egui::Sense::click()),
                    );
                    if let Some(skill) = mark.skill {
                        let r = response.rect;
                        let y = r.bottom() - 1.0;
                        ui.painter().line_segment(
                            [egui::pos2(r.left(), y), egui::pos2(r.right(), y)],
                            Stroke::new(2.0, skill_color(skill)),
                        );
                    }
                    if response.on_hover_text(hover).clicked() {
                        toggle = Some((mark.index, !mark.right));
                    }
                }
            });
            *ui.spacing_mut() = spacing;
            ui.add_space(10.0);
            ui.label(
                RichText::new("Tel que tapé par l'élève")
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            for (i, typed) in result.segments.iter().enumerate() {
                ui.label(
                    RichText::new(format!("{}. {typed}", i + 1))
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
            }
        });
        if let Some((index, right)) = toggle {
            let marks_now = marks.iter().flatten().find(|m| m.index == index).cloned();
            self.update_copy(student, TaskKind::Dictation, |r| {
                // Revenir au jugement automatique efface la correction.
                let automatic = marks_now.as_ref().is_some_and(|m| m.right != m.overridden);
                if right == automatic {
                    r.corrections.remove(&index);
                } else {
                    r.corrections.insert(index, right);
                }
            });
        }
    }

    fn writing_copy(&mut self, ui: &mut egui::Ui, task: &Task, result: &TaskResult, student: u64) {
        let dark = self.dark_theme;
        let mut set = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!(
                    "Texte de l'élève • {} mots",
                    diagnostic::word_count(&result.text)
                ))
                .size(16.0)
                .family(theme::bold())
                .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            let mut text = result.text.clone();
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .interactive(false)
                    .desired_width(f32::INFINITY)
                    .font(FontId::proportional(16.0)),
            );
        });
        ui.add_space(10.0);
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Grille")
                    .size(16.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            for (c, criterion) in task.criteria.iter().enumerate() {
                let current = result.grid.get(c).copied().flatten();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 380.0).max(220.0));
                        ui.label(
                            RichText::new(&criterion.name)
                                .family(theme::bold())
                                .color(theme::text(dark)),
                        );
                        ui.label(
                            RichText::new(&criterion.detail)
                                .size(12.0)
                                .color(theme::muted(dark)),
                        );
                    });
                    for level in Level::ALL {
                        let selected = current == Some(level);
                        let mut text = RichText::new(level.label());
                        if selected {
                            text = text.color(Color32::WHITE);
                        }
                        let mut button = egui::Button::new(text).min_size(Vec2::new(110.0, 30.0));
                        if selected {
                            button = button.fill(level_color(Some(level), dark));
                        }
                        if ui.add(button).clicked() {
                            set = Some((c, (!selected).then_some(level)));
                        }
                    }
                });
            }
        });
        if let Some((c, level)) = set {
            let len = task.criteria.len();
            self.update_copy(student, TaskKind::Writing, |r| {
                r.grid.resize(len.max(r.grid.len()), None);
                r.grid[c] = level;
            });
        }
    }
}

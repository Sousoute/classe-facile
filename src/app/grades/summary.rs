//! Statistiques de l'onglet, appréciations de période et vue « Par évaluation ».

use super::*;

/// Appréciations en cours de rédaction.
#[derive(Default)]
pub(super) struct Appreciations {
    pub(super) period: String,
    new_period: String,
    /// Élève choisi (le premier de la classe par défaut).
    student: Option<u64>,
    /// Texte en cours pour chaque élève, chargé depuis la période affichée.
    texts: HashMap<u64, String>,
    /// Période dont `texts` est la copie.
    loaded: Option<String>,
}

impl Appreciations {
    pub(super) fn rename_period(&mut self, name: &str) {
        self.period = name.to_owned();
        if self.loaded.is_some() {
            self.loaded = Some(name.to_owned());
        }
    }
}

impl ClasseFacileApp {
    pub(super) fn grades_stats(&mut self, ui: &mut egui::Ui, view: &View) {
        let open = egui::CollapsingHeader::new(RichText::new("Statistiques").family(theme::bold()))
            .id_salt("gradebook_stats")
            .default_open(false)
            .show(ui, |_| {})
            .fully_open();
        let Some(s) = view.summary.as_ref().filter(|_| open) else {
            return;
        };
        Self::card(ui, |ui| {
            let dark = ui.visuals().dark_mode;
            ui.label(
                RichText::new("Statistiques de l’onglet — notes ramenées sur 20")
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.horizontal_wrapped(|ui| {
                for label in [
                    format!("Moyenne {:.2}", s.mean),
                    format!("Médiane {:.2}", s.median),
                    format!("Écart-type {:.2}", s.stddev),
                    format!("Min {:.2}", s.min),
                    format!("Max {:.2}", s.max),
                ] {
                    ui.label(RichText::new(label).color(theme::accent(dark)));
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Histogramme (0–4, 4–8, …, 16–20)")
                    .size(11.0)
                    .color(theme::muted(dark)),
            );
            ui.horizontal(|ui| {
                for (i, count) in s.bins.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.label(count.to_string());
                        ui.add(
                            egui::ProgressBar::new(*count as f32 / s.count as f32)
                                .desired_width(72.0)
                                .text(format!("{}–{}", i * 4, (i + 1) * 4)),
                        );
                    });
                }
            });
        });
    }

    pub(super) fn appreciations_card(&mut self, ui: &mut egui::Ui, view: &View) {
        if !view.periods.is_empty() && !view.periods.contains(&self.grades.notes.period) {
            self.grades.notes.period = view.periods[0].clone();
        }
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Appréciations de période")
                    .family(theme::bold())
                    .color(theme::text(ui.visuals().dark_mode)),
            );
            ui.horizontal(|ui| {
                if period_and_student_choice(ui, &mut self.grades.notes, view) {
                    self.add_period();
                }
            });
            self.load_appreciations(view);
            let notes = &mut self.grades.notes;
            let Some(student) = notes
                .student
                .filter(|id| view.students.iter().any(|s| s.id == *id))
                .or(view.students.first().map(|s| s.id))
            else {
                return;
            };
            notes.student = Some(student);
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(notes.texts.entry(student).or_default())
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text(format!("Appréciation de {}…", view.name_of(student))),
            );
            if ui.button("Enregistrer l’appréciation").clicked() {
                let text = notes.texts.get(&student).cloned().unwrap_or_default();
                let period = notes.period.clone();
                self.push_undo_snapshot();
                if let Some(class) = self.current_mut() {
                    grading::set_appreciation(class, student, &period, text);
                }
                save(&self.data);
                self.toast("Appréciation enregistrée.");
            }
        });
    }

    /// Recharge les textes quand la période affichée change.
    fn load_appreciations(&mut self, view: &View) {
        if self.grades.notes.loaded.as_ref() == Some(&self.grades.notes.period) {
            return;
        }
        let period = self.grades.notes.period.clone();
        let texts = self
            .current()
            .map(|class| {
                view.students
                    .iter()
                    .filter_map(|s| {
                        let text = &class.appreciation_for(s.id, &period)?.text;
                        Some((s.id, text.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.grades.notes.texts = texts;
        self.grades.notes.loaded = Some(period);
    }

    /// « + Ajouter » : nouvelle période, aussitôt choisie.
    fn add_period(&mut self) {
        let value = self.grades.notes.new_period.trim().to_owned();
        if value.is_empty() {
            return;
        }
        if let Some(class) = self.current_mut()
            && !class.periods.iter().any(|p| p.eq_ignore_ascii_case(&value))
        {
            class.periods.push(value.clone());
        }
        self.grades.notes.period = value;
        self.grades.notes.new_period.clear();
        save(&self.data);
    }

    /// Vue « Par évaluation » : une carte par évaluation de l'onglet, la plus
    /// récente en premier.
    pub(super) fn grade_cards(&mut self, ui: &mut egui::Ui, view: &View, req: &mut Requests) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for index in view.shown.iter().rev() {
                let Some(column) = view.grades.get(*index) else {
                    continue;
                };
                Self::card(ui, |ui| grade_card(ui, column, view, req));
                ui.add_space(8.0);
            }
        });
    }
}

/// Rend vrai si « + Ajouter » (une période) est cliqué.
fn period_and_student_choice(ui: &mut egui::Ui, notes: &mut Appreciations, view: &View) -> bool {
    egui::ComboBox::from_id_salt("app_period")
        .selected_text(notes.period.as_str())
        .show_ui(ui, |ui| {
            for p in &view.periods {
                ui.selectable_value(&mut notes.period, p.clone(), p);
            }
        });
    ui.add(egui::TextEdit::singleline(&mut notes.new_period).hint_text("Nouvelle période"));
    let add = ui.button("+ Ajouter").clicked();
    let current = notes.student.or(view.students.first().map(|s| s.id));
    egui::ComboBox::from_id_salt("app_student")
        .selected_text(match current {
            Some(id) => view.name_of(id).to_owned(),
            None => "Choisir un élève".into(),
        })
        .show_ui(ui, |ui| {
            for s in &view.students {
                ui.selectable_value(&mut notes.student, Some(s.id), &s.name);
            }
        });
    add
}

fn grade_card(ui: &mut egui::Ui, column: &Column, view: &View, req: &mut Requests) {
    let dark = ui.visuals().dark_mode;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&column.title)
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(format!(
                    "{}  •  {}  •  Sur {}  •  Coef. {}",
                    column.period,
                    if column.date.is_empty() {
                        "Sans date"
                    } else {
                        &column.date
                    },
                    format_score(column.max),
                    format_score(column.coefficient),
                ))
                .size(12.0)
                .color(theme::muted(dark)),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("🗑 Supprimer")
                .on_hover_text("Supprimer cette évaluation")
                .clicked()
            {
                req.delete = Some(column.index);
            }
            if ui
                .small_button("✏ Modifier")
                .on_hover_text("Modifier cette évaluation et ses notes")
                .clicked()
            {
                req.edit = Some(column.index);
            }
            if column.rubric && ui.small_button("Évaluer avec la grille").clicked() {
                req.eval = Some((column.index, None));
            }
            // ABS et DISP ne sont pas des notes ; NR compte 0.
            let graded = column
                .cells
                .iter()
                .filter(|c| !matches!(c.as_str(), "" | "ABS" | "DISP"))
                .count();
            ui.label(
                RichText::new(format!("{graded}/{} notés", view.students.len()))
                    .color(theme::accent(dark)),
            );
        });
    });
    ui.add_space(8.0);
    egui::Grid::new(("grade_card", column.index, &column.title, &column.date))
        .striped(true)
        .show(ui, |ui| {
            for (student, cell) in view.students.iter().zip(&column.cells) {
                ui.label(&student.name);
                let shown = match cell.as_str() {
                    "" => "—".to_owned(),
                    "ABS" | "DISP" | "NR" => cell.clone(),
                    score => format!("{score} / {}", format_score(column.max)),
                };
                ui.label(
                    RichText::new(shown)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.end_row();
            }
        });
}

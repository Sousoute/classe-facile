//! Formulaires « Créer une évaluation » et « Modifier l'évaluation ».

use super::*;

pub(super) struct NewForm {
    title: String,
    date: String,
    pub(super) period: String,
    max: String,
    coefficient: String,
    /// Case saisie pour chaque élève (par identifiant).
    scores: HashMap<u64, String>,
    /// Grille choisie (None : saisie des notes).
    rubric: Option<usize>,
    message: String,
}

pub(super) struct EditForm {
    pub(super) index: usize,
    title: String,
    date: String,
    max: String,
    period: String,
    coefficient: String,
    scores: HashMap<u64, String>,
}

impl ClasseFacileApp {
    /// « + Évaluation » ouvre le formulaire, ou le referme.
    pub(super) fn toggle_new_grade(&mut self, view: &View) {
        if self.grades.new.take().is_some() {
            return;
        }
        let periods = &view.periods;
        let period = if periods.contains(&self.selected_period) {
            self.selected_period.clone()
        } else if periods.contains(&self.grades.last_period) || periods.is_empty() {
            self.grades.last_period.clone()
        } else {
            periods[0].clone()
        };
        self.grades.new = Some(NewForm {
            title: String::new(),
            date: String::new(),
            period,
            max: "20".into(),
            coefficient: "1".into(),
            scores: HashMap::new(),
            rubric: None,
            message: String::new(),
        });
    }

    pub(super) fn new_grade_card(&mut self, ui: &mut egui::Ui, view: &View, req: &mut Requests) {
        let Some(mut form) = self.grades.new.take() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let mut save_clicked = false;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new(format!("Période : {}", form.period))
                    .size(12.0)
                    .color(theme::accent(dark)),
            );
            ui.label(
                RichText::new("Créer une évaluation")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                labelled(ui, "Nom de l’évaluation", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.title)
                            .hint_text("Ex. Contrôle chapitre 1")
                            .desired_width(240.0),
                    );
                });
                labelled(ui, "Date", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.date)
                            .hint_text("JJ/MM/AAAA")
                            .desired_width(110.0),
                    );
                });
                labelled(ui, "Note maximale", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut form.max).desired_width(85.0));
                });
                labelled(ui, "Onglet", |ui| {
                    period_combo(ui, "new_grade_period", &mut form.period, &view.periods);
                });
                labelled(ui, "Coefficient", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut form.coefficient).desired_width(85.0));
                });
            });
            ui.add_space(8.0);
            self.rubric_choice(ui, &mut form.rubric);
            ui.add_space(8.0);
            if form.rubric.is_none() {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for student in &view.students {
                            ui.horizontal(|ui| {
                                ui.label(&student.name);
                                ui.add(
                                    egui::TextEdit::singleline(
                                        form.scores.entry(student.id).or_default(),
                                    )
                                    .hint_text("Note ou ABS")
                                    .desired_width(120.0),
                                );
                            });
                        }
                    });
            }
            ui.add_space(10.0);
            save_clicked = ui
                .add(
                    egui::Button::new(
                        RichText::new(if form.rubric.is_some() {
                            "Créer et évaluer avec la grille"
                        } else {
                            "Enregistrer les notes"
                        })
                        .family(theme::bold())
                        .color(Color32::WHITE),
                    )
                    .fill(theme::accent(dark))
                    .corner_radius(10),
                )
                .clicked();
            if !form.message.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &form.message);
            }
        });
        if save_clicked {
            match self.create_grade(&form, view) {
                Ok(index) => {
                    self.grades.last_period = form.period.clone();
                    if form.rubric.is_some() {
                        req.eval = Some((index, None));
                    } else {
                        self.toast("Évaluation enregistrée.");
                    }
                    return;
                }
                Err(message) => form.message = message,
            }
        }
        self.grades.new = Some(form);
    }

    /// Choix entre la saisie des notes et une grille de critères.
    fn rubric_choice(&mut self, ui: &mut egui::Ui, rubric: &mut Option<usize>) {
        if rubric.is_some_and(|i| i >= self.data.rubrics.len()) {
            *rubric = None;
        }
        ui.horizontal(|ui| {
            ui.label("Notation");
            egui::ComboBox::from_id_salt("new_grade_rubric")
                .width(260.0)
                .selected_text(match *rubric {
                    Some(i) => format!("Grille : {}", self.data.rubrics[i].name),
                    None => "Saisie des notes".into(),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(rubric, None, "Saisie des notes");
                    for (i, r) in self.data.rubrics.iter().enumerate() {
                        ui.selectable_value(rubric, Some(i), format!("Grille : {}", r.name));
                    }
                });
            if self.data.rubrics.is_empty() && ui.small_button("Créer une grille…").clicked() {
                self.show_rubrics = true;
            }
        });
        if let Some(i) = *rubric {
            let r = &self.data.rubrics[i];
            ui.label(
                RichText::new(format!(
                    "{} critères : {}. La note de chaque élève se calcule en cochant la grille.",
                    r.criteria.len(),
                    r.criteria
                        .iter()
                        .enumerate()
                        .map(|(k, c)| format!("{} ({:.0} %)", c.name, r.weight_percent(k)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .size(12.0)
                .color(theme::muted(ui.visuals().dark_mode)),
            );
        }
    }

    /// Enregistre la nouvelle évaluation ; rend son rang, ou le message d'erreur.
    fn create_grade(&mut self, form: &NewForm, view: &View) -> Result<usize, String> {
        let rubric = form.rubric.and_then(|i| self.data.rubrics.get(i)).cloned();
        let title = match (form.title.trim(), &rubric) {
            ("", Some(rubric)) => rubric.name.as_str(),
            (title, _) => title,
        };
        let header = grading::check_header(&grading::Header {
            title,
            max: &form.max,
            coefficient: &form.coefficient,
        })
        .ok_or("Indiquez un titre, une note maximale et un coefficient positif.")?;
        let cells = if rubric.is_some() {
            Vec::new()
        } else {
            grading::parse_cells(
                view.students.iter().map(|s| {
                    (
                        s.id,
                        form.scores.get(&s.id).map_or("", |text| text.as_str()),
                    )
                }),
                header.max,
            )
            .map_err(|id| {
                format!(
                    "Note invalide pour {} : saisissez un nombre entre 0 et {}, ABS, DISP, NR, ou laissez vide.",
                    view.name_of(id),
                    header.max
                )
            })?
        };
        let mut grade = Grade {
            title: header.title,
            date: form.date.trim().to_owned(),
            max: header.max,
            coefficient: header.coefficient,
            period: form.period.clone(),
            rubric,
            ..Grade::default()
        };
        grading::apply_cells(&mut grade, &cells);
        self.push_undo_snapshot();
        let index = self.current_mut().map_or(0, |class| {
            class.grades.push(grade);
            class.grades.len() - 1
        });
        save(&self.data);
        Ok(index)
    }

    pub(crate) fn begin_edit_grade(&mut self, index: usize) {
        let Some(class) = self.current() else {
            return;
        };
        let Some(grade) = class.grades.get(index) else {
            return;
        };
        let form = EditForm {
            index,
            title: grade.title.clone(),
            date: grade.date.clone(),
            max: format_score(grade.max),
            period: grade.period.clone(),
            coefficient: format_score(grade.coefficient),
            scores: class
                .students
                .iter()
                .map(|s| (s.id, grade.cell_text(s.id)))
                .collect(),
        };
        self.grades.edit = Some(form);
    }

    pub(super) fn edit_grade_card(&mut self, ui: &mut egui::Ui, view: &View, req: &mut Requests) {
        let Some(mut form) = self.grades.edit.take() else {
            return;
        };
        let Some(column) = view.grades.get(form.index) else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let compact = self.gradebook_compact;
        let mut keep_open = true;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Modifier l’évaluation")
                    .size(16.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (label, text, width) in [
                    ("Titre :", &mut form.title, 150.0),
                    ("Date :", &mut form.date, 90.0),
                    ("Sur :", &mut form.max, 55.0),
                    ("Coef. :", &mut form.coefficient, 55.0),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(text).desired_width(width));
                }
                period_combo(ui, "edit_grade_period", &mut form.period, &view.periods);
            });
            if compact && !view.students.is_empty() {
                ui.add_space(6.0);
                egui::Grid::new("edit_grade_compact_scores")
                    .striped(true)
                    .show(ui, |ui| {
                        for student in &view.students {
                            ui.label(&student.name);
                            let text = form.scores.entry(student.id).or_default();
                            if column.rubric {
                                // Notes calculées par la grille : affichées seulement.
                                ui.label(if text.is_empty() {
                                    "—"
                                } else {
                                    text.as_str()
                                });
                            } else {
                                ui.add(
                                    egui::TextEdit::singleline(text)
                                        .desired_width(80.0)
                                        .hint_text("—"),
                                );
                            }
                            ui.end_row();
                        }
                    });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Enregistrer les modifications")
                                .family(theme::bold())
                                .color(Color32::WHITE),
                        )
                        .fill(GREEN)
                        .corner_radius(8),
                    )
                    .clicked()
                {
                    if self.save_edited_grade(&form, view, column) {
                        keep_open = false;
                        self.toast("Notes enregistrées.");
                    } else {
                        self.toast("Vérifiez le titre, le coefficient (> 0) et les notes (dans l’intervalle autorisé).");
                    }
                }
                if ui.button("Annuler").clicked() {
                    keep_open = false;
                }
                if column.rubric && ui.button("Évaluer avec la grille").clicked() {
                    req.eval = Some((form.index, None));
                }
                if ui.button("Copier pour Pronote…").clicked() {
                    self.pronote_grade = Some(form.index);
                }
                if ui.button("Supprimer…").clicked() {
                    req.delete = Some(form.index);
                }
            });
        });
        ui.add_space(10.0);
        if keep_open {
            self.grades.edit = Some(form);
        }
    }

    /// Applique la carte « Modifier l'évaluation ». En vue « Tableau », les
    /// notes se tapent dans les cases : seul l'en-tête change, mais les notes
    /// actuelles doivent tenir dans le nouveau barème.
    fn save_edited_grade(&mut self, form: &EditForm, view: &View, column: &Column) -> bool {
        let Some(header) = grading::check_header(&grading::Header {
            title: &form.title,
            max: &form.max,
            coefficient: &form.coefficient,
        }) else {
            return false;
        };
        let compact = self.gradebook_compact && !column.rubric;
        let cells = grading::parse_cells(
            view.students.iter().zip(&column.cells).map(|(s, current)| {
                let typed = form.scores.get(&s.id).filter(|_| compact);
                (s.id, typed.unwrap_or(current).as_str())
            }),
            header.max,
        );
        let Ok(cells) = cells else {
            return false;
        };
        let (date, period) = (form.date.trim().to_owned(), form.period.clone());
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut()
            && let Some(grade) = class.grades.get_mut(form.index)
        {
            grade.title = header.title;
            grade.date = date;
            grade.max = header.max;
            grade.coefficient = header.coefficient;
            grade.period = period;
            if compact {
                grading::apply_cells(grade, &cells);
            }
            grade.refresh_rubric_scores();
        }
        save(&self.data);
        true
    }
}

/// Libellé au-dessus d'un champ.
fn labelled(ui: &mut egui::Ui, label: &str, field: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.label(label);
        field(ui);
    });
}

fn period_combo(ui: &mut egui::Ui, id: &str, period: &mut String, periods: &[String]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(period.as_str())
        .show_ui(ui, |ui| {
            for p in periods {
                ui.selectable_value(period, p.clone(), p);
            }
        });
}

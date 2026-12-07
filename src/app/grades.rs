use super::*;

impl ClasseFacileApp {
    pub(crate) fn export_grades_csv(&mut self) {
        let Some(class) = self.current() else { return };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("carnet-notes.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        let result = fs::File::create(&path)
            .map_err(|error| error.to_string())
            .and_then(|file| {
                crate::export::write_grades_csv(class, std::io::BufWriter::new(file))
                    .map_err(|error| error.to_string())
            });
        self.csv_export_message = match result {
            Ok(()) => format!("Export CSV enregistré dans {}", path.display()),
            Err(error) => format!("Échec de l’export CSV : {error}"),
        };
    }
    pub(crate) fn begin_edit_grade(&mut self, real_index: usize) {
        let Some((title, date, max, period, coefficient, scores)) =
            self.current().and_then(|class| {
                let grade = class.grades.get(real_index)?;
                let scores = class
                    .students
                    .iter()
                    .map(|student| {
                        grade
                            .score_for(student.id)
                            .map(|n| n.to_string())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>();
                Some((
                    grade.title.clone(),
                    grade.date.clone(),
                    grade.max.to_string(),
                    grade.period.clone(),
                    grade.coefficient.to_string(),
                    scores,
                ))
            })
        else {
            return;
        };
        self.edit_grade = Some(real_index);
        self.edit_grade_title = title;
        self.edit_grade_date = date;
        self.edit_grade_max = max;
        self.edit_grade_period = period;
        self.edit_grade_coefficient = coefficient;
        self.edit_grade_scores = scores;
    }
    pub(crate) fn grades_page(&mut self, ui: &mut egui::Ui) {
        if self.rubric_eval.is_some() {
            self.rubric_eval_page(ui);
            return;
        }
        let rubric_grades = self
            .current()
            .map(|c| {
                c.grades
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| g.rubric.is_some())
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut requested_eval: Option<(usize, Option<u64>)> = None;
        let (class_name, grades, students, periods) = self
            .current()
            .map(|c| {
                (
                    c.name.clone(),
                    c.grades
                        .iter()
                        .enumerate()
                        .map(|(grade_index, g)| {
                            (
                                g.title.clone(),
                                g.date.clone(),
                                g.max,
                                c.students
                                    .iter()
                                    .map(|student| g.score_for(student.id))
                                    .collect::<Vec<_>>(),
                                g.coefficient,
                                g.period.clone(),
                                grade_index,
                            )
                        })
                        .collect::<Vec<_>>(),
                    c.students
                        .iter()
                        .map(|s| (s.id, s.first.clone(), s.last.clone(), s.photo.clone()))
                        .collect::<Vec<_>>(),
                    c.periods.clone(),
                )
            })
            .unwrap_or_default();
        Self::heading(
            ui,
            "Carnet de notes",
            &format!("Évaluations et résultats • {class_name}"),
        );
        ui.add_space(14.0);
        if !periods.is_empty() && !periods.contains(&self.appreciation_period) {
            self.appreciation_period = periods[0].clone();
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Affichage")
                    .family(theme::bold())
                    .color(MUTED),
            );
            ui.selectable_value(&mut self.gradebook_compact, false, "Tableau visuel");
            ui.selectable_value(&mut self.gradebook_compact, true, "Vue par évaluation");
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Période").family(theme::bold()).color(MUTED));
            egui::ComboBox::from_id_salt("grade_period_filter")
                .selected_text(&self.selected_period)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.selected_period,
                        "Tous les trimestres".into(),
                        "Tous les trimestres",
                    );
                    for p in &periods {
                        ui.selectable_value(&mut self.selected_period, p.clone(), p);
                    }
                });
            if ui.button("📄 Export CSV").clicked() {
                self.export_grades_csv();
            }
            if ui.button("Ajouter une période").clicked() {
                self.new_period_name.clear();
                self.show_period_editor = true;
            }
            if self.show_period_editor {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_period_name)
                        .hint_text("Nom de la période"),
                );
                if ui.button("Enregistrer période").clicked() {
                    let name = self.new_period_name.trim().to_owned();
                    if !name.is_empty() {
                        self.push_undo_snapshot();
                        if let Some(c) = self.current_mut() {
                            if !c.periods.contains(&name) {
                                c.periods.push(name.clone());
                            }
                        }
                        self.grade_period = name.clone();
                        self.appreciation_period = name.clone();
                        self.selected_period = name.clone();
                        save(&self.data);
                        self.new_period_name.clear();
                        self.show_period_editor = false;
                        self.toast(format!("Période « {name} » ajoutée."));
                    }
                }
            }
        });
        if !self.csv_export_message.is_empty() {
            ui.label(RichText::new(&self.csv_export_message).color(GREEN));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if Self::accent_button(ui, "+  Nouvelle évaluation") {
                self.new_grade = !self.new_grade;
                self.grade_title.clear();
                self.grade_date.clear();
                self.grade_max = "20".into();
                self.grade_coefficient = "1".into();
                self.grade_scores = vec![String::new(); students.len()];
                self.grade_rubric = None;
            }
            if ui
                .add(
                    egui::Button::new("Grilles d’évaluation…")
                        .selected(self.show_rubrics)
                        .min_size(Vec2::new(0.0, 40.0)),
                )
                .on_hover_text("Créer ou modifier les grilles de critères (récitation, oral…)")
                .clicked()
            {
                self.show_rubrics = !self.show_rubrics;
                if !self.show_rubrics {
                    self.rubric_editor = None;
                }
            }
        });
        if self.show_rubrics {
            ui.add_space(10.0);
            self.rubric_library_card(ui);
        }
        if self.new_grade {
            ui.add_space(10.0);
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(format!("Période : {}", self.grade_period))
                        .size(12.0)
                        .color(ACCENT),
                );
                ui.label(
                    RichText::new("Créer une évaluation")
                        .size(17.0)
                        .family(theme::bold())
                        .color(INK),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label("Nom de l’évaluation");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grade_title)
                                .hint_text("Ex. Contrôle chapitre 1")
                                .desired_width(240.0),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.label("Date");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grade_date)
                                .hint_text("JJ/MM/AAAA")
                                .desired_width(110.0),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.label("Note maximale");
                        ui.add(egui::TextEdit::singleline(&mut self.grade_max).desired_width(85.0));
                    });
                    ui.vertical(|ui| {
                        ui.label("Trimestre");
                        egui::ComboBox::from_id_salt("new_grade_period")
                            .selected_text(&self.grade_period)
                            .show_ui(ui, |ui| {
                                for p in ["Trimestre 1", "Trimestre 2", "Trimestre 3"] {
                                    ui.selectable_value(&mut self.grade_period, p.into(), p);
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        ui.label("Coefficient");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grade_coefficient)
                                .desired_width(85.0),
                        );
                    });
                });
                ui.add_space(8.0);
                if self
                    .grade_rubric
                    .is_some_and(|i| i >= self.data.rubrics.len())
                {
                    self.grade_rubric = None;
                }
                ui.horizontal(|ui| {
                    ui.label("Notation");
                    egui::ComboBox::from_id_salt("new_grade_rubric")
                        .width(260.0)
                        .selected_text(match self.grade_rubric {
                            Some(i) => format!("Grille : {}", self.data.rubrics[i].name),
                            None => "Saisie des notes".into(),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.grade_rubric, None, "Saisie des notes");
                            for (i, rubric) in self.data.rubrics.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.grade_rubric,
                                    Some(i),
                                    format!("Grille : {}", rubric.name),
                                );
                            }
                        });
                    if self.data.rubrics.is_empty()
                        && ui.small_button("Créer une grille…").clicked()
                    {
                        self.show_rubrics = true;
                    }
                });
                if let Some(i) = self.grade_rubric {
                    let rubric = &self.data.rubrics[i];
                    ui.label(
                        RichText::new(format!(
                            "{} critères : {}. La note de chaque élève se calcule en cochant la grille.",
                            rubric.criteria.len(),
                            rubric
                                .criteria
                                .iter()
                                .enumerate()
                                .map(|(r, c)| format!("{} ({:.0} %)", c.name, rubric.weight_percent(r)))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .size(12.0)
                        .color(MUTED),
                    );
                }
                ui.add_space(8.0);
                if self.grade_rubric.is_none() {
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for (i, (_id, first, last, _photo)) in students.iter().enumerate() {
                                if i < self.grade_scores.len() {
                                    ui.horizontal(|ui| {
                                        ui.label(format!("{first} {last}"));
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.grade_scores[i])
                                                .hint_text("Note ou vide")
                                                .desired_width(120.0),
                                        );
                                    });
                                }
                            }
                        });
                }
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if self.grade_rubric.is_some() {
                                "Créer et évaluer avec la grille"
                            } else {
                                "Enregistrer les notes"
                            })
                            .family(theme::bold())
                            .color(Color32::WHITE),
                        )
                        .fill(ACCENT)
                        .corner_radius(10),
                    )
                    .clicked()
                {
                    let rubric = self
                        .grade_rubric
                        .and_then(|i| self.data.rubrics.get(i))
                        .cloned();
                    let mut title = self.grade_title.trim().to_owned();
                    if title.is_empty() {
                        if let Some(rubric) = &rubric {
                            title = rubric.name.clone();
                        }
                    }
                    let max = parse_decimal(&self.grade_max).unwrap_or(0.0);
                    let coefficient = parse_decimal(&self.grade_coefficient).unwrap_or(0.0);
                    let scores = if rubric.is_some() {
                        Ok(vec![None; students.len()])
                    } else {
                        parse_scores(&self.grade_scores, max)
                    };
                    if title.is_empty() || max <= 0.0 || coefficient <= 0.0 {
                        self.grade_message =
                            "Indiquez un titre, une note maximale et un coefficient positif."
                                .into();
                    } else if let Err(row) = scores {
                        let name = students
                            .get(row)
                            .map(|s| format!("{} {}", s.1, s.2))
                            .unwrap_or_default();
                        self.grade_message = format!(
                            "Note invalide pour {name} : saisissez un nombre entre 0 et {max}, ou laissez vide."
                        );
                    } else if let Ok(scores) = scores {
                        let date = self.grade_date.trim().to_owned();
                        let grade_period = self.grade_period.clone();
                        self.push_undo_snapshot();
                        if let Some(c) = self.current_mut() {
                            let mut grade = Grade {
                                title,
                                date,
                                max,
                                coefficient,
                                period: grade_period,
                                rubric: rubric.clone(),
                                ..Grade::default()
                            };
                            if rubric.is_none() {
                                grade.set_scores(&c.students, &scores);
                            }
                            c.grades.push(grade);
                        }
                        save(&self.data);
                        self.new_grade = false;
                        self.grade_message.clear();
                        if rubric.is_some() {
                            let index = self
                                .current()
                                .map_or(0, |c| c.grades.len().saturating_sub(1));
                            requested_eval = Some((index, None));
                        } else {
                            self.toast("Évaluation enregistrée.");
                        }
                    }
                }
                if !self.grade_message.is_empty() {
                    ui.colored_label(Color32::from_rgb(190, 67, 67), &self.grade_message);
                }
            });
        }
        ui.add_space(14.0);
        let filtered_grades = grades
            .iter()
            .filter(|grade| {
                self.selected_period == "Tous les trimestres" || grade.5 == self.selected_period
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut requested_delete_grade = None;
        let mut requested_edit = None;
        if !self.csv_export_message.is_empty() {
            ui.label(RichText::new(&self.csv_export_message).color(GREEN));
        }
        if !filtered_grades.is_empty() && !students.is_empty() {
            let normalized = filtered_grades
                .iter()
                .flat_map(|g| {
                    g.3.iter().flatten().filter_map(|score| {
                        if g.2 > 0.0 {
                            Some(score / g.2 * 20.0)
                        } else {
                            None
                        }
                    })
                })
                .collect::<Vec<_>>();
            if let Some((mean, median, stddev, min, max)) = sample_stats(&normalized) {
                let bins = (0..5)
                    .map(|b| {
                        normalized
                            .iter()
                            .filter(|n| {
                                **n >= b as f32 * 4.0 && (**n < (b + 1) as f32 * 4.0 || b == 4)
                            })
                            .count()
                    })
                    .collect::<Vec<_>>();
                Self::card(ui, |ui| {
                    ui.label(
                        RichText::new("Statistiques de la période — notes ramenées sur 20")
                            .family(theme::bold())
                            .color(INK),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for label in [
                            format!("Moyenne {mean:.2}"),
                            format!("Médiane {median:.2}"),
                            format!("Écart-type {stddev:.2}"),
                            format!("Min {min:.2}"),
                            format!("Max {max:.2}"),
                        ] {
                            ui.label(RichText::new(label).color(ACCENT));
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Histogramme (0–4, 4–8, …, 16–20)")
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.horizontal(|ui| {
                        for (i, count) in bins.iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.label(format!("{count}"));
                                ui.add(
                                    egui::ProgressBar::new(if normalized.is_empty() {
                                        0.0
                                    } else {
                                        *count as f32 / normalized.len() as f32
                                    })
                                    .desired_width(72.0)
                                    .text(format!(
                                        "{}–{}",
                                        i * 4,
                                        (i + 1) * 4
                                    )),
                                );
                            });
                        }
                    });
                });
            }
            let weighted = students
                .iter()
                .enumerate()
                .map(|(student, _)| {
                    let average =
                        weighted_average_20(filtered_grades.iter().map(|grade| {
                            (grade.3.get(student).copied().flatten(), grade.2, grade.4)
                        }));
                    (students[student].0, students[student].1.clone(), average)
                })
                .collect::<Vec<_>>();
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Moyenne pondérée sur 20")
                        .family(theme::bold())
                        .color(INK),
                );
                ui.label(
                    RichText::new("Les coefficients sont pris en compte dans le calcul.")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(6.0);
                egui::Grid::new("weighted_grade_means")
                    .striped(true)
                    .show(ui, |ui| {
                        for (first, last, mean) in &weighted {
                            ui.label(format!("{first} {last}"));
                            ui.label(
                                RichText::new(
                                    mean.map(|n| format!("{n:.2} / 20"))
                                        .unwrap_or_else(|| "Pas encore noté".into()),
                                )
                                .family(theme::bold())
                                .color(ACCENT),
                            );
                            ui.end_row();
                        }
                    });
            });
            ui.add_space(10.0);
        }
        if filtered_grades.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new(if grades.is_empty() {
                        "Aucune évaluation pour le moment."
                    } else {
                        "Aucune évaluation pour cette période."
                    })
                    .color(MUTED),
                );
            });
        }
        if let Some(real_index) = self.edit_grade {
            if real_index < grades.len() {
                Self::card(ui, |ui| {
                    ui.label(
                        RichText::new("Modifier l’évaluation")
                            .size(16.0)
                            .family(theme::bold())
                            .color(INK),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Titre :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_title)
                                .desired_width(150.0),
                        );
                        ui.label("Date :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_date)
                                .desired_width(90.0),
                        );
                        ui.label("Sur :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_max)
                                .desired_width(55.0),
                        );
                        ui.label("Coef. :");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.edit_grade_coefficient)
                                .desired_width(55.0),
                        );
                        egui::ComboBox::from_id_salt("edit_grade_period")
                            .selected_text(&self.edit_grade_period)
                            .show_ui(ui, |ui| {
                                for period in &periods {
                                    ui.selectable_value(
                                        &mut self.edit_grade_period,
                                        period.clone(),
                                        period,
                                    );
                                }
                            });
                    });
                    if self.gradebook_compact && !students.is_empty() {
                        ui.add_space(6.0);
                        egui::Grid::new("edit_grade_compact_scores")
                            .striped(true)
                            .show(ui, |ui| {
                                for (student_index, (_id, first, last, _photo)) in
                                    students.iter().enumerate()
                                {
                                    ui.label(format!("{first} {last}"));
                                    if rubric_grades.contains(&real_index) {
                                        ui.label(
                                            self.edit_grade_scores
                                                .get(student_index)
                                                .filter(|s| !s.is_empty())
                                                .cloned()
                                                .unwrap_or_else(|| "—".into()),
                                        );
                                    } else if let Some(score) =
                                        self.edit_grade_scores.get_mut(student_index)
                                    {
                                        ui.add(
                                            egui::TextEdit::singleline(score)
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
                            let title = self.edit_grade_title.trim().to_owned();
                            let max = parse_decimal(&self.edit_grade_max).unwrap_or(0.0);
                            let coefficient =
                                parse_decimal(&self.edit_grade_coefficient).unwrap_or(0.0);
                            let scores = if max > 0.0 {
                                parse_scores(&self.edit_grade_scores, max).ok()
                            } else {
                                None
                            };
                            if let Some(scores) = scores.filter(|_| !title.is_empty() && coefficient > 0.0) {
                                let date = self.edit_grade_date.trim().to_owned();
                                let period = self.edit_grade_period.clone();
                                self.push_undo_snapshot();
                                if let Some(class) = self.current_mut() {
                                    if let Some(grade) = class.grades.get_mut(real_index) {
                                        grade.title = title;
                                        grade.date = date;
                                        grade.max = max;
                                        grade.period = period;
                                        grade.coefficient = coefficient;
                                        grade.set_scores(&class.students, &scores);
                                        grade.refresh_rubric_scores();
                                    }
                                }
                                save(&self.data);
                                self.edit_grade = None;
                                self.toast("Notes enregistrées.");
                            } else {
                                self.toast("Vérifiez le titre, le coefficient (> 0) et les notes (dans l’intervalle autorisé).");
                            }
                        }
                        if ui.button("Annuler").clicked() {
                            self.edit_grade = None;
                        }
                    });
                });
                ui.add_space(10.0);
            } else {
                self.edit_grade = None;
            }
        }
        if !self.gradebook_compact && !filtered_grades.is_empty() && students.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Ajoutez des élèves pour saisir leurs notes, ou gérez les évaluations ci-dessous :")
                        .size(12.0)
                        .color(MUTED),
                );
                ui.add_space(6.0);
                for (title, date, max, _, coefficient, period, real_grade_index) in &filtered_grades
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{title} ({period} · {} · /{max} · coef {coefficient})",
                                if date.is_empty() { "Sans date" } else { date }
                            ))
                            .family(theme::bold())
                            .color(INK),
                        );
                        if ui.small_button("✏ Modifier").clicked() {
                            requested_edit = Some(*real_grade_index);
                        }
                        if ui.small_button("🗑 Supprimer").clicked() {
                            requested_delete_grade = Some(*real_grade_index);
                        }
                    });
                }
            });
            ui.add_space(10.0);
        }
        if !self.gradebook_compact && !filtered_grades.is_empty() && !students.is_empty() {
            ui.label(RichText::new("Chaque colonne représente une évaluation. Cliquez sur ✏ pour modifier ou 🗑 pour supprimer.").size(12.0).color(MUTED));
            ui.add_space(8.0);
            Self::card(ui, |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("gradebook_matrix")
                    .show(ui, |ui| {
                        egui::Grid::new("gradebook_visual_matrix")
                            .striped(true)
                            .min_col_width(116.0)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("ÉLÈVES")
                                        .size(11.0)
                                        .family(theme::bold())
                                        .color(MUTED),
                                );
                                for (title, date, max, _, coefficient, _period, real_grade_index) in
                                    &filtered_grades
                                {
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new(title).family(theme::bold()).color(INK),
                                        );
                                        ui.label(RichText::new(_period).size(10.0).color(ACCENT));
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · /{} · coef {}",
                                                if date.is_empty() { "Sans date" } else { date },
                                                max,
                                                coefficient
                                            ))
                                            .size(10.0)
                                            .color(MUTED),
                                        );
                                        ui.horizontal(|ui| {
                                            if rubric_grades.contains(real_grade_index)
                                                && ui
                                                    .small_button("Grille")
                                                    .on_hover_text(
                                                        "Évaluer les élèves avec la grille",
                                                    )
                                                    .clicked()
                                            {
                                                requested_eval = Some((*real_grade_index, None));
                                            }
                                            if ui
                                                .small_button("✏")
                                                .on_hover_text("Modifier cette évaluation")
                                                .clicked()
                                            {
                                                requested_edit = Some(*real_grade_index);
                                            }
                                            if ui
                                                .small_button("🗑")
                                                .on_hover_text("Supprimer cette évaluation")
                                                .clicked()
                                            {
                                                requested_delete_grade = Some(*real_grade_index);
                                            }
                                        });
                                    });
                                }
                                ui.label(
                                    RichText::new("MOYENNE").family(theme::bold()).color(ACCENT),
                                );
                                ui.end_row();
                                for (student_index, (student_id, first, last, photo)) in
                                    students.iter().enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        self.show_photo(ui, photo.as_deref(), 38.0);
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(first)
                                                    .family(theme::bold())
                                                    .color(INK),
                                            );
                                            ui.label(RichText::new(last).size(11.0).color(MUTED));
                                        });
                                    });
                                    let mut entries = Vec::with_capacity(filtered_grades.len());
                                    for (
                                        _,
                                        _,
                                        max,
                                        scores,
                                        coefficient,
                                        _period,
                                        real_grade_index,
                                    ) in &filtered_grades
                                    {
                                        let value = if self.edit_grade == Some(*real_grade_index) {
                                            self.edit_grade_scores
                                                .get(student_index)
                                                .and_then(|s| parse_decimal(s))
                                        } else {
                                            scores.get(student_index).copied().flatten()
                                        };
                                        entries.push((value, *max, *coefficient));
                                        let percent = value
                                            .map(
                                                |n| if *max > 0.0 { n / *max * 100.0 } else { 0.0 },
                                            )
                                            .unwrap_or(0.0);
                                        let fill = value
                                            .map(|_| score_color(percent))
                                            .unwrap_or(Color32::from_rgb(246, 248, 252));
                                        let is_rubric = rubric_grades.contains(real_grade_index);
                                        let cell = egui::Frame::new()
                                            .fill(fill)
                                            .corner_radius(8)
                                            .inner_margin(egui::Margin::symmetric(5, 4))
                                            .show(ui, |ui| {
                                                if self.edit_grade == Some(*real_grade_index)
                                                    && !is_rubric
                                                {
                                                    if let Some(score) = self
                                                        .edit_grade_scores
                                                        .get_mut(student_index)
                                                    {
                                                        ui.add(
                                                            egui::TextEdit::singleline(score)
                                                                .desired_width(62.0)
                                                                .hint_text("—"),
                                                        );
                                                    }
                                                } else {
                                                    ui.vertical_centered(|ui| {
                                                        ui.label(
                                                            RichText::new(
                                                                value
                                                                    .map(|n| format!("{n}"))
                                                                    .unwrap_or_else(|| "—".into()),
                                                            )
                                                            .family(theme::bold())
                                                            .color(if value.is_some() {
                                                                INK
                                                            } else {
                                                                MUTED
                                                            }),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!("/ {max}"))
                                                                .size(10.0)
                                                                .color(MUTED),
                                                        );
                                                        if value.is_some() {
                                                            ui.label(
                                                                RichText::new(score_label(percent))
                                                                    .size(9.0)
                                                                    .color(INK),
                                                            );
                                                        } else if is_rubric {
                                                            ui.label(
                                                                RichText::new("Évaluer")
                                                                    .size(9.0)
                                                                    .color(ACCENT),
                                                            );
                                                        }
                                                    });
                                                }
                                            });
                                        if is_rubric
                                            && cell
                                                .response
                                                .interact(egui::Sense::click())
                                                .on_hover_text("Ouvrir la grille de cet élève")
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                        {
                                            requested_eval =
                                                Some((*real_grade_index, Some(*student_id)));
                                        }
                                    }
                                    ui.label(
                                        RichText::new(
                                            weighted_average_20(entries)
                                                .map(|n| format!("{n:.1}"))
                                                .unwrap_or_else(|| "—".into()),
                                        )
                                        .family(theme::bold())
                                        .color(ACCENT),
                                    );
                                    ui.end_row();
                                }
                                ui.label(
                                    RichText::new("MOYENNE CLASSE")
                                        .family(theme::bold())
                                        .color(INK),
                                );
                                for (_, _, max, scores, _, _, _) in &filtered_grades {
                                    let values = scores
                                        .iter()
                                        .flatten()
                                        .filter(|_| *max > 0.0)
                                        .map(|n| n / *max * 20.0)
                                        .collect::<Vec<_>>();
                                    ui.label(
                                        RichText::new(if values.is_empty() {
                                            "—".into()
                                        } else {
                                            format!(
                                                "{:.1}/20",
                                                values.iter().sum::<f32>() / values.len() as f32
                                            )
                                        })
                                        .family(theme::bold())
                                        .color(GREEN),
                                    );
                                }
                                ui.label(" ");
                                ui.end_row();
                            });
                    });
            });
        }
        ui.add_space(12.0);
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Appréciations de période")
                    .family(theme::bold())
                    .color(INK),
            );
            let previous_appreciation_period = self.appreciation_period.clone();
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("app_period")
                    .selected_text(&self.appreciation_period)
                    .show_ui(ui, |ui| {
                        for p in &periods {
                            ui.selectable_value(&mut self.appreciation_period, p.clone(), p);
                        }
                    });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.appreciation_new_period)
                            .hint_text("Nouvelle période"),
                    );
                    if ui.button("+ Ajouter").clicked()
                        && !self.appreciation_new_period.trim().is_empty()
                    {
                        let value = self.appreciation_new_period.trim().to_owned();
                        if let Some(class) = self.current_mut() {
                            if !class.periods.iter().any(|p| p.eq_ignore_ascii_case(&value)) {
                                class.periods.push(value.clone());
                            }
                        }
                        self.appreciation_period = value;
                        self.appreciation_new_period.clear();
                        save(&self.data);
                    }
                });
                let mut student = self.appreciation_student;
                egui::ComboBox::from_id_salt("app_student")
                    .selected_text(
                        students
                            .get(student)
                            .map(|s| format!("{} {}", s.1, s.2))
                            .unwrap_or_else(|| "Choisir un élève".into()),
                    )
                    .show_ui(ui, |ui| {
                        for (i, s) in students.iter().enumerate() {
                            ui.selectable_value(&mut student, i, format!("{} {}", s.1, s.2));
                        }
                    });
                self.appreciation_student = student;
            });
            if self.appreciation_period != previous_appreciation_period {
                self.appreciation_texts.clear();
            }
            if self.appreciation_texts.len() != students.len() {
                self.appreciation_texts = students
                    .iter()
                    .map(|(student_id, _, _, _)| {
                        self.current()
                            .and_then(|c| {
                                c.appreciation_for(*student_id, &self.appreciation_period)
                            })
                            .map(|a| a.text.clone())
                            .unwrap_or_default()
                    })
                    .collect();
            }
            if let Some((student_id, first, last, _)) = students.get(self.appreciation_student) {
                let target_student_id = *student_id;
                ui.label(format!("{} {}", first, last));
                if self.appreciation_student < self.appreciation_texts.len() {
                    ui.add(
                        egui::TextEdit::multiline(
                            &mut self.appreciation_texts[self.appreciation_student],
                        )
                        .desired_rows(3)
                        .hint_text("Appréciation de la période…"),
                    );
                }
                if ui.button("Enregistrer l’appréciation").clicked() {
                    let text = self
                        .appreciation_texts
                        .get(self.appreciation_student)
                        .cloned()
                        .unwrap_or_default();
                    let app_period = self.appreciation_period.clone();
                    self.push_undo_snapshot();
                    if let Some(c) = self.current_mut() {
                        if let Some(a) = c
                            .appreciations
                            .iter_mut()
                            .find(|a| a.student_id == target_student_id && a.period == app_period)
                        {
                            a.text = text;
                        } else {
                            c.appreciations.push(Appreciation {
                                legacy_student: 0,
                                student_id: target_student_id,
                                period: app_period,
                                text,
                            });
                        }
                    }
                    save(&self.data);
                    self.toast("Appréciation enregistrée.");
                }
            }
        });
        if self.gradebook_compact {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (
                    _filtered_index,
                    (title, date, max, scores, coefficient, _period, grade_index),
                ) in filtered_grades.iter().enumerate().rev()
                {
                    Self::card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(title)
                                        .size(17.0)
                                        .family(theme::bold())
                                        .color(INK),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{}  •  {}  •  Sur {max}  •  Coef. {coefficient}",
                                        _period,
                                        if date.is_empty() { "Sans date" } else { date }
                                    ))
                                    .size(12.0)
                                    .color(MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("🗑 Supprimer")
                                        .on_hover_text("Supprimer cette évaluation")
                                        .clicked()
                                    {
                                        requested_delete_grade = Some(*grade_index);
                                    }
                                    if ui
                                        .small_button("✏ Modifier")
                                        .on_hover_text("Modifier cette évaluation et ses notes")
                                        .clicked()
                                    {
                                        requested_edit = Some(*grade_index);
                                    }
                                    if rubric_grades.contains(grade_index)
                                        && ui.small_button("Évaluer avec la grille").clicked()
                                    {
                                        requested_eval = Some((*grade_index, None));
                                    }
                                    let graded = scores.iter().filter(|s| s.is_some()).count();
                                    ui.label(
                                        RichText::new(format!("{graded}/{} notés", students.len()))
                                            .color(ACCENT),
                                    );
                                },
                            );
                        });
                        ui.add_space(8.0);
                        egui::Grid::new(format!("grade_{grade_index}_{title}_{date}"))
                            .striped(true)
                            .show(ui, |ui| {
                                for (i, (_id, first, last, _photo)) in students.iter().enumerate() {
                                    ui.label(format!("{first} {last}"));
                                    let score = scores
                                        .get(i)
                                        .copied()
                                        .flatten()
                                        .map(|n| format!("{n} / {max}"))
                                        .unwrap_or_else(|| "—".into());
                                    ui.label(RichText::new(score).family(theme::bold()).color(INK));
                                    ui.end_row();
                                }
                            });
                    });
                    ui.add_space(8.0);
                }
            });
        }
        if let Some(index) = requested_delete_grade {
            self.delete_grade_pending = Some(index);
        }
        if let Some(index) = requested_edit {
            self.begin_edit_grade(index);
        }
        if let Some((index, student)) = requested_eval {
            self.open_rubric_eval(index, student);
        }
        if let Some(index) = self.delete_grade_pending {
            let title = grades
                .get(index)
                .map(|grade| grade.0.as_str())
                .unwrap_or("cette évaluation");
            egui::Window::new("Confirmer la suppression de l’évaluation")
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.colored_label(
                        Color32::from_rgb(190, 67, 67),
                        format!("Supprimer définitivement l’évaluation « {title} » et toutes ses notes ?"),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            self.delete_grade_pending = None;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Supprimer définitivement").color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(190, 67, 67)),
                            )
                            .clicked()
                        {
                            self.push_undo_snapshot();
                            if let Some(class) = self.current_mut() {
                                if index < class.grades.len() {
                                    class.grades.remove(index);
                                }
                            }
                            save(&self.data);
                            self.delete_grade_pending = None;
                            if self.edit_grade == Some(index) {
                                self.edit_grade = None;
                            } else if let Some(editing) = self.edit_grade
                                && editing > index
                            {
                                self.edit_grade = Some(editing - 1);
                            }
                            self.toast("Évaluation supprimée.");
                        }
                    });
                });
        }
    }
}

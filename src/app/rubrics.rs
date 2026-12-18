//! Grilles d'évaluation : bibliothèque de modèles, éditeur, et écran
//! d'évaluation où l'on touche une case par critère.

use super::*;
use crate::rubric::{MAX_LEVELS, Rubric, RubricLevel};

pub(crate) enum RubricTarget {
    New,
    Template(usize),
    /// La grille copiée dans une évaluation du carnet.
    Grade(usize),
}

pub(crate) struct RubricEditor {
    pub(crate) target: RubricTarget,
    pub(crate) draft: Rubric,
    /// Des élèves sont déjà évalués : on corrige les textes et les poids,
    /// sans ajouter ni retirer de niveaux ou de critères.
    pub(crate) locked: bool,
    pub(crate) error: String,
}

/// Couleur d'un niveau : vert pour le meilleur, jaune au milieu, rouge pour
/// le plus faible, quel que soit le nombre de niveaux.
pub(crate) fn level_color(index: usize, count: usize) -> Color32 {
    const GOOD: [f32; 3] = [189.0, 204.0, 118.0];
    const MID: [f32; 3] = [242.0, 198.0, 76.0];
    const LOW: [f32; 3] = [229.0, 96.0, 92.0];
    let t = if count <= 1 {
        0.0
    } else {
        index as f32 / (count - 1) as f32
    };
    let (a, b, k) = if t <= 0.5 {
        (GOOD, MID, t * 2.0)
    } else {
        (MID, LOW, (t - 0.5) * 2.0)
    };
    let mix = |i: usize| (a[i] + (b[i] - a[i]) * k).round() as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

fn centered_galley(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(20.0));
    job.halign = egui::Align::Center;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn paint_centered(painter: &egui::Painter, rect: egui::Rect, galley: Arc<egui::Galley>) {
    let pos = Pos2::new(rect.center().x, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, INK);
}

fn format_score(score: f32) -> String {
    format!("{score:.2}").replace('.', ",")
}

impl ClasseFacileApp {
    pub(crate) fn open_rubric_eval(&mut self, grade_index: usize, student_id: Option<u64>) {
        let Some(class) = self.current() else { return };
        let Some(grade) = class.grades.get(grade_index) else {
            return;
        };
        // Par défaut : le premier élève pas encore évalué.
        let student = student_id.or_else(|| {
            class
                .students
                .iter()
                .find(|s| grade.score_for(s.id).is_none())
                .or(class.students.first())
                .map(|s| s.id)
        });
        if let Some(student) = student {
            self.rubric_eval = Some((grade_index, student));
            self.grades.stop_editing();
        }
    }

    pub(crate) fn rubric_eval_page(&mut self, ui: &mut egui::Ui) {
        let Some((grade_index, student_id)) = self.rubric_eval else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let order = self.data.student_order;
        let found = self.current().and_then(|class| {
            let grade = class.grades.get(grade_index)?;
            let students = class
                .students
                .iter()
                .map(|s| (s.id, s.display_name(order), s.photo.clone()))
                .collect::<Vec<_>>();
            let done = class
                .students
                .iter()
                .filter(|s| grade.score_for(s.id).is_some())
                .count();
            Some((
                grade.title.clone(),
                grade.max,
                grade.rubric.clone()?,
                grade.rubric_choices_of(student_id).to_vec(),
                grade.score_for(student_id),
                students,
                done,
            ))
        });
        let Some((title, max, rubric, choices, score, students, done)) = found else {
            self.rubric_eval = None;
            return;
        };
        let Some(position) = students.iter().position(|s| s.0 == student_id) else {
            self.rubric_eval = students.first().map(|s| (grade_index, s.0));
            return;
        };
        let go_to = |offset: isize| -> u64 {
            let len = students.len() as isize;
            students[((position as isize + offset).rem_euclid(len)) as usize].0
        };
        let mut next_student = None;
        let mut close = false;

        // Barre du haut.
        ui.horizontal(|ui| {
            if ui.button("← Carnet de notes").clicked() {
                close = true;
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(&title)
                    .size(22.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(format!("Grille « {} » • sur {max}", rubric.name))
                    .color(theme::muted(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Modifier la grille")
                    .on_hover_text("Corriger les intitulés, les descripteurs ou les poids")
                    .clicked()
                {
                    let locked = self
                        .current()
                        .and_then(|c| c.grades.get(grade_index))
                        .is_some_and(|g| !g.rubric_choices.is_empty());
                    self.rubric_editor = Some(RubricEditor {
                        target: RubricTarget::Grade(grade_index),
                        draft: rubric.clone(),
                        locked,
                        error: String::new(),
                    });
                }
                if ui
                    .add_enabled(!choices.is_empty(), egui::Button::new("Effacer"))
                    .on_hover_text("Retirer toutes les cases cochées pour cet élève")
                    .clicked()
                {
                    self.push_undo_snapshot();
                    if let Some(grade) = self
                        .current_mut()
                        .and_then(|c| c.grades.get_mut(grade_index))
                    {
                        grade.clear_rubric(student_id);
                    }
                    save(&self.data);
                }
            });
        });
        ui.add_space(10.0);

        if self
            .rubric_editor
            .as_ref()
            .is_some_and(|e| matches!(e.target, RubricTarget::Grade(_)))
        {
            self.rubric_editor_card(ui);
            ui.add_space(10.0);
        }

        // Élève évalué et navigation.
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(RichText::new("◀").size(18.0)).min_size(Vec2::splat(40.0)))
                .on_hover_text("Élève précédent (flèche gauche)")
                .clicked()
            {
                next_student = Some(go_to(-1));
            }
            self.show_photo(ui, students[position].2.as_deref(), 44.0);
            let mut picked = student_id;
            egui::ComboBox::from_id_salt("rubric_student")
                .width(230.0)
                .selected_text(
                    RichText::new(&students[position].1)
                        .size(18.0)
                        .family(theme::bold()),
                )
                .show_ui(ui, |ui| {
                    for (id, name, _) in &students {
                        ui.selectable_value(&mut picked, *id, name);
                    }
                });
            if picked != student_id {
                next_student = Some(picked);
            }
            if ui
                .add(egui::Button::new(RichText::new("▶").size(18.0)).min_size(Vec2::splat(40.0)))
                .on_hover_text("Élève suivant (flèche droite)")
                .clicked()
            {
                next_student = Some(go_to(1));
            }
            ui.label(
                RichText::new(format!(
                    "{} / {}   •   {done} élève{} évalué{} sur {}",
                    position + 1,
                    students.len(),
                    if done > 1 { "s" } else { "" },
                    if done > 1 { "s" } else { "" },
                    students.len()
                ))
                .color(theme::muted(dark)),
            );
        });
        if ui.memory(|m| m.focused().is_none()) {
            if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                next_student = Some(go_to(1));
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                next_student = Some(go_to(-1));
            }
        }
        ui.add_space(10.0);

        // La grille.
        let mut clicked = None;
        let footer = 70.0;
        // Place réservée à la barre de défilement, pour qu'elle ne morde pas
        // sur la dernière colonne ; l'en-tête reste visible en défilant.
        let width = ui.available_width() - 14.0;
        Self::paint_rubric_grid(ui, &rubric, &choices, width, true);
        egui::ScrollArea::vertical()
            .id_salt("rubric_grid")
            .max_height((ui.available_height() - footer).max(160.0))
            .show(ui, |ui| {
                clicked = Self::paint_rubric_grid(ui, &rubric, &choices, width, false);
            });

        // Note.
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} critère{} évalué{} sur {}",
                    rubric.evaluated(&choices),
                    if rubric.evaluated(&choices) > 1 {
                        "s"
                    } else {
                        ""
                    },
                    if rubric.evaluated(&choices) > 1 {
                        "s"
                    } else {
                        ""
                    },
                    rubric.criteria.len()
                ))
                .color(theme::muted(dark)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Self::accent_button(ui, "Élève suivant  ▶") {
                    next_student = Some(go_to(1));
                }
                ui.add_space(16.0);
                ui.label(
                    RichText::new(match score {
                        Some(score) => format!("{}/{max}", format_score(score)),
                        None => format!("—/{max}"),
                    })
                    .size(30.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
                );
            });
        });

        if let Some((criterion, level)) = clicked {
            self.push_undo_snapshot();
            if let Some(grade) = self
                .current_mut()
                .and_then(|c| c.grades.get_mut(grade_index))
            {
                grade.toggle_rubric_level(student_id, criterion, level);
            }
            save(&self.data);
        }
        if let Some(id) = next_student {
            self.rubric_eval = Some((grade_index, id));
        }
        if close {
            self.rubric_eval = None;
            self.rubric_editor = None;
        }
    }

    /// Dessine la grille ; renvoie la case touchée (critère, niveau).
    fn paint_rubric_grid(
        ui: &mut egui::Ui,
        rubric: &Rubric,
        choices: &[Option<usize>],
        width: f32,
        header: bool,
    ) -> Option<(usize, usize)> {
        let levels = rubric.levels.len().max(1);
        let gap = 6.0;
        let first = (width * 0.22).clamp(140.0, 260.0);
        let column = ((width - first - gap * levels as f32) / levels as f32).max(80.0);
        let cell_x = |left: f32, i: usize| left + first + gap + i as f32 * (column + gap);
        let counts = rubric.level_counts(choices);

        // En-tête : les niveaux et, en coin, combien de critères y sont.
        if !header {
            return Self::paint_rubric_rows(ui, rubric, choices, width, first, column);
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 62.0), egui::Sense::hover());
        let painter = ui.painter_at(rect.expand(1.0));
        for (i, level) in rubric.levels.iter().enumerate() {
            let cell = egui::Rect::from_min_size(
                Pos2::new(cell_x(rect.left(), i), rect.top()),
                Vec2::new(column, rect.height()),
            );
            painter.rect_filled(cell, 6.0, level_color(i, levels));
            let galley =
                centered_galley(ui, &level.label, theme::bold_font(17.0), INK, column - 24.0);
            paint_centered(&painter, cell, galley);
            if counts[i] > 0 {
                painter.text(
                    cell.right_bottom() + Vec2::new(-8.0, -5.0),
                    egui::Align2::RIGHT_BOTTOM,
                    counts[i].to_string(),
                    theme::bold_font(15.0),
                    INK,
                );
            }
        }
        ui.add_space(gap);
        None
    }

    fn paint_rubric_rows(
        ui: &mut egui::Ui,
        rubric: &Rubric,
        choices: &[Option<usize>],
        width: f32,
        first: f32,
        column: f32,
    ) -> Option<(usize, usize)> {
        let dark = ui.visuals().dark_mode;
        let levels = rubric.levels.len().max(1);
        let gap = 6.0;
        let cell_x = |left: f32, i: usize| left + first + gap + i as f32 * (column + gap);
        let mut clicked = None;
        for (r, criterion) in rubric.criteria.iter().enumerate() {
            let name = centered_galley(
                ui,
                &criterion.name,
                theme::bold_font(16.0),
                INK,
                first - 24.0,
            );
            let descriptors = (0..rubric.levels.len())
                .map(|i| {
                    let text = criterion
                        .descriptors
                        .get(i)
                        .map(String::as_str)
                        .unwrap_or("");
                    let selected = choices.get(r) == Some(&Some(i));
                    let color = if selected { INK } else { theme::text(dark) };
                    centered_galley(ui, text, FontId::proportional(15.0), color, column - 20.0)
                })
                .collect::<Vec<_>>();
            let height = descriptors
                .iter()
                .chain(std::iter::once(&name))
                .map(|g| g.size().y)
                .fold(0.0, f32::max)
                + 30.0;
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(width, height.max(76.0)), egui::Sense::hover());
            let painter = ui.painter_at(rect.expand(1.0));

            let head = egui::Rect::from_min_size(rect.min, Vec2::new(first, rect.height()));
            let head_fill = if dark {
                Color32::from_rgb(52, 50, 72)
            } else {
                Color32::from_rgb(222, 218, 236)
            };
            painter.rect_filled(head, 6.0, head_fill);
            let head_text = if dark {
                Color32::from_rgb(232, 230, 242)
            } else {
                INK
            };
            painter.galley(
                Pos2::new(head.center().x, head.center().y - name.size().y / 2.0),
                name,
                head_text,
            );
            painter.text(
                head.right_bottom() + Vec2::new(-7.0, -4.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("{:.0} %", rubric.weight_percent(r)),
                FontId::proportional(11.0),
                theme::muted(dark),
            );

            for (i, galley) in descriptors.into_iter().enumerate() {
                let cell = egui::Rect::from_min_size(
                    Pos2::new(cell_x(rect.left(), i), rect.top()),
                    Vec2::new(column, rect.height()),
                );
                let response = ui
                    .interact(
                        cell,
                        ui.id().with(("rubric_cell", r, i)),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let selected = choices.get(r) == Some(&Some(i));
                let fill = if selected {
                    level_color(i, levels)
                } else if response.hovered() {
                    theme::hover_fill(dark)
                } else {
                    theme::card_fill(dark)
                };
                painter.rect(
                    cell,
                    6.0,
                    fill,
                    Stroke::new(1.0, theme::border(dark)),
                    egui::StrokeKind::Inside,
                );
                paint_centered(&painter, cell, galley);
                if response.clicked() {
                    clicked = Some((r, i));
                }
            }
            ui.add_space(gap);
        }
        clicked
    }

    /// Modèles de grilles, communs à toutes les classes.
    pub(crate) fn rubric_library_card(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let mut edit = None;
        let mut duplicate = None;
        let mut remove = None;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new("Grilles d'évaluation")
                    .size(17.0)
                    .family(theme::bold())
                    .color(theme::text(dark)),
            );
            ui.label(
                RichText::new(
                    "Des critères pondérés et des niveaux : en évaluant, on touche une case par critère et la note se calcule. \
                     Communes à toutes vos classes ; modifier une grille ne change pas les évaluations déjà créées.",
                )
                .size(12.0)
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            for (index, rubric) in self.data.rubrics.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&rubric.name)
                            .family(theme::bold())
                            .color(theme::text(dark)),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{} critère{} • {}",
                            rubric.criteria.len(),
                            if rubric.criteria.len() > 1 { "s" } else { "" },
                            rubric
                                .levels
                                .iter()
                                .map(|l| l.label.as_str())
                                .collect::<Vec<_>>()
                                .join(" / ")
                        ))
                        .size(12.0)
                        .color(theme::muted(dark)),
                    );
                    if ui.small_button("Modifier").clicked() {
                        edit = Some(index);
                    }
                    if ui.small_button("Dupliquer").clicked() {
                        duplicate = Some(index);
                    }
                    if ui.small_button("Supprimer").clicked() {
                        remove = Some(index);
                    }
                });
            }
            if self.data.rubrics.is_empty() {
                ui.label(RichText::new("Aucune grille pour l'instant.").color(theme::muted(dark)));
            }
            ui.add_space(6.0);
            if ui.button("+ Nouvelle grille").clicked() {
                self.rubric_editor = Some(RubricEditor {
                    target: RubricTarget::New,
                    draft: Rubric::blank(),
                    locked: false,
                    error: String::new(),
                });
            }
        });
        if let Some(index) = edit {
            if let Some(rubric) = self.data.rubrics.get(index) {
                self.rubric_editor = Some(RubricEditor {
                    target: RubricTarget::Template(index),
                    draft: rubric.clone(),
                    locked: false,
                    error: String::new(),
                });
            }
        }
        if let Some(index) = duplicate {
            if let Some(mut rubric) = self.data.rubrics.get(index).cloned() {
                rubric.name = format!("{} (copie)", rubric.name);
                self.push_undo_snapshot();
                self.data.rubrics.insert(index + 1, rubric);
                save(&self.data);
            }
        }
        if let Some(index) = remove {
            if index < self.data.rubrics.len() {
                self.push_undo_snapshot();
                let removed = self.data.rubrics.remove(index);
                save(&self.data);
                self.rubric_editor = None;
                self.toast(format!(
                    "Grille « {} » supprimée (Annuler pour la récupérer).",
                    removed.name
                ));
            }
        }
        if self
            .rubric_editor
            .as_ref()
            .is_some_and(|e| !matches!(e.target, RubricTarget::Grade(_)))
        {
            ui.add_space(10.0);
            self.rubric_editor_card(ui);
        }
    }

    fn rubric_editor_card(&mut self, ui: &mut egui::Ui) {
        let Some(mut editor) = self.rubric_editor.take() else {
            return;
        };
        let dark = ui.visuals().dark_mode;
        let mut close = false;
        let mut submit = false;
        Self::card(ui, |ui| {
            ui.label(
                RichText::new(match editor.target {
                    RubricTarget::New => "Nouvelle grille",
                    RubricTarget::Template(_) => "Modifier la grille",
                    RubricTarget::Grade(_) => "Modifier la grille de cette évaluation",
                })
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
            );
            if editor.locked {
                ui.label(
                    RichText::new(
                        "Des élèves sont déjà évalués : vous pouvez corriger les textes et les poids \
                         (les notes sont recalculées), pas ajouter ni retirer de niveaux ou de critères.",
                    )
                    .size(12.0)
                    .color(theme::warn_text(dark)),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Nom");
                ui.add(
                    egui::TextEdit::singleline(&mut editor.draft.name)
                        .hint_text("Ex. Récitation")
                        .desired_width(280.0),
                );
            });
            ui.add_space(8.0);

            let draft = &mut editor.draft;
            ui.label(RichText::new("Niveaux, du meilleur au plus faible").family(theme::bold()));
            let level_count = draft.levels.len();
            let mut remove_level = None;
            for (i, level) in draft.levels.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let (swatch, _) =
                        ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(swatch, 4.0, level_color(i, level_count));
                    ui.add(egui::TextEdit::singleline(&mut level.label).desired_width(200.0));
                    let mut percent = (level.value * 100.0).round();
                    ui.add(
                        egui::DragValue::new(&mut percent)
                            .range(0.0..=100.0)
                            .speed(1.0)
                            .suffix(" % des points"),
                    );
                    level.value = percent / 100.0;
                    if !editor.locked
                        && level_count > 1
                        && ui
                            .small_button("×")
                            .on_hover_text("Retirer ce niveau")
                            .clicked()
                    {
                        remove_level = Some(i);
                    }
                });
            }
            if let Some(i) = remove_level {
                draft.levels.remove(i);
                for criterion in &mut draft.criteria {
                    if i < criterion.descriptors.len() {
                        criterion.descriptors.remove(i);
                    }
                }
            }
            if !editor.locked
                && draft.levels.len() < MAX_LEVELS
                && ui.small_button("+ Niveau").clicked()
            {
                draft.levels.push(RubricLevel {
                    label: format!("Niveau {}", draft.levels.len() + 1),
                    value: 0.0,
                });
            }
            draft.normalize();

            ui.add_space(10.0);
            ui.label(RichText::new("Critères").family(theme::bold()));
            let total = draft.total_weight();
            let count = draft.criteria.len();
            let level_labels = draft
                .levels
                .iter()
                .map(|l| l.label.clone())
                .collect::<Vec<_>>();
            let mut remove_criterion = None;
            let mut move_up = None;
            let descriptor_width =
                ((ui.available_width() - 20.0) / level_labels.len().max(1) as f32 - 10.0)
                    .max(120.0);
            for (r, criterion) in draft.criteria.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(theme::subtle_fill(dark))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut criterion.name)
                                    .hint_text("Nom du critère")
                                    .desired_width(240.0),
                            );
                            ui.label("Poids");
                            ui.add(
                                egui::DragValue::new(&mut criterion.weight)
                                    .range(0.0..=100.0)
                                    .speed(1.0),
                            );
                            let share = if total > 0.0 {
                                criterion.weight.max(0.0) / total * 100.0
                            } else {
                                0.0
                            };
                            ui.label(
                                RichText::new(format!("= {share:.0} % de la note"))
                                    .color(theme::muted(dark)),
                            );
                            if !editor.locked {
                                if r > 0 && ui.small_button("↑").on_hover_text("Monter").clicked()
                                {
                                    move_up = Some(r);
                                }
                                if r + 1 < count
                                    && ui.small_button("↓").on_hover_text("Descendre").clicked()
                                {
                                    move_up = Some(r + 1);
                                }
                                if count > 1
                                    && ui
                                        .small_button("×")
                                        .on_hover_text("Retirer ce critère")
                                        .clicked()
                                {
                                    remove_criterion = Some(r);
                                }
                            }
                        });
                        ui.horizontal_top(|ui| {
                            for (i, descriptor) in criterion.descriptors.iter_mut().enumerate() {
                                ui.add(
                                    egui::TextEdit::multiline(descriptor)
                                        .hint_text(&level_labels[i])
                                        .desired_rows(2)
                                        .desired_width(descriptor_width),
                                );
                            }
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some(r) = remove_criterion {
                draft.criteria.remove(r);
            }
            if let Some(r) = move_up {
                draft.criteria.swap(r - 1, r);
            }
            if !editor.locked && ui.small_button("+ Critère").clicked() {
                draft.criteria.push(crate::rubric::Criterion {
                    name: String::new(),
                    weight: 10.0,
                    descriptors: vec![String::new(); draft.levels.len()],
                });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if Self::accent_button(ui, "Enregistrer la grille") {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    close = true;
                }
            });
            if !editor.error.is_empty() {
                ui.colored_label(Color32::from_rgb(190, 67, 67), &editor.error);
            }
        });

        if submit {
            editor.draft.name = editor.draft.name.trim().to_owned();
            match editor.draft.check() {
                Err(error) => editor.error = error,
                Ok(()) => {
                    self.push_undo_snapshot();
                    let draft = editor.draft.clone();
                    match editor.target {
                        RubricTarget::New => self.data.rubrics.push(draft),
                        RubricTarget::Template(index) => {
                            if let Some(slot) = self.data.rubrics.get_mut(index) {
                                *slot = draft;
                            }
                        }
                        RubricTarget::Grade(index) => {
                            if let Some(grade) =
                                self.current_mut().and_then(|c| c.grades.get_mut(index))
                            {
                                grade.rubric = Some(draft);
                                grade.refresh_rubric_scores();
                            }
                        }
                    }
                    save(&self.data);
                    self.toast("Grille enregistrée.");
                    close = true;
                }
            }
        }
        if !close {
            self.rubric_editor = Some(editor);
        }
    }
}

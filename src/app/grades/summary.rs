//! Statistiques et appréciations de la période, repliées sous le tableau, et
//! vue « Par évaluation ».

use super::*;

/// Appréciations en cours de rédaction.
#[derive(Default)]
pub(super) struct Appreciations {
    pub(super) period: String,
    /// Élève choisi (le premier de la classe par défaut).
    student: Option<u64>,
    /// Texte en cours pour chaque élève, chargé depuis la période affichée.
    texts: HashMap<u64, String>,
    /// Période dont `texts` est la copie.
    loaded: Option<String>,
    /// L'instantané qui permet d'annuler est pris pour la rédaction en cours.
    recorded: bool,
}

impl Appreciations {
    pub(super) fn reload(&mut self) {
        self.loaded = None;
        self.recorded = false;
    }

    pub(super) fn unsaved(&self) -> bool {
        self.recorded
    }

    pub(super) fn rename_period(&mut self, name: &str) {
        self.period = name.to_owned();
        if self.loaded.is_some() {
            self.loaded = Some(name.to_owned());
        }
    }
}

fn comma(value: f32) -> String {
    format!("{value:.2}").replace('.', ",")
}

/// Moyenne, médiane, écart et répartition des notes de la période.
pub(super) fn grades_stats(ui: &mut egui::Ui, view: &View) {
    let Some(s) = &view.summary else {
        return;
    };
    let hint = format!("médiane {}", comma(s.median));
    widgets::fold(ui, "gradebook_stats", "Statistiques", &hint, |ui| {
        let dark = ui.visuals().dark_mode;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(250.0);
                ui.spacing_mut().interact_size.y = 18.0;
                egui::Grid::new("stats_values")
                    .num_columns(2)
                    .spacing([28.0, 10.0])
                    .show(ui, |ui| {
                        for (label, value) in [
                            ("Notes comptées", s.count.to_string()),
                            ("Moyenne des notes", comma(s.mean)),
                            ("Médiane", comma(s.median)),
                            ("Écart-type", comma(s.stddev)),
                            ("La plus basse", comma(s.min)),
                            ("La plus haute", comma(s.max)),
                        ] {
                            ui.label(RichText::new(label).color(theme::muted(dark)));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.label(RichText::new(value).family(theme::bold())),
                            );
                            ui.end_row();
                        }
                    });
            });
            ui.add_space(48.0);
            histogram(ui, &s.bins);
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Toutes les notes sont ramenées sur 20 ; les coefficients n’entrent que dans \
                 les moyennes du tableau.",
            )
            .size(13.0)
            .color(theme::muted(dark)),
        );
    });
}

/// Nombre de notes par tranche de quatre points, de 0 à 20.
fn histogram(ui: &mut egui::Ui, bins: &[usize; 5]) {
    const BAR: f32 = 24.0;
    const STEP: f32 = 64.0;
    const PLOT: f32 = 112.0;
    let dark = ui.visuals().dark_mode;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(STEP * bins.len() as f32, PLOT + 44.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    let base = rect.top() + 20.0 + PLOT;
    let most = bins.iter().copied().max().unwrap_or(0).max(1) as f32;
    for (k, count) in bins.iter().enumerate() {
        let column = egui::Rect::from_min_max(
            Pos2::new(rect.left() + k as f32 * STEP, rect.top()),
            Pos2::new(rect.left() + (k + 1) as f32 * STEP, rect.bottom()),
        );
        let range = format!("{} à {}", 4 * k, 4 * k + 4);
        let hovered = ui
            .interact(column, ui.id().with(("histogram", k)), egui::Sense::hover())
            .on_hover_text(format!(
                "{count} note{} de {range} sur 20",
                if *count > 1 { "s" } else { "" }
            ))
            .hovered();
        let height = *count as f32 / most * PLOT;
        if *count > 0 {
            let bar = egui::Rect::from_min_max(
                Pos2::new(column.center().x - BAR / 2.0, base - height.max(2.0)),
                Pos2::new(column.center().x + BAR / 2.0, base),
            );
            let ink = theme::accent(dark);
            let ink = if hovered {
                theme::mix(ink, theme::text(dark), 0.2)
            } else {
                ink
            };
            painter.rect_filled(
                bar,
                CornerRadius {
                    nw: 4,
                    ne: 4,
                    sw: 0,
                    se: 0,
                },
                ink,
            );
        }
        painter.text(
            Pos2::new(column.center().x, base - height - 5.0),
            egui::Align2::CENTER_BOTTOM,
            count.to_string(),
            theme::bold_font(13.0),
            theme::text(dark),
        );
        painter.text(
            Pos2::new(column.center().x, base + 8.0),
            egui::Align2::CENTER_TOP,
            range,
            FontId::proportional(13.0),
            theme::muted(dark),
        );
    }
    painter.hline(
        rect.x_range(),
        base + 0.5,
        Stroke::new(1.0, theme::control_stroke(dark)),
    );
}

impl ClasseFacileApp {
    /// Une appréciation par élève pour la période affichée, enregistrée quand
    /// on quitte le champ.
    pub(super) fn appreciations_section(&mut self, ui: &mut egui::Ui, view: &View) {
        // Sur l'année entière, la période se choisit dans la section.
        let whole_year = !view.periods.contains(&self.selected_period);
        if !whole_year {
            self.grades.notes.period = self.selected_period.clone();
        } else if !view.periods.contains(&self.grades.notes.period) {
            self.grades.notes.period = self.period_for_new_grade();
        }
        self.load_appreciations(view);
        let (written, total) = (
            view.students
                .iter()
                .filter(|s| {
                    let text = self.grades.notes.texts.get(&s.id);
                    text.is_some_and(|t| !t.trim().is_empty())
                })
                .count(),
            view.students.len(),
        );
        let hint = format!("{written} sur {total}");
        widgets::fold(ui, "gradebook_notes", "Appréciations", &hint, |ui| {
            self.appreciation_editor(ui, view, whole_year);
        });
    }

    fn appreciation_editor(&mut self, ui: &mut egui::Ui, view: &View, choose_period: bool) {
        let notes = &mut self.grades.notes;
        let at = notes
            .student
            .and_then(|id| view.students.iter().position(|s| s.id == id))
            .unwrap_or(0);
        let Some(pupil) = view.students.get(at) else {
            return;
        };
        let mut wanted = at;
        ui.horizontal(|ui| {
            if choose_period {
                let period = &mut notes.period;
                gradebook::period_combo(ui, "appreciation_period", period, &view.periods, 170.0);
            }
            ui.spacing_mut().item_spacing.x = 4.0;
            egui::ComboBox::from_id_salt("appreciation_student")
                .width(240.0)
                .selected_text(&pupil.name)
                .show_ui(ui, |ui| {
                    for (k, s) in view.students.iter().enumerate() {
                        ui.selectable_value(&mut wanted, k, &s.name);
                    }
                });
            ui.add_enabled_ui(at > 0, |ui| {
                if widgets::icon_button(ui, Icon::ChevronLeft, "Élève précédent").clicked() {
                    wanted = at - 1;
                }
            });
            ui.add_enabled_ui(at + 1 < view.students.len(), |ui| {
                if widgets::icon_button(ui, Icon::ChevronRight, "Élève suivant").clicked() {
                    wanted = at + 1;
                }
            });
        });
        self.load_appreciations(view);
        let notes = &mut self.grades.notes;
        let text = notes.texts.entry(pupil.id).or_default();
        // Un historique de frappe par élève : Ctrl+Z ne ramène pas
        // l'appréciation d'un autre.
        let id = egui::Id::new(("appreciation", pupil.id, &notes.period));
        let field = ui.add(
            egui::TextEdit::multiline(text)
                .id(id)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(12, 10))
                .hint_text(format!("Appréciation de {}…", pupil.name)),
        );
        let typed = text.clone();
        notes.student = view.students.get(wanted).map(|s| s.id);
        if field.lost_focus() || field.changed() {
            let period = notes.period.clone();
            self.keep_appreciation(pupil.id, &period, typed, field.lost_focus());
        }
    }

    /// Reporte le texte dans les données au fil de la frappe ; `done` : la
    /// rédaction est finie, on écrit sur le disque.
    fn keep_appreciation(&mut self, student: u64, period: &str, text: String, done: bool) {
        let before = self
            .current()
            .and_then(|c| c.appreciation_for(student, period))
            .map_or("", |a| a.text.as_str());
        if before != text {
            // Un seul pas en arrière par appréciation rédigée.
            if !self.grades.notes.recorded {
                self.push_undo_snapshot();
                self.grades.notes.recorded = true;
            }
            if let Some(class) = self.current_mut() {
                grading::set_appreciation(class, student, period, text);
            }
        }
        if done && self.grades.notes.recorded {
            self.grades.notes.recorded = false;
            save(&self.data);
        }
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

    /// Vue « Par évaluation » : une carte par évaluation de la période, la
    /// plus récente en premier.
    pub(super) fn grade_cards(&mut self, ui: &mut egui::Ui, view: &View, req: &mut Requests) {
        for index in view.shown.iter().rev() {
            let Some(column) = view.grades.get(*index) else {
                continue;
            };
            Self::card(ui, |ui| {
                ui.set_width(ui.available_width());
                grade_card(ui, column, view, req);
            });
            ui.add_space(8.0);
        }
    }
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
                    "{}, {}, sur {}, coefficient {}",
                    column.period,
                    if column.date.is_empty() {
                        "sans date".to_owned()
                    } else {
                        format!("le {}", column.date)
                    },
                    format_score(column.max),
                    format_score(column.coefficient),
                ))
                .size(13.0)
                .color(theme::muted(dark)),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Supprimer…").clicked() {
                req.delete = Some(column.index);
            }
            if ui
                .button("Modifier")
                .on_hover_text("Modifier cette évaluation et ses notes")
                .clicked()
            {
                req.edit = Some(column.index);
            }
            if column.rubric && ui.button("Évaluer avec la grille").clicked() {
                req.eval = Some((column.index, None));
            }
            // ABS et DISP ne sont pas des notes ; NR compte 0.
            let graded = column
                .cells
                .iter()
                .filter(|c| !matches!(c.as_str(), "" | "ABS" | "DISP"))
                .count();
            ui.label(
                RichText::new(format!(
                    "{graded} noté{} sur {}",
                    if graded > 1 { "s" } else { "" },
                    view.students.len()
                ))
                .color(theme::muted(dark)),
            );
        });
    });
    ui.add_space(8.0);
    marks_in_columns(ui, column, view);
}

/// Place de chaque élève quand la classe se range en autant de colonnes que la
/// largeur en permet, une ligne de hauteur `line` par élève.
pub(super) fn in_columns(
    ui: &mut egui::Ui,
    count: usize,
    line: f32,
) -> impl Fn(usize) -> egui::Rect + use<> {
    const GAP: f32 = 40.0;
    let width = ui.available_width();
    let columns = ((width + GAP) / (220.0 + GAP)).floor().max(1.0) as usize;
    let lines = count.div_ceil(columns).max(1);
    let each = (width + GAP) / columns as f32 - GAP;
    let (area, _) =
        ui.allocate_exact_size(Vec2::new(width, line * lines as f32), egui::Sense::hover());
    move |k| {
        let left = area.left() + (k / lines) as f32 * (each + GAP);
        let top = area.top() + (k % lines) as f32 * line;
        egui::Rect::from_min_size(Pos2::new(left, top), Vec2::new(each, line))
    }
}

/// Nom d'un élève au milieu de sa ligne, coupé avant les `end` derniers points.
pub(super) fn pupil_name(ui: &egui::Ui, name: &str, line: egui::Rect, end: f32) {
    let ink = theme::text(ui.visuals().dark_mode);
    let font = FontId::proportional(14.0);
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(line.width() - end);
    let name = ui.painter().layout_job(job);
    let at = Pos2::new(line.left(), line.center().y - name.size().y / 2.0);
    ui.painter().galley(at, name, ink);
}

/// Note d'un élève, au bout de sa ligne.
pub(super) fn pupil_mark(ui: &egui::Ui, mark: &str, line: egui::Rect) {
    let dark = ui.visuals().dark_mode;
    let (shown, ink) = match mark {
        "" => ("–", theme::muted(dark)),
        "ABS" => ("abs.", theme::muted(dark)),
        "DISP" => ("disp.", theme::muted(dark)),
        "NR" => ("NR", theme::urgent(dark)),
        score => (score, theme::text(dark)),
    };
    ui.painter().text(
        line.right_center(),
        egui::Align2::RIGHT_CENTER,
        shown,
        theme::bold_font(14.0),
        ink,
    );
}

/// Les élèves et leur note.
fn marks_in_columns(ui: &mut egui::Ui, column: &Column, view: &View) {
    let place = in_columns(ui, view.students.len(), 28.0);
    for (k, (student, cell)) in view.students.iter().zip(&column.cells).enumerate() {
        pupil_name(ui, &student.name, place(k), 50.0);
        pupil_mark(ui, cell, place(k));
    }
}

//! Carnet de notes en tableau : onglets colorés, colonne de moyenne figée,
//! cases colorées selon la note, saisie directe au clavier.

use super::*;

const ROW: f32 = 30.0;
const HEAD: f32 = 64.0;
const SUB: f32 = 24.0;
const FOOT: f32 = 36.0;
const NUM: f32 = 28.0;
const NAME: f32 = 196.0;
const AVG: f32 = 92.0;
const COL: f32 = 104.0;

/// Tous les trimestres réunis (valeur historique de `selected_period`).
pub(crate) const ALL_TABS: &str = "Tous les trimestres";

/// Couleurs des onglets, dans l'ordre.
const TAB_COLORS: [Color32; 8] = [
    Color32::from_rgb(67, 160, 71),
    Color32::from_rgb(174, 213, 129),
    Color32::from_rgb(239, 132, 44),
    Color32::from_rgb(244, 190, 70),
    Color32::from_rgb(220, 50, 47),
    Color32::from_rgb(226, 105, 105),
    Color32::from_rgb(126, 87, 194),
    Color32::from_rgb(91, 186, 214),
];

pub(crate) fn tab_color(index: usize) -> Color32 {
    TAB_COLORS[index % TAB_COLORS.len()]
}

fn text_on(fill: Color32) -> Color32 {
    let luminance = 0.299 * fill.r() as f32 + 0.587 * fill.g() as f32 + 0.114 * fill.b() as f32;
    if luminance > 160.0 {
        INK
    } else {
        Color32::WHITE
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum SheetSort {
    /// Ordre de la liste de classe.
    #[default]
    Class,
    Name,
    Average,
    Column(usize),
}

/// Case en cours de saisie.
pub(crate) struct CellEdit {
    pub(crate) grade: usize,
    pub(crate) student: u64,
    pub(crate) text: String,
    original: String,
    /// Première image : prendre le focus et tout sélectionner.
    fresh: bool,
}

#[derive(Default)]
pub(crate) struct SheetRequests {
    pub(crate) edit: Option<usize>,
    pub(crate) delete: Option<usize>,
    pub(crate) eval: Option<(usize, Option<u64>)>,
    pub(crate) pronote: Option<usize>,
}

struct Column {
    index: usize,
    title: String,
    date: String,
    max: f32,
    coefficient: f32,
    rubric: bool,
    color: Color32,
    cells: Vec<(Option<f32>, Option<Mark>)>,
}

struct Row {
    id: u64,
    number: usize,
    name: String,
    photo: Option<String>,
}

#[derive(Clone, Copy)]
enum Move {
    Down,
    Up,
    Right,
    Left,
}

fn mean(values: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = values.fold((0.0, 0usize), |(s, c), v| (s + v, c + 1));
    (count > 0).then(|| sum / count as f32)
}

fn fmt2(value: f32) -> String {
    format!("{value:.2}").replace('.', ",")
}

impl ClasseFacileApp {
    /// Onglets du carnet : un par période, plus « Tout ».
    pub(crate) fn gradebook_tabs(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let periods = self
            .current()
            .map(|c| c.periods.clone())
            .unwrap_or_default();
        let counts = self
            .current()
            .map(|c| {
                periods
                    .iter()
                    .map(|p| c.grades.iter().filter(|g| &g.period == p).count())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut rename = None;
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let all = self.selected_period == ALL_TABS;
            if ui
                .add(
                    egui::Button::new(RichText::new("Tout").family(theme::bold()).color(if all {
                        Color32::WHITE
                    } else {
                        theme::text(dark)
                    }))
                    .fill(if all { INK } else { theme::subtle_fill(dark) })
                    .corner_radius(8)
                    .min_size(Vec2::new(0.0, 32.0)),
                )
                .on_hover_text("Toutes les évaluations de l'année")
                .clicked()
            {
                self.selected_period = ALL_TABS.into();
            }
            for (i, period) in periods.iter().enumerate() {
                let fill = tab_color(i);
                let selected = &self.selected_period == period;
                let response = ui
                    .add(
                        egui::Button::new(
                            RichText::new(period)
                                .family(theme::bold())
                                .color(text_on(fill)),
                        )
                        .fill(fill)
                        .stroke(if selected {
                            Stroke::new(2.5, theme::text(dark))
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(8)
                        .min_size(Vec2::new(0.0, 32.0)),
                    )
                    .on_hover_text(format!(
                        "{} évaluation{} — clic droit pour renommer",
                        counts[i],
                        if counts[i] > 1 { "s" } else { "" }
                    ));
                if response.clicked() {
                    self.selected_period = period.clone();
                    self.grade_period = period.clone();
                }
                response.context_menu(|ui| {
                    if ui.button("Renommer l'onglet").clicked() {
                        rename = Some(period.clone());
                        ui.close();
                    }
                    let empty = counts[i] == 0;
                    if ui
                        .add_enabled(empty, egui::Button::new("Supprimer l'onglet"))
                        .on_disabled_hover_text(
                            "Seul un onglet sans évaluation peut être supprimé.",
                        )
                        .clicked()
                    {
                        remove = Some(period.clone());
                        ui.close();
                    }
                });
            }
            if ui
                .add(egui::Button::new(RichText::new("+").size(18.0)).min_size(Vec2::splat(32.0)))
                .on_hover_text("Nouvel onglet (Grammaire T1, Fluence, Écriture…)")
                .clicked()
            {
                self.tab_draft = Some((None, String::new()));
            }
        });
        if let Some(old) = rename {
            self.tab_draft = Some((Some(old.clone()), old));
        }
        if let Some(name) = remove {
            self.push_undo_snapshot();
            if let Some(class) = self.current_mut() {
                class.remove_period(&name);
            }
            if self.selected_period == name {
                self.selected_period = ALL_TABS.into();
            }
            save(&self.data);
        }
        let mut close = false;
        if let Some((old, text)) = &mut self.tab_draft {
            let old = old.clone();
            let mut submit = false;
            ui.horizontal(|ui| {
                ui.label(if old.is_some() {
                    "Nouveau nom"
                } else {
                    "Nom de l'onglet"
                });
                let response = ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text("Ex. Grammaire T1")
                        .desired_width(200.0),
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                if ui.button("Valider").clicked() {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    close = true;
                }
            });
            if submit {
                let name = text.trim().to_owned();
                let exists = periods.contains(&name);
                if name.is_empty() || (exists && old.as_deref() != Some(name.as_str())) {
                    self.toast("Choisissez un nom d'onglet qui n'existe pas déjà.");
                } else {
                    self.push_undo_snapshot();
                    if let Some(class) = self.current_mut() {
                        match &old {
                            Some(old) => {
                                class.rename_period(old, &name);
                            }
                            None => class.periods.push(name.clone()),
                        }
                    }
                    if old.is_none() || old.as_deref() == Some(self.selected_period.as_str()) {
                        self.selected_period = name.clone();
                    }
                    if old.as_deref() == Some(self.grade_period.as_str()) || old.is_none() {
                        self.grade_period = name.clone();
                    }
                    if old.as_deref() == Some(self.appreciation_period.as_str()) {
                        self.appreciation_period = name.clone();
                    }
                    save(&self.data);
                    close = true;
                }
            }
        }
        if close {
            self.tab_draft = None;
        }
    }

    /// Le tableau des notes de l'onglet choisi.
    pub(crate) fn gradebook_sheet(&mut self, ui: &mut egui::Ui) -> SheetRequests {
        let dark = ui.visuals().dark_mode;
        let mut requests = SheetRequests::default();
        let tab = self.selected_period.clone();
        let order = self.data.student_order;
        let Some(class) = self.current() else {
            return requests;
        };
        let rows = class
            .students
            .iter()
            .enumerate()
            .map(|(i, s)| Row {
                id: s.id,
                number: i + 1,
                name: s.display_name(order),
                photo: s.photo.clone(),
            })
            .collect::<Vec<_>>();
        let columns = class
            .grades
            .iter()
            .enumerate()
            .filter(|(_, g)| tab == ALL_TABS || g.period == tab)
            .map(|(index, g)| Column {
                index,
                title: g.title.clone(),
                date: g.date.clone(),
                max: g.max,
                coefficient: g.coefficient,
                rubric: g.rubric.is_some(),
                color: tab_color(
                    class
                        .periods
                        .iter()
                        .position(|p| p == &g.period)
                        .unwrap_or(0),
                ),
                cells: rows
                    .iter()
                    .map(|r| (g.score_for(r.id), g.mark_for(r.id)))
                    .collect(),
            })
            .collect::<Vec<_>>();
        let tab_fill = class
            .periods
            .iter()
            .position(|p| p == &tab)
            .map(tab_color)
            .unwrap_or(INK);
        if rows.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Ajoutez des élèves (page Élèves) pour saisir leurs notes.")
                        .color(theme::muted(dark)),
                );
            });
            return requests;
        }

        let averages = (0..rows.len())
            .map(|r| {
                weighted_average_20(columns.iter().map(|c| (c.cells[r].0, c.max, c.coefficient)))
            })
            .collect::<Vec<_>>();
        let mut order = (0..rows.len()).collect::<Vec<_>>();
        match self.sheet_sort {
            SheetSort::Class => {}
            SheetSort::Name => order.sort_by(|a, b| {
                crate::library::normalize(&rows[*a].name)
                    .cmp(&crate::library::normalize(&rows[*b].name))
            }),
            SheetSort::Average => order.sort_by(|a, b| {
                averages[*b]
                    .unwrap_or(-1.0)
                    .total_cmp(&averages[*a].unwrap_or(-1.0))
            }),
            SheetSort::Column(index) => {
                if let Some(column) = columns.iter().find(|c| c.index == index) {
                    order.sort_by(|a, b| {
                        column.cells[*b]
                            .0
                            .unwrap_or(-1.0)
                            .total_cmp(&column.cells[*a].0.unwrap_or(-1.0))
                    });
                } else {
                    self.sheet_sort = SheetSort::Class;
                }
            }
        }

        // Clavier pendant la saisie : on prend les touches avant la zone de texte.
        let mut moving = None;
        let mut cancel = false;
        if self.sheet_edit.is_some() {
            ui.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::NONE, Key::Enter)
                    || i.consume_key(Modifiers::NONE, Key::ArrowDown)
                {
                    moving = Some(Move::Down);
                } else if i.consume_key(Modifiers::NONE, Key::ArrowUp)
                    || i.consume_key(Modifiers::SHIFT, Key::Enter)
                {
                    moving = Some(Move::Up);
                } else if i.consume_key(Modifiers::NONE, Key::Tab) {
                    moving = Some(Move::Right);
                } else if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                    moving = Some(Move::Left);
                } else if i.consume_key(Modifiers::NONE, Key::Escape) {
                    cancel = true;
                }
            });
        }

        let total_h = HEAD + SUB + ROW * rows.len() as f32 + FOOT;
        let mut clicked_cell: Option<(usize, u64)> = None;
        let mut lost_focus = false;
        let stripe = theme::subtle_fill(dark);
        let card = theme::card_fill(dark);
        let border = theme::border(dark);
        let text = theme::text(dark);
        let muted = theme::muted(dark);

        egui::Frame::new()
            .fill(card)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    // Partie figée : numéros, élèves, moyenne.
                    let (left, _) = ui.allocate_exact_size(
                        Vec2::new(NUM + NAME + AVG, total_h),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter_at(left);
                    let names_head = egui::Rect::from_min_size(
                        left.min,
                        Vec2::new(NUM + NAME, HEAD + SUB),
                    );
                    let names_resp = ui
                        .interact(names_head, ui.id().with("sheet_sort_names"), egui::Sense::click())
                        .on_hover_text("Trier : liste de classe ↔ ordre alphabétique");
                    if names_resp.clicked() {
                        self.sheet_sort = if self.sheet_sort == SheetSort::Name {
                            SheetSort::Class
                        } else {
                            SheetSort::Name
                        };
                    }
                    painter.text(
                        names_head.left_bottom() + Vec2::new(8.0, -6.0),
                        egui::Align2::LEFT_BOTTOM,
                        match self.sheet_sort {
                            SheetSort::Name => format!("{} élèves  •  A→Z", rows.len()),
                            _ => format!("{} élèves", rows.len()),
                        },
                        theme::bold_font(14.0),
                        text,
                    );
                    let avg_head = egui::Rect::from_min_size(
                        left.min + Vec2::new(NUM + NAME, 0.0),
                        Vec2::new(AVG, HEAD + SUB),
                    );
                    painter.rect_filled(
                        avg_head.shrink2(Vec2::new(2.0, 0.0)),
                        egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 },
                        tab_fill,
                    );
                    let avg_title = if tab == ALL_TABS {
                        "Moyenne\nannuelle".to_owned()
                    } else {
                        format!("Moyenne\n{tab}")
                    };
                    let galley = ui.fonts_mut(|f| {
                        let mut job = egui::text::LayoutJob::simple(
                            avg_title,
                            theme::bold_font(13.0),
                            text_on(tab_fill),
                            AVG - 10.0,
                        );
                        job.halign = egui::Align::Center;
                        f.layout_job(job)
                    });
                    painter.galley(
                        Pos2::new(avg_head.center().x, avg_head.top() + 12.0),
                        galley,
                        text_on(tab_fill),
                    );
                    painter.text(
                        Pos2::new(avg_head.center().x, avg_head.bottom() - 5.0),
                        egui::Align2::CENTER_BOTTOM,
                        if self.sheet_sort == SheetSort::Average {
                            "/20  ▼"
                        } else {
                            "/20"
                        },
                        FontId::proportional(13.0),
                        text_on(tab_fill),
                    );
                    if ui
                        .interact(avg_head, ui.id().with("sheet_sort_avg"), egui::Sense::click())
                        .on_hover_text("Trier par moyenne (décroissante)")
                        .clicked()
                    {
                        self.sheet_sort = if self.sheet_sort == SheetSort::Average {
                            SheetSort::Class
                        } else {
                            SheetSort::Average
                        };
                    }

                    for (line, &r) in order.iter().enumerate() {
                        let row = &rows[r];
                        let top = left.top() + HEAD + SUB + line as f32 * ROW;
                        let band = egui::Rect::from_min_size(
                            Pos2::new(left.left(), top),
                            Vec2::new(NUM + NAME, ROW),
                        );
                        if line % 2 == 1 {
                            painter.rect_filled(band, 0.0, stripe);
                        }
                        painter.text(
                            Pos2::new(left.left() + NUM - 6.0, band.center().y),
                            egui::Align2::RIGHT_CENTER,
                            row.number.to_string(),
                            FontId::proportional(11.0),
                            muted,
                        );
                        let photo = egui::Rect::from_center_size(
                            Pos2::new(left.left() + NUM + 14.0, band.center().y),
                            Vec2::splat(24.0),
                        );
                        let path = row.photo.clone();
                        // Enfant hors mise en page : ne décale pas le tableau.
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(photo));
                        self.show_photo(&mut child, path.as_deref(), 24.0);
                        let name = ui.fonts_mut(|f| {
                            f.layout_job(egui::text::LayoutJob {
                                wrap: egui::text::TextWrapping::truncate_at_width(NAME - 40.0),
                                ..egui::text::LayoutJob::simple_singleline(
                                    row.name.clone(),
                                    FontId::proportional(15.0),
                                    text,
                                )
                            })
                        });
                        painter.galley(
                            Pos2::new(left.left() + NUM + 32.0, band.center().y - name.size().y / 2.0),
                            name,
                            text,
                        );
                        let cell = egui::Rect::from_min_size(
                            Pos2::new(left.left() + NUM + NAME, top),
                            Vec2::new(AVG, ROW),
                        )
                        .shrink2(Vec2::new(2.0, 1.0));
                        match averages[r] {
                            Some(avg) => {
                                painter.rect_filled(cell, 0.0, sheet_color(avg));
                                painter.text(
                                    cell.center(),
                                    egui::Align2::CENTER_CENTER,
                                    fmt2(avg),
                                    theme::bold_font(16.0),
                                    INK,
                                );
                            }
                            None => {
                                painter.text(
                                    cell.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "—",
                                    FontId::proportional(14.0),
                                    muted,
                                );
                            }
                        }
                    }
                    let foot_top = left.top() + HEAD + SUB + ROW * rows.len() as f32;
                    painter.line_segment(
                        [
                            Pos2::new(left.left(), foot_top),
                            Pos2::new(left.right(), foot_top),
                        ],
                        Stroke::new(1.5, text),
                    );
                    painter.text(
                        Pos2::new(left.left() + NUM + NAME - 8.0, foot_top + FOOT / 2.0),
                        egui::Align2::RIGHT_CENTER,
                        "Moyenne de la classe",
                        FontId::proportional(12.0),
                        muted,
                    );
                    if let Some(class_mean) = mean(averages.iter().flatten().copied()) {
                        painter.text(
                            Pos2::new(left.left() + NUM + NAME + AVG / 2.0, foot_top + FOOT / 2.0),
                            egui::Align2::CENTER_CENTER,
                            fmt2(class_mean),
                            theme::bold_font(17.0),
                            text,
                        );
                    }

                    // Évaluations : défilent horizontalement.
                    egui::ScrollArea::horizontal()
                        .id_salt(("sheet_columns", &tab))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let width = (COL * columns.len() as f32).max(ui.available_width());
                            let (area, _) = ui.allocate_exact_size(
                                Vec2::new(width, total_h),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter_at(area);
                            if columns.is_empty() {
                                painter.text(
                                    area.left_top() + Vec2::new(24.0, HEAD),
                                    egui::Align2::LEFT_CENTER,
                                    "Aucune évaluation dans cet onglet : « + Évaluation » pour en créer une.",
                                    FontId::proportional(14.0),
                                    muted,
                                );
                            }
                            for (line, _) in order.iter().enumerate() {
                                if line % 2 == 1 {
                                    let top = area.top() + HEAD + SUB + line as f32 * ROW;
                                    painter.rect_filled(
                                        egui::Rect::from_min_size(
                                            Pos2::new(area.left(), top),
                                            Vec2::new(width, ROW),
                                        ),
                                        0.0,
                                        stripe,
                                    );
                                }
                            }
                            for (c, column) in columns.iter().enumerate() {
                                let x = area.left() + c as f32 * COL;
                                let head = egui::Rect::from_min_size(
                                    Pos2::new(x, area.top()),
                                    Vec2::new(COL, HEAD),
                                );
                                painter.rect_filled(
                                    egui::Rect::from_min_size(head.min, Vec2::new(COL - 2.0, 5.0)),
                                    2.0,
                                    column.color,
                                );
                                let title = ui.fonts_mut(|f| {
                                    let mut job = egui::text::LayoutJob::simple(
                                        column.title.clone(),
                                        theme::bold_font(13.0),
                                        text,
                                        COL - 10.0,
                                    );
                                    job.halign = egui::Align::Center;
                                    job.wrap.max_rows = 2;
                                    f.layout_job(job)
                                });
                                painter.galley(
                                    Pos2::new(head.center().x, head.top() + 9.0),
                                    title,
                                    text,
                                );
                                painter.text(
                                    Pos2::new(head.center().x, head.bottom() - 4.0),
                                    egui::Align2::CENTER_BOTTOM,
                                    format!(
                                        "Coef. {}",
                                        crate::model::format_score(column.coefficient)
                                    ),
                                    FontId::proportional(11.0),
                                    muted,
                                );
                                let sub = egui::Rect::from_min_size(
                                    Pos2::new(x, area.top() + HEAD),
                                    Vec2::new(COL, SUB),
                                );
                                painter.text(
                                    sub.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!(
                                        "{} /{}{}",
                                        if column.rubric { "Grille" } else { "Note" },
                                        crate::model::format_score(column.max),
                                        if self.sheet_sort == SheetSort::Column(column.index) {
                                            " ▼"
                                        } else {
                                            ""
                                        }
                                    ),
                                    FontId::proportional(13.0),
                                    text,
                                );
                                painter.line_segment(
                                    [sub.left_bottom(), sub.right_bottom()],
                                    Stroke::new(1.0, border),
                                );
                                let header = ui
                                    .interact(
                                        head.union(sub),
                                        ui.id().with(("sheet_head", column.index)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "{}{}\nClic : modifier • clic droit : plus d'options",
                                        column.title,
                                        if column.date.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" — {}", column.date)
                                        }
                                    ));
                                if header.clicked() {
                                    requests.edit = Some(column.index);
                                }
                                header.context_menu(|ui| {
                                    if ui.button("Modifier l'évaluation").clicked() {
                                        requests.edit = Some(column.index);
                                        ui.close();
                                    }
                                    if column.rubric && ui.button("Évaluer avec la grille").clicked()
                                    {
                                        requests.eval = Some((column.index, None));
                                        ui.close();
                                    }
                                    if ui.button("Copier pour Pronote…").clicked() {
                                        requests.pronote = Some(column.index);
                                        ui.close();
                                    }
                                    if ui.button("Trier par cette note").clicked() {
                                        self.sheet_sort = SheetSort::Column(column.index);
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui.button("Supprimer l'évaluation…").clicked() {
                                        requests.delete = Some(column.index);
                                        ui.close();
                                    }
                                });

                                for (line, &r) in order.iter().enumerate() {
                                    let top = area.top() + HEAD + SUB + line as f32 * ROW;
                                    let cell = egui::Rect::from_min_size(
                                        Pos2::new(x, top),
                                        Vec2::new(COL, ROW),
                                    )
                                    .shrink2(Vec2::new(1.0, 1.0));
                                    let student = rows[r].id;
                                    let editing = self
                                        .sheet_edit
                                        .as_ref()
                                        .is_some_and(|e| e.grade == column.index && e.student == student);
                                    if editing {
                                        let edit = self.sheet_edit.as_mut().expect("en cours");
                                        let fresh = std::mem::take(&mut edit.fresh);
                                        painter.rect(
                                            cell,
                                            0.0,
                                            card,
                                            Stroke::new(2.0, theme::accent(dark)),
                                            egui::StrokeKind::Inside,
                                        );
                                        let mut output = None;
                                        ui.scope_builder(
                                            egui::UiBuilder::new().max_rect(cell.shrink(4.0)),
                                            |ui| {
                                                output = Some(
                                                    egui::TextEdit::singleline(&mut edit.text)
                                                        .horizontal_align(egui::Align::Center)
                                                        .font(theme::bold_font(16.0))
                                                        .frame(egui::Frame::NONE)
                                                        .desired_width(cell.width() - 8.0)
                                                        .show(ui),
                                                );
                                            },
                                        );
                                        if let Some(mut output) = output {
                                            if fresh {
                                                output.response.request_focus();
                                                let len = edit.text.chars().count();
                                                output.state.cursor.set_char_range(Some(
                                                    egui::text::CCursorRange::two(
                                                        egui::text::CCursor::new(0),
                                                        egui::text::CCursor::new(len),
                                                    ),
                                                ));
                                                output.state.store(ui.ctx(), output.response.id);
                                            } else if output.response.lost_focus() {
                                                lost_focus = true;
                                            }
                                        }
                                        continue;
                                    }
                                    let (score, mark) = column.cells[r];
                                    let response = ui
                                        .interact(
                                            cell,
                                            ui.id().with(("sheet_cell", column.index, student)),
                                            egui::Sense::click(),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::Text);
                                    let fill = match (mark, score) {
                                        (Some(Mark::Disp), _) => Some(Color32::from_rgb(200, 204, 210)),
                                        (Some(_), _) => Some(sheet_color(0.0)),
                                        (None, Some(score)) if column.max > 0.0 => {
                                            Some(sheet_color(score / column.max * 20.0))
                                        }
                                        _ => None,
                                    };
                                    if let Some(fill) = fill {
                                        painter.rect_filled(cell, 0.0, fill);
                                    }
                                    if response.hovered() {
                                        painter.rect_stroke(
                                            cell,
                                            0.0,
                                            Stroke::new(1.5, theme::accent(dark)),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    let (label, color) = match (mark, score) {
                                        (Some(mark), _) => (
                                            mark.label().to_owned(),
                                            if mark == Mark::Disp {
                                                INK
                                            } else {
                                                Color32::from_rgb(90, 0, 0)
                                            },
                                        ),
                                        (None, Some(score)) => {
                                            (crate::model::format_score(score), INK)
                                        }
                                        (None, None) if column.rubric => ("Évaluer".to_owned(), muted),
                                        (None, None) => (String::new(), muted),
                                    };
                                    painter.text(
                                        cell.center(),
                                        egui::Align2::CENTER_CENTER,
                                        label,
                                        if score.is_some() || mark.is_some() {
                                            FontId::proportional(16.0)
                                        } else {
                                            FontId::proportional(11.0)
                                        },
                                        color,
                                    );
                                    if response.clicked() {
                                        if column.rubric {
                                            requests.eval = Some((column.index, Some(student)));
                                        } else {
                                            clicked_cell = Some((column.index, student));
                                        }
                                    }
                                }
                                // Moyenne de la colonne, dans son barème.
                                let foot = egui::Rect::from_min_size(
                                    Pos2::new(x, foot_top - left.top() + area.top()),
                                    Vec2::new(COL, FOOT),
                                );
                                painter.line_segment(
                                    [foot.left_top(), foot.right_top()],
                                    Stroke::new(1.5, text),
                                );
                                if let Some(m) = mean(column.cells.iter().filter_map(|c| c.0)) {
                                    painter.text(
                                        foot.center() - Vec2::new(0.0, 4.0),
                                        egui::Align2::CENTER_CENTER,
                                        fmt2(m),
                                        theme::bold_font(16.0),
                                        text,
                                    );
                                    painter.text(
                                        foot.center_bottom() - Vec2::new(0.0, 2.0),
                                        egui::Align2::CENTER_BOTTOM,
                                        "Moyenne",
                                        FontId::proportional(9.0),
                                        muted,
                                    );
                                }
                                painter.line_segment(
                                    [
                                        Pos2::new(head.right() - 0.5, area.top() + 8.0),
                                        Pos2::new(head.right() - 0.5, area.top() + total_h - FOOT),
                                    ],
                                    Stroke::new(1.0, border),
                                );
                            }
                        });
                });
            });

        // Ce qui a été tapé ou cliqué.
        if cancel {
            self.sheet_edit = None;
        } else if let Some(direction) = moving {
            if self.commit_cell() {
                let edit = self.sheet_edit.take().expect("saisie en cours");
                let col = columns.iter().position(|c| c.index == edit.grade);
                let line = order.iter().position(|&r| rows[r].id == edit.student);
                if let (Some(col), Some(line)) = (col, line) {
                    let (mut col, mut line) = (col as isize, line as isize);
                    // On saute les colonnes « grille » : elles se remplissent ailleurs.
                    loop {
                        match direction {
                            Move::Down => line += 1,
                            Move::Up => line -= 1,
                            Move::Right => col += 1,
                            Move::Left => col -= 1,
                        }
                        if col < 0
                            || line < 0
                            || col >= columns.len() as isize
                            || line >= order.len() as isize
                        {
                            break;
                        }
                        if !columns[col as usize].rubric {
                            let student = rows[order[line as usize]].id;
                            self.begin_cell(columns[col as usize].index, student);
                            break;
                        }
                        if matches!(direction, Move::Down | Move::Up) {
                            break;
                        }
                    }
                }
            }
        } else if let Some((grade, student)) = clicked_cell {
            if self.sheet_edit.is_none() || self.commit_cell() {
                self.begin_cell(grade, student);
            }
        } else if lost_focus && self.commit_cell() {
            self.sheet_edit = None;
        }
        requests
    }

    fn begin_cell(&mut self, grade: usize, student: u64) {
        let text = self
            .current()
            .and_then(|c| c.grades.get(grade))
            .map(|g| g.cell_text(student))
            .unwrap_or_default();
        self.sheet_edit = Some(CellEdit {
            grade,
            student,
            original: text.clone(),
            text,
            fresh: true,
        });
    }

    /// Enregistre la case en cours. `false` si la saisie est invalide : la
    /// case reste ouverte pour être corrigée.
    fn commit_cell(&mut self) -> bool {
        let Some(edit) = &self.sheet_edit else {
            return true;
        };
        if edit.text.trim() == edit.original.trim() {
            return true;
        }
        let (grade_index, student, text) = (edit.grade, edit.student, edit.text.clone());
        let Some(max) = self
            .current()
            .and_then(|c| c.grades.get(grade_index))
            .map(|g| g.max)
        else {
            return true;
        };
        match crate::model::parse_cell(&text, max) {
            None => {
                self.toast(format!(
                    "« {} » : tapez une note de 0 à {}, ABS (absent), DISP (dispensé) ou NR (non rendu).",
                    text.trim(),
                    crate::model::format_score(max)
                ));
                if let Some(edit) = &mut self.sheet_edit {
                    edit.fresh = true;
                }
                false
            }
            Some(value) => {
                self.push_undo_snapshot();
                if let Some(grade) = self
                    .current_mut()
                    .and_then(|c| c.grades.get_mut(grade_index))
                {
                    grade.set_cell(student, value);
                }
                save(&self.data);
                if let Some(edit) = &mut self.sheet_edit {
                    edit.original = edit.text.clone();
                }
                true
            }
        }
    }
}

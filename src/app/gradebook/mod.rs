//! Carnet de notes en tableau : onglets colorés (`tabs`), colonne de
//! moyenne figée et colonnes d'évaluations (`sheet`), saisie directe au
//! clavier (`cells`). Les règles (tri, déplacement, moyennes) sont dans
//! `crate::grading` et `crate::stats`.

mod cells;
mod sheet;
mod tabs;

use super::*;
use crate::grading::{self, SheetSort};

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

fn fmt2(value: f32) -> String {
    format!("{value:.2}").replace('.', ",")
}

/// État du tableau, gardé d'une image à l'autre.
#[derive(Default)]
pub(crate) struct Sheet {
    /// Case en cours de saisie.
    edit: Option<cells::CellEdit>,
    sort: SheetSort,
    /// Onglet en cours de création (`None`) ou de renommage : (ancien nom, texte).
    tab_draft: Option<(Option<String>, String)>,
    /// Le champ du nom d'onglet doit prendre le curseur à la prochaine image.
    tab_focus: Option<tabs::TabFocus>,
}

impl Sheet {
    /// La classe change : la case ouverte désignait une évaluation de l'autre.
    pub(crate) fn forget_class(&mut self) {
        self.edit = None;
        self.tab_draft = None;
    }
}

/// Ce que demandent l'en-tête et les cases, traité par la page.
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

/// Copie de ce qu'affiche le tableau, prise au début de l'image.
struct View {
    tab: String,
    /// Couleur de l'onglet affiché (en-tête de la moyenne).
    tab_fill: Color32,
    rows: Vec<Row>,
    columns: Vec<Column>,
    /// Moyenne sur 20 de chaque élève dans l'onglet.
    averages: Vec<Option<f32>>,
    /// Rangs des élèves dans l'ordre d'affichage.
    order: Vec<usize>,
}

impl View {
    fn new(class: &Classroom, order: StudentOrder, tab: &str, sort: SheetSort) -> Self {
        let rows: Vec<Row> = class
            .students
            .iter()
            .enumerate()
            .map(|(i, s)| Row {
                id: s.id,
                number: i + 1,
                name: s.display_name(order),
                photo: s.photo.clone(),
            })
            .collect();
        let period_color =
            |period: &str| tab_color(class.periods.iter().position(|p| p == period).unwrap_or(0));
        let columns: Vec<Column> = class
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
                color: period_color(&g.period),
                cells: rows
                    .iter()
                    .map(|r| (g.score_for(r.id), g.mark_for(r.id)))
                    .collect(),
            })
            .collect();
        let averages: Vec<Option<f32>> = (0..rows.len())
            .map(|r| {
                weighted_average_20(columns.iter().map(|c| (c.cells[r].0, c.max, c.coefficient)))
            })
            .collect();
        let sorted_column = match sort {
            SheetSort::Column(index) => columns
                .iter()
                .find(|c| c.index == index)
                .map(|c| c.cells.iter().map(|cell| cell.0).collect::<Vec<_>>()),
            _ => None,
        };
        let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        Self {
            tab: tab.to_owned(),
            tab_fill: class
                .periods
                .iter()
                .position(|p| p == tab)
                .map(tab_color)
                .unwrap_or(INK),
            order: grading::sheet_order(sort, &names, &averages, sorted_column.as_deref()),
            rows,
            columns,
            averages,
        }
    }

    fn total_height(&self) -> f32 {
        HEAD + SUB + ROW * self.rows.len() as f32 + FOOT
    }

    /// Haut de la ligne affichée en position `line`, depuis le haut du tableau.
    fn line_top(line: usize) -> f32 {
        HEAD + SUB + line as f32 * ROW
    }

    fn foot_top(&self) -> f32 {
        Self::line_top(self.rows.len())
    }
}

/// Ce qui s'est passé dans le tableau pendant cette image.
#[derive(Default)]
struct Events {
    requests: SheetRequests,
    /// Case cliquée : (évaluation, élève).
    clicked: Option<(usize, u64)>,
    /// La case en saisie a perdu le focus (clic ailleurs).
    lost_focus: bool,
}

impl ClasseFacileApp {
    /// Le tableau des notes de l'onglet choisi.
    pub(crate) fn gradebook_sheet(&mut self, ui: &mut egui::Ui) -> SheetRequests {
        let tab = self.selected_period.clone();
        let order = self.data.student_order;
        let sort = self.sheet.sort;
        let Some(view) = self
            .current()
            .map(|class| View::new(class, order, &tab, sort))
        else {
            return SheetRequests::default();
        };
        if let SheetSort::Column(index) = sort
            && !view.columns.iter().any(|c| c.index == index)
        {
            self.sheet.sort = SheetSort::Class;
        }
        if view.rows.is_empty() {
            Self::card(ui, |ui| {
                ui.label(
                    RichText::new("Ajoutez des élèves (page Élèves) pour saisir leurs notes.")
                        .color(theme::muted(ui.visuals().dark_mode)),
                );
            });
            return SheetRequests::default();
        }
        // Clavier pendant la saisie : on prend les touches avant la zone de texte.
        let key = self.sheet.edit.as_ref().and_then(|_| cells::take_key(ui));
        let mut events = Events::default();
        let dark = ui.visuals().dark_mode;
        egui::Frame::new()
            .fill(theme::card_fill(dark))
            .stroke(Stroke::new(1.0, theme::border(dark)))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.frozen_part(ui, &view);
                    self.grade_columns(ui, &view, &mut events);
                });
            });
        self.after_sheet(&view, key, &events);
        events.requests
    }
}

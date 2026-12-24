//! Carnet de notes en tableau : période affichée (`tabs`), élèves figés à
//! gauche et moyenne figée à droite, évaluations qui défilent entre les deux
//! (`sheet`), saisie directe au clavier (`cells`), fiche d'une évaluation avec
//! sa date et son coefficient (`card`). Les règles (tri, déplacement, fiche,
//! moyennes) sont dans `crate::grading` et `crate::stats`.

mod card;
mod cells;
mod sheet;
mod tabs;

use super::*;
use crate::dates::{self, today};
use crate::grading::{self, Field, SheetSort};

const ROW: f32 = 38.0;
/// En-tête d'une colonne : le nom (une ligne, deux s'il est long), puis une
/// ligne par renseignement (date, coefficient…).
const TITLE: f32 = 31.0;
const LONG_TITLE: f32 = 48.0;
const LINE: f32 = 21.0;
const FOOT: f32 = 46.0;
const AVG: f32 = 116.0;
const COL_MIN: f32 = 104.0;
const COL_MAX: f32 = 140.0;
const NAME_MIN: f32 = 190.0;
/// Largeur des noms tant que la place ne manque pas.
const NAME_EASY: f32 = 270.0;
/// Largeur du carnet tant que tout y tient ; au-delà, il s'élargit.
const EASY: f32 = 940.0;
/// Entre une note et le bord droit de sa colonne.
const PAD: f32 = 12.0;

/// Toute l'année (valeur historique de `selected_period`).
pub(crate) const ALL_TABS: &str = "Tous les trimestres";

fn fmt2(value: f32) -> String {
    format!("{value:.2}").replace('.', ",")
}

/// Période sur laquelle le carnet s'ouvre : le trimestre en cours s'il a déjà
/// des évaluations, sinon toute l'année.
pub(crate) fn opening_period(class: Option<&Classroom>, today: &str) -> String {
    let current = crate::fluency::period_of(today);
    let used = class.is_some_and(|c| {
        c.periods.iter().any(|p| p == current) && c.grades.iter().any(|g| g.period == current)
    });
    if used { current } else { ALL_TABS }.to_owned()
}

/// Largeur souhaitée du carnet pour ce nombre d'évaluations.
pub(crate) fn sheet_width(columns: usize) -> f32 {
    (NAME_MIN + AVG + COL_MIN * columns as f32).max(EASY)
}

/// Largeurs des noms et d'une évaluation. Trop d'évaluations pour la place :
/// elles gardent leur largeur et défilent.
fn columns_width(columns: usize, width: f32) -> (f32, f32) {
    let free = width - AVG;
    if columns == 0 {
        return (free, 0.0);
    }
    let column = ((free - NAME_EASY) / columns as f32).clamp(COL_MIN, COL_MAX);
    ((free - column * columns as f32).max(NAME_MIN), column)
}

/// État du tableau, gardé d'une image à l'autre.
#[derive(Default)]
pub(crate) struct Sheet {
    /// Case en cours de saisie.
    edit: Option<cells::CellEdit>,
    sort: SheetSort,
    /// Période en cours de création (`None`) ou de renommage : (ancien nom, texte).
    tab_draft: Option<(Option<String>, String)>,
    /// Le champ du nom de période doit prendre le curseur à la prochaine image.
    tab_focus: Option<tabs::TabFocus>,
    /// Fiche d'évaluation ouverte.
    card: Option<card::Card>,
    /// Fiche que l'appui en cours vient de fermer (évaluation, champ) :
    /// relâcher au même endroit ne la rouvre pas.
    dismissed: Option<(Option<usize>, Field)>,
    /// Nouvelle évaluation laissée en plan : retrouvée à la réouverture.
    parked: Option<grading::Form>,
    /// Évaluation à remplir : sa première case vide s'ouvre.
    start_at: Option<usize>,
}

impl Sheet {
    /// La classe change : la case ouverte désignait une évaluation de l'autre.
    pub(crate) fn forget_class(&mut self) {
        self.edit = None;
        self.tab_draft = None;
        self.card = None;
        self.parked = None;
        self.start_at = None;
    }

    /// Une case est ouverte et rien n'y a encore été tapé.
    pub(crate) fn cell_untouched(&self) -> bool {
        self.edit.as_ref().is_some_and(cells::CellEdit::untouched)
    }

    /// Les données viennent d'être annulées ou rétablies : la fiche ouverte
    /// montrerait les anciennes.
    pub(crate) fn close_card(&mut self) {
        self.card = None;
        self.edit = None;
    }
}

/// Ce que demandent la fiche et les cases, traité par la page.
#[derive(Default)]
pub(crate) struct SheetRequests {
    pub(crate) delete: Option<usize>,
    pub(crate) eval: Option<(usize, Option<u64>)>,
    pub(crate) pronote: Option<usize>,
}

/// Renseignement d'une évaluation, sur une ligne de l'en-tête.
#[derive(Clone, Copy, PartialEq)]
enum Detail {
    Period,
    Max,
    Date,
    Coefficient,
}

impl Detail {
    fn label(self) -> &'static str {
        match self {
            Self::Period => "Période",
            Self::Max => "Sur",
            Self::Date => "Date",
            Self::Coefficient => "Coefficient",
        }
    }

    fn field(self) -> Field {
        match self {
            Self::Period => Field::Period,
            Self::Max => Field::Max,
            Self::Date => Field::Date,
            Self::Coefficient => Field::Coefficient,
        }
    }
}

struct Column {
    index: usize,
    title: String,
    /// « 5 janv. », vide sans date.
    date: String,
    max: f32,
    coefficient: f32,
    rubric: bool,
    period: String,
    cells: Vec<(Option<f32>, Option<Mark>)>,
    /// Au moins la moitié de la classe est notée : les cases vides se
    /// signalent. Avant, elles attendent simplement leur tour.
    started: bool,
}

struct Row {
    id: u64,
    name: String,
}

/// Copie de ce qu'affiche le tableau, prise au début de l'image.
struct View {
    tab: String,
    rows: Vec<Row>,
    columns: Vec<Column>,
    /// Lignes de l'en-tête, sous le nom des évaluations.
    details: Vec<Detail>,
    /// Moyenne sur 20 de chaque élève dans la période.
    averages: Vec<Option<f32>>,
    /// Rangs des élèves dans l'ordre d'affichage.
    order: Vec<usize>,
    name_width: f32,
    column_width: f32,
    /// Hauteur des noms d'évaluations dans l'en-tête.
    title: f32,
    /// Cases colorées selon la note.
    colors: bool,
}

impl View {
    fn new(class: &Classroom, data: &Data, tab: &str, sort: SheetSort, width: f32) -> Self {
        let today = today();
        let rows: Vec<Row> = class
            .students
            .iter()
            .map(|s| Row {
                id: s.id,
                name: s.display_name(data.student_order),
            })
            .collect();
        let columns: Vec<Column> = class
            .grades
            .iter()
            .enumerate()
            .filter(|(_, g)| tab == ALL_TABS || g.period == tab)
            .map(|(index, g)| {
                let cells: Vec<_> = rows
                    .iter()
                    .map(|r| (g.score_for(r.id), g.mark_for(r.id)))
                    .collect();
                let filled = cells.iter().filter(|c| c.0.is_some() || c.1.is_some());
                Column {
                    index,
                    title: g.title.clone(),
                    date: dates::short(&g.date, today),
                    max: g.max,
                    coefficient: g.coefficient,
                    rubric: g.rubric.is_some(),
                    period: g.period.clone(),
                    started: filled.count() * 2 >= rows.len(),
                    cells,
                }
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
        // La période n'est rappelée que sur l'année entière, et le barème que
        // si une évaluation n'est pas sur 20.
        let details = [
            (Detail::Period, tab == ALL_TABS),
            (Detail::Max, columns.iter().any(|c| c.max != 20.0)),
            (Detail::Date, true),
            (Detail::Coefficient, true),
        ];
        let (name_width, column_width) = columns_width(columns.len(), width);
        Self {
            tab: tab.to_owned(),
            order: grading::sheet_order(sort, &names, &averages, sorted_column.as_deref()),
            details: details.iter().filter(|d| d.1).map(|d| d.0).collect(),
            rows,
            columns,
            averages,
            name_width,
            column_width,
            title: TITLE,
            colors: data.sheet_colors,
        }
    }

    /// Place d'un nom d'évaluation sur une ligne.
    fn title_width(&self) -> f32 {
        self.column_width - PAD - 4.0
    }

    fn head(&self) -> f32 {
        self.title + LINE * self.details.len() as f32 + 9.0
    }

    fn total_height(&self) -> f32 {
        self.foot_top() + FOOT
    }

    /// Haut de la ligne affichée en position `line`, depuis le haut du tableau.
    fn line_top(&self, line: usize) -> f32 {
        self.head() + line as f32 * ROW
    }

    fn foot_top(&self) -> f32 {
        self.line_top(self.rows.len())
    }
}

/// Où le tableau est posé à l'écran pendant cette image. Quand la page défile,
/// l'en-tête reste en haut et la ligne de la classe en bas.
struct Place {
    top: f32,
    head: f32,
    foot: f32,
    /// Ligne sous le pointeur, éclairée d'un bord à l'autre.
    hovered: Option<usize>,
}

impl Place {
    /// `visible` : de haut en bas, la partie de la page qui se voit.
    fn new(view: &View, top: f32, visible: egui::Rangef) -> Self {
        let bottom = top + view.foot_top();
        Self {
            top,
            head: top.max(visible.min).min((bottom - view.head()).max(top)),
            foot: bottom.min(visible.max - FOOT).max(top + view.head()),
            hovered: None,
        }
    }

    /// Partie des lignes qui se voit entre l'en-tête et la ligne de la classe.
    fn window(&self, view: &View) -> egui::Rangef {
        egui::Rangef::new(self.head + view.head(), self.foot)
    }

    /// Place d'une ligne dans cette partie du tableau.
    fn line(&self, view: &View, part: egui::Rect, line: usize) -> egui::Rect {
        egui::Rect::from_min_size(
            Pos2::new(part.left(), self.top + view.line_top(line)),
            Vec2::new(part.width(), ROW),
        )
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
    /// Le tableau des notes de la période choisie.
    pub(crate) fn gradebook_sheet(&mut self, ui: &mut egui::Ui) -> SheetRequests {
        let tab = self.selected_period.clone();
        let sort = self.sheet.sort;
        let width = ui.available_width();
        let Some(mut view) = self
            .current()
            .map(|class| View::new(class, &self.data, &tab, sort, width))
        else {
            return SheetRequests::default();
        };
        let long = |c: &Column| {
            let sorted = sort == SheetSort::Column(c.index);
            let width = view.title_width();
            let ink = Color32::PLACEHOLDER;
            let title = sheet::title_galley(ui.painter(), &c.title, sorted, width, ink);
            title.rows.len() > 1
        };
        if view.columns.iter().any(long) {
            view.title = LONG_TITLE;
        }
        if let SheetSort::Column(index) = sort
            && !view.columns.iter().any(|c| c.index == index)
        {
            self.sheet.sort = SheetSort::Class;
        }
        if let Some(index) = self.sheet.start_at.take()
            && let Some(column) = view.columns.iter().find(|c| c.index == index && !c.rubric)
            && let Some(&first) = view
                .order
                .iter()
                .find(|row| column.cells[**row] == (None, None))
                .or(view.order.first())
        {
            self.begin_cell(index, view.rows[first].id);
        }
        // Clavier pendant la saisie : on prend les touches avant la zone de texte.
        let key = self.sheet.edit.as_ref().and_then(|_| cells::take_key(ui));
        let mut events = Events::default();
        let area =
            egui::Rect::from_min_size(ui.cursor().min, Vec2::new(width, view.total_height()));
        let mut place = Place::new(&view, area.top(), ui.clip_rect().y_range());
        place.hovered = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|p| ui.rect_contains_pointer(area) && place.window(&view).contains(p.y))
            .map(|p| ((p.y - place.top - view.head()) / ROW) as usize);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            self.names_part(ui, &view, &place);
            self.grade_columns(ui, &view, &place, &mut events);
            self.averages_part(ui, &view, &place);
        });
        self.after_sheet(&view, key, &events);
        events.requests
    }
}

/// Choix de la période d'une évaluation. Vrai si elle change.
pub(crate) fn period_combo(
    ui: &mut egui::Ui,
    id: &str,
    period: &mut String,
    periods: &[String],
    width: f32,
) -> bool {
    let before = period.clone();
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .selected_text(period.as_str())
        .show_ui(ui, |ui| {
            for p in periods {
                ui.selectable_value(period, p.clone(), p);
            }
        });
    *period != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largeurs_du_tableau() {
        // Peu d'évaluations : le carnet garde sa largeur confortable.
        assert_eq!(sheet_width(4), EASY);
        assert!(sheet_width(12) > EASY);
        let (name, column) = columns_width(4, EASY);
        assert_eq!(name + 4.0 * column + AVG, EASY, "tout est rempli");
        assert!((COL_MIN..=COL_MAX).contains(&column));
        // Beaucoup d'évaluations : elles débordent et défilent.
        let (name, column) = columns_width(12, 1116.0);
        assert_eq!((name, column), (NAME_MIN, COL_MIN));
        assert!(name + 12.0 * column + AVG > 1116.0);
        assert_eq!(columns_width(0, 900.0), (900.0 - AVG, 0.0));
    }

    #[test]
    fn en_tete_et_ligne_de_la_classe_restent_visibles() {
        let class = Classroom {
            students: (0..30)
                .map(|id| Student {
                    id,
                    ..Default::default()
                })
                .collect(),
            grades: vec![Grade {
                max: 20.0,
                ..Default::default()
            }],
            ..Default::default()
        };
        let view = View::new(&class, &Data::default(), ALL_TABS, SheetSort::Class, EASY);
        let end = view.foot_top();
        // Page en haut : l'en-tête à sa place, la classe au bas de la fenêtre.
        let place = Place::new(&view, 200.0, egui::Rangef::new(64.0, 760.0));
        assert_eq!((place.head, place.foot), (200.0, 760.0 - FOOT));
        // Page défilée au milieu : l'en-tête sous la barre.
        let place = Place::new(&view, -300.0, egui::Rangef::new(64.0, 760.0));
        assert_eq!((place.head, place.foot), (64.0, 760.0 - FOOT));
        // Tout en bas : le tableau repart avec la page.
        let place = Place::new(&view, -end, egui::Rangef::new(64.0, 760.0));
        assert_eq!((place.head, place.foot), (-view.head(), 0.0));
    }

    #[test]
    fn le_carnet_s_ouvre_sur_le_trimestre_en_cours() {
        let mut class = Classroom::new("6e A".into());
        assert_eq!(opening_period(Some(&class), "2026-12-24"), ALL_TABS);
        class.grades.push(Grade {
            period: "Trimestre 1".into(),
            ..Default::default()
        });
        assert_eq!(opening_period(Some(&class), "2026-12-24"), "Trimestre 1");
        assert_eq!(opening_period(Some(&class), "2027-01-05"), ALL_TABS);
        assert_eq!(opening_period(None, "2027-01-05"), ALL_TABS);
    }
}

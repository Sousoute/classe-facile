//! Écran « Plan de classe » : barre d'outils (`toolbar`), salle et liste des
//! élèves à placer (`room`). Les règles (placer, échanger, disposer…) sont dans
//! `crate::plan`, testées à part ; ce module ne fait que l'affichage et les gestes.

mod room;
mod toolbar;

use super::*;
use crate::plan;

/// État de l'écran, gardé d'une image à l'autre.
pub(crate) struct Seating {
    /// Ce qui suit le pointeur pendant un glisser-déposer.
    drag: Option<SeatDrag>,
    mode: SeatMode,
    /// Élève choisi d'un clic, à poser d'un second clic sur un bureau.
    pick: Option<u64>,
    /// Salle en colonnes : (colonnes de tables doubles, rangs).
    grid: (u8, u8),
    /// Champ « Nom de ce plan » : (plan concerné, texte en cours de saisie).
    rename: Option<(usize, String)>,
    /// Champ « Nom du nouveau plan ».
    new_plan_name: String,
}

impl Default for Seating {
    fn default() -> Self {
        Self {
            drag: None,
            mode: SeatMode::Students,
            pick: None,
            grid: (3, 5),
            rename: None,
            new_plan_name: String::new(),
        }
    }
}

/// Copie de ce qu'affiche l'écran, prise au début de l'image : on peut ensuite
/// modifier les données sans se battre avec les emprunts.
struct View {
    class_name: String,
    /// Élèves de la classe, par ordre alphabétique.
    students: Vec<SeatStudent>,
    plans: Vec<String>,
    active: usize,
    plan: SeatingPlan,
    scale: f32,
    /// Bureaux dans l'ordre de dessin : celui qu'on déplace en dernier.
    desks: Vec<DeskPosition>,
    seated: Vec<u64>,
}

impl View {
    fn new(class: &Classroom, drag: Option<SeatDrag>) -> Self {
        let mut students: Vec<SeatStudent> = class
            .students
            .iter()
            .map(|s| SeatStudent {
                id: s.id,
                first: s.first.trim().to_owned(),
                last: s.last.trim().to_owned(),
                photo: s.photo.clone(),
            })
            .collect();
        students.sort_by_key(|s| (s.last.to_lowercase(), s.first.to_lowercase()));
        let active = class.current_plan;
        let plan = class.plans.get(active).cloned().unwrap_or_default();
        let mut desks = plan.desk_positions.clone();
        if let Some(SeatDrag::Desk { id, .. }) = drag
            && let Some(index) = desks.iter().position(|d| d.id == id)
        {
            let moved = desks.remove(index);
            desks.push(moved);
        }
        let seated = desks
            .iter()
            .map(|d| d.student_id)
            .filter(|id| *id != 0)
            .collect();
        Self {
            class_name: class.name.clone(),
            students,
            plans: class.plans.iter().map(|p| p.name.clone()).collect(),
            active,
            scale: plan::scale(&plan),
            plan,
            desks,
            seated,
        }
    }

    fn student(&self, id: u64) -> Option<&SeatStudent> {
        self.students.iter().find(|s| s.id == id)
    }

    fn waiting(&self) -> Vec<&SeatStudent> {
        self.students
            .iter()
            .filter(|s| !self.seated.contains(&s.id))
            .collect()
    }
}

impl ClasseFacileApp {
    /// Modifie le plan affiché (avec « Annuler » possible), puis enregistre.
    fn edit_plan(&mut self, change: impl FnOnce(&mut SeatingPlan, &mut u64)) {
        self.push_undo_snapshot();
        if let Some(class) = self.current_mut() {
            let index = class.current_plan;
            if let Some(plan) = class.plans.get_mut(index) {
                change(plan, &mut class.next_desk_id);
                plan.desk_positions_initialized = true;
            }
        }
        save(&self.data);
    }

    /// Modifie le plan affiché sans point d'annulation ni enregistrement : pour
    /// les gestes continus (glisser un bureau, régler la taille).
    fn touch_plan(&mut self, change: impl FnOnce(&mut SeatingPlan)) {
        if let Some(class) = self.current_mut() {
            let index = class.current_plan;
            if let Some(plan) = class.plans.get_mut(index) {
                change(plan);
            }
        }
    }

    pub(crate) fn seating_page(&mut self, ui: &mut egui::Ui) {
        let Some(class) = self.current() else {
            return;
        };
        let view = View::new(class, self.seating.drag);
        let placed = view.seated.len();
        Self::heading(
            ui,
            "Plan de classe",
            &format!(
                "{} • {} bureaux • {placed} élève{} placé{} sur {}",
                view.class_name,
                view.desks.len(),
                plural(placed),
                plural(placed),
                view.students.len()
            ),
        );
        ui.add_space(12.0);
        self.seating_toolbar(ui, &view);
        ui.add_space(4.0);
        self.seating_hint(ui, &view);
        ui.add_space(8.0);
        self.seating_room(ui, &view);
    }

    fn seating_hint(&mut self, ui: &mut egui::Ui, view: &View) {
        let hint = match (self.seating.mode, self.seating.pick) {
            (_, Some(id)) => format!(
                "{} est sélectionné·e : cliquez sur un bureau pour l’y asseoir (Échap pour annuler).",
                view.student(id).map_or("L’élève", |s| s.first.as_str())
            ),
            (SeatMode::Students, None) => "Glissez un élève de la liste vers un bureau, ou d’un bureau à un autre pour échanger deux élèves. \
                 Vous pouvez aussi cliquer sur un élève puis sur un bureau. Un bureau vide se déplace en le glissant ; la croix au survol le supprime."
                .into(),
            (SeatMode::Desks, None) => "Glissez les bureaux où vous voulez : ils s’alignent d’eux-mêmes sur leurs voisins. \
                 L’élève assis suit son bureau. Pour supprimer un bureau : la croix qui apparaît au survol, ou clic droit."
                .into(),
        };
        // L'élève choisi est un état : il s'affiche. Le mode d'emploi, lu une
        // fois, reste au survol.
        let dark = ui.visuals().dark_mode;
        if self.seating.pick.is_some() {
            ui.label(
                RichText::new(hint)
                    .size(13.0)
                    .color(theme::accent_text(dark)),
            );
        } else {
            ui.label(
                RichText::new("Comment faire ?")
                    .size(12.5)
                    .color(theme::muted(dark)),
            )
            .on_hover_text(hint);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.seating.pick = None;
        }
    }

    fn report_fill(&mut self, left: usize) {
        if left > 0 {
            self.toast(format!(
                "Il manque {left} bureau{} : ajoutez-en ou choisissez une disposition.",
                if left > 1 { "x" } else { "" }
            ));
        }
    }
}

/// Menu qui ne se ferme pas quand on clique à l'intérieur (champs de texte,
/// nombres) ; seulement en cliquant ailleurs, ou par un bouton qui le ferme.
fn sticky_menu(ui: &mut egui::Ui, label: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::containers::menu::MenuButton::new(label)
        .config(
            egui::containers::menu::MenuConfig::new()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        )
        .ui(ui, content);
}

/// Nombre réglable avec deux boutons « − » et « + ».
fn stepper(ui: &mut egui::Ui, value: &mut u8, range: std::ops::RangeInclusive<u8>) {
    if ui
        .add_enabled(*value > *range.start(), egui::Button::new(" − "))
        .clicked()
    {
        *value -= 1;
    }
    ui.label(RichText::new(value.to_string()).family(theme::bold()));
    if ui
        .add_enabled(*value < *range.end(), egui::Button::new(" + "))
        .clicked()
    {
        *value += 1;
    }
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

struct SeatStudent {
    id: u64,
    first: String,
    last: String,
    photo: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SeatMode {
    /// Glisser un élève l'assoit ; un bureau vide se déplace.
    Students,
    /// Glisser un bureau le déplace, avec l'élève assis.
    Desks,
}

/// Ce qui suit le pointeur pendant un glisser-déposer.
#[derive(Clone, Copy)]
enum SeatDrag {
    Student {
        id: u64,
        from_desk: Option<u64>,
    },
    /// `raw` : position non aimantée, pour que le bureau ne reste pas « collé ».
    Desk {
        id: u64,
        raw: (f32, f32),
    },
}

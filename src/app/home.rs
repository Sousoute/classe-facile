//! Page « Aujourd'hui » : la date, ce qui attend avec la classe, puis trois
//! repères discrets. Une ligne, une action.

use super::*;
use crate::backdrop::Surface;
use crate::today::{Target, Todo};

/// Taille de la date, et hauteur du bloc qu'elle forme avec sa phrase.
const DATE: f32 = 52.0;
const TITLE: f32 = 132.0;
/// Hauteur du bloc des repères, et l'espace qui le précède.
const GLANCES: f32 = 76.0;
const GLANCES_GAP: f32 = 44.0;
/// Hauteur d'une tâche : aérée, ou resserrée pour tout montrer sans défiler.
const ROW: f32 = 92.0;
const ROW_MIN: f32 = 72.0;
const TOP: f32 = 64.0;
/// Ce que le panneau posé sur une image déborde du texte.
const SHEET_SIDE: f32 = 30.0;
const SHEET_TOP: f32 = 22.0;

/// Espace au-dessus de la date et hauteur d'une ligne, pour `rows` tâches.
fn spacing(available: f32, rows: usize) -> (f32, f32) {
    let free = available - TITLE - GLANCES_GAP - GLANCES;
    let rows = rows as f32;
    let row = (free / rows.max(1.0)).clamp(ROW_MIN, ROW);
    ((free - row * rows).clamp(0.0, TOP), row)
}

/// Un repère sous la liste : ce que c'est, où on en est, où aller.
struct Glance {
    label: String,
    value: String,
    /// Précision grise, à la suite de la valeur.
    note: String,
    action: &'static str,
}

impl ClasseFacileApp {
    pub(crate) fn home(&mut self, ui: &mut egui::Ui) {
        let (surface, sheet) = self.home_surface(ui.ctx());
        // Le panneau passe sous le texte, mais sa hauteur se connaît après.
        let under = ui.painter().add(egui::Shape::Noop);
        let column = ui.max_rect();
        let top = if self.current().is_some() {
            self.day(ui, &surface)
        } else {
            self.welcome(ui, &surface)
        };
        if let Some(fill) = sheet {
            let area = egui::Rect::from_min_max(
                Pos2::new(column.left() - SHEET_SIDE, top - SHEET_TOP),
                Pos2::new(column.right() + SHEET_SIDE, ui.cursor().top() + SHEET_TOP),
            );
            let shape = egui::Shape::rect_filled(area, CornerRadius::same(18), fill);
            ui.painter().set(under, shape);
        }
    }

    /// La journée avec la classe. Rend le haut du texte.
    fn day(&mut self, ui: &mut egui::Ui, surface: &Surface) -> f32 {
        let Some(class) = self.current() else {
            return ui.cursor().top();
        };
        let today = crate::library::today();
        let todos = crate::today::todos(&self.data, class, &today);
        let summary = crate::today::summary(&class.name, todos.len());
        let french = self.data.french;
        let fluency = self.fluency_glance(class).filter(|_| french);
        let library = self.library_glance(class).filter(|_| french);

        let (top, row) = spacing(ui.available_height(), todos.len());
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(top);
        let title = ui.cursor().top();
        ui.label(widgets::title_job(&long_date(&today), DATE, surface.text));
        ui.add_space(2.0);
        ui.label(RichText::new(summary).size(19.0).color(surface.muted));
        if todos.is_empty() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(if french {
                    "Notes saisies, copies corrigées, livres rendus : tout est à jour."
                } else {
                    "Notes saisies, bulletins joints : tout est à jour."
                })
                .size(15.0)
                .color(surface.muted),
            );
        }
        ui.add_space((title + TITLE - ui.cursor().top()).max(0.0));

        let mut chosen = None;
        for todo in &todos {
            if todo_row(ui, todo, row, surface).clicked() {
                chosen = Some(todo.target);
            }
        }
        ui.add_space(GLANCES_GAP);
        if let Some(page) = self.glances(ui, fluency, library, surface) {
            self.page = page;
        }
        if let Some(target) = chosen {
            self.open_task(target);
        }
        title
    }

    /// Ouvre l'écran où se règle une tâche ; pour des notes, le carnet s'ouvre
    /// sur l'évaluation, sa première case vide prête à être remplie.
    fn open_task(&mut self, target: Target) {
        self.page = match target {
            Target::Students => Page::Eleves,
            Target::Library => Page::Bibliotheque,
            Target::Diagnostic => Page::Diagnostic,
            Target::Fluency => Page::Fluence,
            Target::Meeting => Page::Reunion,
            Target::Grades(index) => {
                let period = index
                    .and_then(|i| self.current()?.grades.get(i))
                    .map_or(gradebook::ALL_TABS, |g| g.period.as_str())
                    .to_owned();
                self.selected_period = period;
                if let Some(index) = index {
                    self.start_marking(index);
                }
                Page::Notes
            }
        };
    }

    /// La médiane du dernier trimestre où la classe a lu, avec son repère.
    fn fluency_glance(&self, class: &Classroom) -> Option<Glance> {
        let (period, median) = crate::bulletin::PERIODS.iter().rev().find_map(|p| {
            let speeds: Vec<u32> = class
                .students
                .iter()
                .filter_map(|s| crate::fluency::find(&s.fluency, p).map(|r| r.wcpm()))
                .collect();
            crate::fluency::median(speeds).map(|m| (p.to_lowercase(), m))
        })?;
        Some(Glance {
            label: format!("Fluence médiane, {period}"),
            value: format!("{median} mots/min"),
            note: if class.school_year() == Some(6) {
                format!("visée {}", crate::fluency::END_OF_SIXTH)
            } else {
                String::new()
            },
            action: "Voir",
        })
    }

    fn library_glance(&self, class: &Classroom) -> Option<Glance> {
        let ours = |id: u64| class.students.iter().any(|s| s.id == id);
        let loans = &self.data.library.loans;
        let lent = loans
            .iter()
            .filter(|l| l.is_open() && ours(l.student_id))
            .count();
        let s = if lent > 1 { "s" } else { "" };
        (lent > 0).then(|| Glance {
            label: "Bibliothèque".into(),
            value: format!("{lent} livre{s} prêté{s}"),
            note: String::new(),
            action: "Voir",
        })
    }

    /// Les repères, côte à côte : le portail élèves, puis la fluence et la
    /// bibliothèque s'il y a quelque chose à en dire.
    fn glances(
        &mut self,
        ui: &mut egui::Ui,
        fluency: Option<Glance>,
        library: Option<Glance>,
        surface: &Surface,
    ) -> Option<Page> {
        let address = self.portal_address();
        let open = address.is_some();
        let portal = Glance {
            label: if open {
                "Portail élèves, ouvert"
            } else {
                "Portail élèves"
            }
            .into(),
            value: match &address {
                Some(a) => a.trim_start_matches("http://").to_owned(),
                None => "Fermé".into(),
            },
            note: String::new(),
            action: if open { "Fermer" } else { "Ouvrir" },
        };
        let (area, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), GLANCES),
            egui::Sense::hover(),
        );
        let width = area.width() / 3.0;
        let mut slots = (0..3).map(|k| {
            egui::Rect::from_min_size(
                area.min + Vec2::new(width * k as f32, 0.0),
                Vec2::new(width - 24.0, GLANCES),
            )
        });
        let mut go = None;
        if let Some(slot) = slots.next()
            && glance(ui, slot, &portal, surface)
        {
            if open {
                self.stop_portal();
            } else {
                self.start_portal();
            }
        }
        for (shown, page) in [(fluency, Page::Fluence), (library, Page::Bibliotheque)] {
            if let Some(shown) = shown
                && let Some(slot) = slots.next()
                && glance(ui, slot, &shown, surface)
            {
                go = Some(page);
            }
        }
        if let Some(error) = &self.portal_error {
            ui.add_space(12.0);
            ui.label(RichText::new(error).size(14.0).color(surface.warn));
        }
        go
    }

    /// Premier lancement : nommer sa classe, ou reprendre celles d'un autre
    /// ordinateur.
    fn welcome(&mut self, ui: &mut egui::Ui, surface: &Surface) -> f32 {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(24.0);
        let top = ui.cursor().top();
        let logo = self.logo_texture(ui.ctx());
        ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(64.0)));
        ui.add_space(20.0);
        ui.label(widgets::title_job("Bienvenue", DATE, surface.text));
        ui.add_space(2.0);
        ui.label(
            RichText::new("Donnez un nom à votre première classe, les élèves viendront ensuite.")
                .size(19.0)
                .color(surface.muted),
        );
        ui.add_space(32.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.classes.new_name)
                    .hint_text("Par exemple 6e A")
                    .font(FontId::proportional(17.0))
                    .margin(egui::Margin::symmetric(14, 10))
                    .desired_width(260.0),
            );
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let height = field.rect.height();
            let create = widgets::filled_button(ui, "Créer la classe", None, height).clicked();
            let name = std::mem::take(&mut self.classes.new_name);
            if (create || entered) && !name.trim().is_empty() {
                self.create_class(&name, &default_class_icon());
            } else {
                self.classes.new_name = name;
            }
        });
        ui.add_space(20.0);
        let mut french = self.data.french;
        if toggle(ui, &mut french, "J’enseigne le français").changed() {
            self.set_french(french);
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Ajoute la bibliothèque, le rallye lecture, la fluence et les évaluations de 6e. \
                 À changer quand vous voulez dans les Paramètres.",
            )
            .size(14.0)
            .color(surface.muted),
        );
        ui.add_space(40.0);
        let line = ui.max_rect().x_range();
        let y = ui.cursor().top();
        ui.painter().hline(line, y, Stroke::new(1.0, surface.line));
        ui.add_space(24.0);
        ui.spacing_mut().item_spacing.y = 6.0;
        self.welcome_roster(ui);
        self.welcome_import(ui);
        top
    }
}

/// « Mardi 5 janvier ».
fn long_date(today: &str) -> String {
    let date = crate::library::long_date(today);
    let mut chars = date.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

/// Une tâche sous son filet : titre, détail, et l'action à droite. Toute la
/// ligne se clique ; un point orange pend dans la marge de ce qui presse.
fn todo_row(ui: &mut egui::Ui, todo: &Todo, height: f32, surface: &Surface) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::click(),
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &todo.title));
    let painter = ui.painter();
    painter.hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, surface.line),
    );
    let action = painter.layout_no_wrap(
        todo.action.to_owned(),
        theme::bold_font(15.0),
        surface.accent,
    );
    let at = Pos2::new(
        rect.right() - action.size().x,
        rect.center().y - action.size().y / 2.0,
    );
    if response.hovered() || response.has_focus() {
        let around = egui::Rect::from_min_size(at, action.size());
        painter.rect_filled(
            around.expand2(Vec2::new(12.0, 8.0)),
            around.height() / 2.0 + 8.0,
            surface.hover,
        );
    }
    let room = rect.width() - action.size().x - 40.0;
    painter.galley(at, action, surface.accent);

    let line = |text: &str, size: f32, ink: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            FontId::proportional(size),
            ink,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        painter.layout_job(job)
    };
    let title = line(&todo.title, 19.0, surface.text);
    let detail = line(&todo.detail, 15.0, surface.muted);
    let block = title.size().y + 4.0 + detail.size().y;
    let top = rect.center().y - block / 2.0;
    if todo.urgent {
        painter.circle_filled(
            Pos2::new(rect.left() - 18.0, top + title.size().y / 2.0),
            4.0,
            theme::urgent(dark),
        );
    }
    let under = Pos2::new(rect.left(), top + title.size().y + 4.0);
    painter.galley(Pos2::new(rect.left(), top), title, surface.text);
    painter.galley(under, detail, surface.muted);
    response
}

/// Un repère, dans sa colonne. Vrai si son action est cliquée.
fn glance(ui: &mut egui::Ui, slot: egui::Rect, glance: &Glance, surface: &Surface) -> bool {
    let mut column = ui.new_child(egui::UiBuilder::new().max_rect(slot).id_salt(glance.action));
    let ui = &mut column;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add(
        egui::Label::new(RichText::new(&glance.label).size(13.0).color(surface.muted)).truncate(),
    );
    ui.add_space(4.0);
    let mut value = egui::text::LayoutJob::simple_singleline(
        glance.value.clone(),
        FontId::proportional(17.0),
        surface.text,
    );
    if !glance.note.is_empty() {
        value.append(
            &glance.note,
            8.0,
            egui::TextFormat::simple(FontId::proportional(14.0), surface.muted),
        );
    }
    ui.add(egui::Label::new(value).truncate());
    widgets::text_button(ui, glance.action, 14.0, surface.accent, 0.0).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_page_respire_puis_se_resserre() {
        // Trois tâches dans une fenêtre ordinaire : tout l'espace prévu.
        let (top, row) = spacing(640.0, 3);
        assert_eq!((top, row), (TOP, ROW));
        // Cinq : les lignes se resserrent, tout tient encore.
        let (top, row) = spacing(640.0, 5);
        assert_eq!(top, 0.0);
        assert!((ROW_MIN..ROW).contains(&row));
        assert!(TITLE + 5.0 * row + GLANCES_GAP + GLANCES <= 640.0);
        // Dix : la page défile, les lignes restent lisibles.
        assert_eq!(spacing(640.0, 10), (0.0, ROW_MIN));
        assert_eq!(spacing(640.0, 0).0, TOP);
    }

    #[test]
    fn la_date_commence_par_une_majuscule() {
        assert_eq!(long_date("2027-01-05"), "Mardi 5 janvier");
    }
}

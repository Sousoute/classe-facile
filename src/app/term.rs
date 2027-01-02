//! Bilan d'un élève : la courbe de ses notes, ses chiffres et son
//! appréciation, pour un trimestre ou l'année. Le même panneau sert dans la
//! fiche de réunion et dans la fenêtre ouverte depuis le carnet.

use super::*;
use crate::dates;
use crate::report_pdf::{NAVY, Sheet, terms_pdf};
use crate::term::{Term, every, signed};

const YEAR: &str = "Année";
const CHART: f32 = 232.0;

#[derive(Default)]
pub(crate) struct TermView {
    /// Élève montré dans la fenêtre.
    open: Option<u64>,
    /// Période choisie (`YEAR` : l'année) ; sinon la dernière qui a des notes.
    period: Option<String>,
    hide_class: bool,
}

impl TermView {
    /// La fenêtre montrait un élève de la classe quittée.
    pub(crate) fn forget_class(&mut self) {
        self.open = None;
        self.period = None;
    }
}

impl ClasseFacileApp {
    /// Ouvre le bilan d'un élève depuis le carnet, sur la période affichée.
    pub(crate) fn open_term(&mut self, student: u64) {
        self.term.open = Some(student);
        self.term.period = Some(if self.selected_period == gradebook::ALL_TABS {
            YEAR.to_owned()
        } else {
            self.selected_period.clone()
        });
    }

    pub(crate) fn open_first_term(&mut self) {
        match self
            .current()
            .and_then(|c| c.students.first())
            .map(|s| s.id)
        {
            Some(id) => self.open_term(id),
            None => self.toast("Ajoutez d’abord des élèves."),
        }
    }

    /// Fenêtre du bilan : d'un élève au suivant, sans quitter le carnet.
    pub(super) fn term_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.term.open else { return };
        let order = self.data.student_order;
        let names: Vec<(u64, String)> = self
            .current()
            .map(|c| {
                let all = c.students.iter();
                all.map(|s| (s.id, s.display_name(order))).collect()
            })
            .unwrap_or_default();
        let Some(at) = names.iter().position(|(i, _)| *i == id) else {
            self.term.open = None;
            return;
        };
        let mut open = true;
        let mut wanted = at;
        egui::Window::new("Bilan de l’élève")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, navbar::HEIGHT / 2.0])
            .show(ctx, |ui| {
                let screen = ctx.content_rect();
                ui.set_width((screen.width() - 80.0).min(760.0));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    egui::ComboBox::from_id_salt("term_student")
                        .width(260.0)
                        .selected_text(&names[at].1)
                        .show_ui(ui, |ui| {
                            for (k, (_, name)) in names.iter().enumerate() {
                                ui.selectable_value(&mut wanted, k, name);
                            }
                        });
                    ui.add_enabled_ui(at > 0, |ui| {
                        if widgets::icon_button(ui, Icon::ChevronLeft, "Élève précédent").clicked()
                        {
                            wanted = at - 1;
                        }
                    });
                    ui.add_enabled_ui(at + 1 < names.len(), |ui| {
                        if widgets::icon_button(ui, Icon::ChevronRight, "Élève suivant").clicked()
                        {
                            wanted = at + 1;
                        }
                    });
                });
                ui.add_space(8.0);
                let room = screen.height() - navbar::HEIGHT - 170.0;
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .show(ui, |ui| self.term_panel(ui, id));
            });
        if !open {
            self.term.open = None;
        } else if wanted != at {
            self.term.open = Some(names[wanted].0);
        }
    }

    /// Le bilan lui-même : période, courbe, chiffres, appréciation, PDF.
    pub(super) fn term_panel(&mut self, ui: &mut egui::Ui, student: u64) {
        let Some(class) = self.current() else { return };
        let mut choices: Vec<String> = crate::term::periods(class)
            .into_iter()
            .map(str::to_owned)
            .collect();
        if choices.is_empty() {
            return;
        }
        let last = choices.len() - 1;
        if choices.len() > 1 {
            choices.push(YEAR.to_owned());
        }
        let chosen = self
            .term
            .period
            .as_ref()
            .and_then(|p| choices.iter().position(|c| c == p))
            .unwrap_or(last);
        let period = Some(choices[chosen].clone()).filter(|p| p != YEAR);
        let term = crate::term::of(class, student, period.as_deref(), dates::today());
        let dark = ui.visuals().dark_mode;
        let mut pdf = None;
        ui.horizontal_wrapped(|ui| {
            let labels: Vec<&str> = choices.iter().map(String::as_str).collect();
            if let Some(i) = widgets::segmented(ui, &labels, chosen) {
                self.term.period = Some(choices[i].clone());
            }
            ui.add_space(10.0);
            let mut with_class = !self.term.hide_class;
            if toggle(ui, &mut with_class, "Moyenne de la classe (pointillés)").changed() {
                self.term.hide_class = !with_class;
            }
            ui.add_space(10.0);
            ui.menu_button("Bilan en PDF", |ui| {
                let one = ui.add_enabled(term.is_some(), egui::Button::new("Cet élève…"));
                if one.clicked() {
                    pdf = Some(Some(student));
                    ui.close();
                }
                if ui.button("Toute la classe…").clicked() {
                    pdf = Some(None);
                    ui.close();
                }
            });
        });
        ui.add_space(12.0);
        match &term {
            Some(term) => {
                let with_class = !self.term.hide_class;
                term_figures(ui, term, with_class);
                ui.add_space(8.0);
                term_chart(ui, term, with_class);
                if !term.appreciation.is_empty() {
                    ui.add_space(8.0);
                    let text = RichText::new(&term.appreciation).color(theme::text(dark));
                    ui.add(egui::Label::new(text).wrap());
                }
            }
            None => {
                let text = "Aucune note pour cet élève sur cette période.";
                ui.label(RichText::new(text).color(theme::muted(dark)));
            }
        }
        if let Some(only) = pdf {
            self.export_terms(period.as_deref(), only);
        }
    }

    /// Bilans en PDF : d'un élève, ou de tous ceux qui ont une note.
    fn export_terms(&mut self, period: Option<&str>, only: Option<u64>) {
        let Some(class) = self.current() else { return };
        let today = dates::today();
        let year = crate::national::school_year(&crate::library::today());
        let sheets: Vec<Sheet> = class
            .students
            .iter()
            .filter(|s| only.is_none_or(|id| s.id == id))
            .filter_map(|s| {
                Some(Sheet {
                    name: format!("{} {}", s.first.trim(), s.last.trim())
                        .trim()
                        .to_owned(),
                    class_name: class.name.clone(),
                    school: self.data.school_name.clone(),
                    year: year.clone(),
                    term: crate::term::of(class, s.id, period, today)?,
                    with_class: !self.term.hide_class,
                })
            })
            .collect();
        let Some(first) = sheets.first() else {
            self.toast("Aucune note sur cette période.");
            return;
        };
        let short = crate::meeting::short_period(first.term.title());
        let file = match (only, &sheets[..]) {
            (Some(_), [one]) => format!("Bilan {short} - {}.pdf", one.name),
            _ => format!("Bilans {short} - {}.pdf", first.class_name),
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(file.replace(['/', '\\', ':'], "-"))
            .save_file()
        else {
            return;
        };
        match fs::write(&path, terms_pdf(&sheets, NAVY)) {
            Ok(()) => {
                self.toast(match sheets.len() {
                    1 => "Bilan enregistré.".to_owned(),
                    n => format!("{n} bilans enregistrés."),
                });
                crate::desktop::open_with_system(&path);
            }
            Err(error) => self.toast(format!("Enregistrement impossible : {error}.")),
        }
    }
}

/// « 14,38 · classe 13,54 · +1,25 depuis le trimestre 1 · 5 notes sur 6 ».
fn term_figures(ui: &mut egui::Ui, term: &Term, with_class: bool) {
    let dark = ui.visuals().dark_mode;
    let muted = theme::muted(dark);
    let average = crate::podium::average_text;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        ui.label(
            RichText::new(term.average.map_or("—".into(), average))
                .size(28.0)
                .family(theme::bold())
                .color(theme::accent_text(dark)),
        );
        let mut notes = Vec::new();
        if let Some(class) = term.class_average.filter(|_| with_class) {
            notes.push(format!("classe {}", average(class)));
        }
        if let Some((since, delta)) = &term.change {
            notes.push(format!(
                "{} depuis le {}",
                signed(*delta),
                since.to_lowercase()
            ));
        }
        let (n, of) = (term.scored(), term.marks.len());
        notes.push(format!("{n} note{} sur {of}", if n > 1 { "s" } else { "" }));
        ui.label(RichText::new(notes.join("  ·  ")).size(14.0).color(muted));
    });
}

/// La courbe ; le survol d'une note dit de quelle évaluation il s'agit.
fn term_chart(ui: &mut egui::Ui, term: &Term, with_class: bool) {
    let dark = ui.visuals().dark_mode;
    let (ink, muted, accent) = (theme::text(dark), theme::muted(dark), theme::accent(dark));
    let size = Vec2::new(ui.available_width(), CHART);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let plot = egui::Rect::from_min_max(
        rect.min + Vec2::new(30.0, 26.0),
        rect.max - Vec2::new(6.0, 26.0),
    );
    let at = |v: f32| plot.bottom() - v.clamp(0.0, 20.0) / 20.0 * plot.height();
    for tick in [0.0, 5.0, 10.0, 15.0, 20.0] {
        let width = if tick == 10.0 { 1.6 } else { 1.0 };
        painter.hline(
            plot.x_range(),
            at(tick),
            Stroke::new(width, theme::border(dark)),
        );
        painter.text(
            Pos2::new(plot.left() - 8.0, at(tick)),
            egui::Align2::RIGHT_CENTER,
            format_score(tick),
            FontId::proportional(12.0),
            muted,
        );
    }
    let marks = &term.marks;
    let step = plot.width() / marks.len().max(1) as f32;
    let x = |i: usize| plot.left() + step * (i as f32 + 0.5);
    if term.period.is_none() {
        for (i, mark) in marks.iter().enumerate() {
            if i == 0 || marks[i - 1].period != mark.period {
                let left = plot.left() + step * i as f32;
                if i > 0 {
                    let stroke = Stroke::new(1.0, theme::control_stroke(dark));
                    painter.vline(left, rect.top()..=plot.bottom(), stroke);
                }
                painter.text(
                    Pos2::new(left + 6.0, rect.top()),
                    egui::Align2::LEFT_TOP,
                    crate::meeting::short_period(&mark.period),
                    theme::bold_font(12.0),
                    muted,
                );
            }
        }
    }
    let line = |value: &dyn Fn(usize) -> Option<f32>| -> Vec<Pos2> {
        (0..marks.len())
            .filter_map(|i| Some(Pos2::new(x(i), at(value(i)?))))
            .collect()
    };
    if with_class {
        let class = line(&|i| marks[i].class);
        painter.extend(egui::Shape::dashed_line(
            &class,
            Stroke::new(1.5, muted),
            5.0,
            4.0,
        ));
        for p in class {
            painter.circle_filled(p, 2.2, muted);
        }
    }
    let own = line(&|i| marks[i].on_20);
    painter.add(egui::Shape::line(own, Stroke::new(2.5, accent)));
    let hovered = response
        .hover_pos()
        .filter(|p| p.x >= plot.left())
        .map(|p| ((p.x - plot.left()) / step) as usize)
        .filter(|i| *i < marks.len());
    let (values, days) = (
        every(marks.len(), step, 34.0),
        every(marks.len(), step, 58.0),
    );
    // Serrées, les valeurs couvriraient la courbe : le survol les donne.
    for (i, mark) in marks.iter().enumerate() {
        let point = Pos2::new(x(i), at(mark.on_20.unwrap_or(0.0)));
        let big = if hovered == Some(i) { 1.5 } else { 0.0 };
        match mark.on_20 {
            Some(v) => {
                painter.circle_filled(point, 4.5 + big, accent);
                // Sous le point quand la classe passe juste au-dessus.
                let crowded =
                    with_class && mark.class.is_some_and(|c| c > v && c - v < 2.8) && v > 2.5;
                let (shift, align) = if crowded {
                    (7.0, egui::Align2::CENTER_TOP)
                } else {
                    (-7.0, egui::Align2::CENTER_BOTTOM)
                };
                if values == 1 {
                    let to = point + Vec2::new(0.0, shift);
                    painter.text(to, align, format_score(v), theme::bold_font(13.0), ink);
                }
            }
            None => {
                let ring = Stroke::new(1.5, muted);
                painter.circle(point, 3.5 + big, theme::card_fill(dark), ring);
                if values == 1 && mark.written != "—" {
                    painter.text(
                        point - Vec2::new(0.0, 7.0),
                        egui::Align2::CENTER_BOTTOM,
                        &mark.written,
                        FontId::proportional(11.0),
                        muted,
                    );
                }
            }
        }
        if i % days == 0 {
            painter.text(
                Pos2::new(x(i), rect.bottom()),
                egui::Align2::CENTER_BOTTOM,
                &mark.date,
                FontId::proportional(12.0),
                muted,
            );
        }
    }
    if let Some(mark) = hovered.map(|i| &marks[i]) {
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(&mark.title).family(theme::bold()));
            let mut detail = vec![mark.written.clone()];
            if let Some(class) = mark.class.filter(|_| with_class) {
                detail.push(format!("classe {}", crate::podium::average_text(class)));
            }
            detail.push(format!("coefficient {}", format_score(mark.coefficient)));
            ui.label(RichText::new(detail.join("  ·  ")).color(muted));
        });
    }
}

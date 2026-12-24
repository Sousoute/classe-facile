//! Corps de la fiche : l'araignée et les matières du trimestre affiché, côte
//! à côte ; la correction du bulletin dessous.
use super::*;
use crate::meeting::Trend;

/// Ce que demandent les liens de la carte « Matières ».
enum Request {
    Edit(String),
    Remove(String),
    Reread(String),
}

impl ClasseFacileApp {
    pub(super) fn meeting_body(
        &mut self,
        ui: &mut egui::Ui,
        student_id: u64,
        bulletins: &[Bulletin],
        shown: &Bulletin,
    ) {
        let axes = crate::bulletin::subject_names(bulletins);
        let total = ui.available_width();
        let wide = total >= 820.0;
        let chart_w = if wide {
            (total * 0.4).clamp(300.0, 440.0)
        } else {
            total
        };
        let mut request = None;
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.vertical(|ui| self.meeting_profile(ui, chart_w, bulletins, shown, &axes));
                ui.vertical(|ui| {
                    request = self.meeting_subjects(ui, bulletins, shown, &axes);
                });
            });
        } else {
            self.meeting_profile(ui, chart_w, bulletins, shown, &axes);
            ui.add_space(12.0);
            request = self.meeting_subjects(ui, bulletins, shown, &axes);
        }
        match request {
            Some(Request::Edit(period)) => self.open_bulletin_editor(student_id, &period),
            Some(Request::Reread(period)) => self.reread_synthesis(student_id, &period),
            Some(Request::Remove(period)) => self.remove_bulletin(student_id, &period),
            None => {}
        }
        if let Some(draft) = &self.meeting.draft {
            // Un historique de frappe par bulletin : Ctrl+Z ne ramène pas le
            // texte d'un autre élève.
            let id = ("bulletin", student_id, draft.period.clone());
            ui.add_space(12.0);
            ui.push_id(id, |ui| self.bulletin_editor(ui));
        }
    }

    /// L'araignée : le trimestre affiché, le précédent en pâle, la classe en
    /// pointillés.
    fn meeting_profile(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        bulletins: &[Bulletin],
        shown: &Bulletin,
        axes: &[String],
    ) {
        let dark = ui.visuals().dark_mode;
        let value = crate::meeting::subject_value;
        let history = crate::meeting::bulletins_until(bulletins, &shown.period);
        let mut series = Vec::new();
        if !self.meeting.hide_class {
            series.push(Series {
                label: "classe".into(),
                color: CLASS,
                values: axes.iter().map(|a| value(shown, a, true)).collect(),
                dashed: true,
            });
        }
        if let [.., before, _] = history[..] {
            series.push(Series {
                label: short_period(&before.period),
                color: theme::mix(theme::accent(dark), theme::card_fill(dark), 0.6),
                values: axes.iter().map(|a| value(before, a, false)).collect(),
                dashed: false,
            });
        }
        series.push(Series {
            label: short_period(&shown.period),
            color: theme::accent(dark),
            values: axes.iter().map(|a| value(shown, a, false)).collect(),
            dashed: false,
        });
        Self::card(ui, |ui| {
            ui.set_width(width - 42.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Profil")
                        .size(15.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut class = !self.meeting.hide_class;
                    if toggle(ui, &mut class, RichText::new("Classe").size(12.5)).changed() {
                        self.meeting.hide_class = !class;
                    }
                });
            });
            if axes.len() < 3 {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Il faut au moins 3 matières pour dessiner le graphique : corrigez \
                         les moyennes du bulletin.",
                    )
                    .color(theme::muted(dark)),
                );
            } else {
                paint_radar(ui, width - 42.0, axes, &series);
            }
        });
    }

    /// Les matières du trimestre affiché : moyenne, barre avec le trait de la
    /// classe, évolution depuis le premier trimestre ; la synthèse dessous.
    fn meeting_subjects(
        &mut self,
        ui: &mut egui::Ui,
        bulletins: &[Bulletin],
        shown: &Bulletin,
        axes: &[String],
    ) -> Option<Request> {
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let history = crate::meeting::bulletins_until(bulletins, &shown.period);
        let mut request = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Matières")
                        .size(15.0)
                        .family(theme::bold())
                        .color(theme::text(dark)),
                );
                ui.label(RichText::new(&shown.period).size(12.5).color(muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Self::quiet_button(ui, "Retirer") {
                        request = Some(Request::Remove(shown.period.clone()));
                    }
                    if Self::quiet_button(ui, "Corriger") {
                        request = Some(Request::Edit(shown.period.clone()));
                    }
                    if Path::new(&shown.path).is_file() && Self::quiet_button(ui, "Voir le PDF") {
                        crate::desktop::open_with_system(&shown.path);
                    }
                });
            });
            ui.add_space(6.0);
            let table = Table::new(ui, axes, history.len() > 1);
            table.header(ui, &short_period(&shown.period));
            for axis in axes {
                let values: Vec<Option<f32>> = history
                    .iter()
                    .map(|b| crate::meeting::subject_value(b, axis, false))
                    .collect();
                let comment = shown
                    .subjects
                    .iter()
                    .find(|s| &s.name == axis)
                    .map(|s| s.comment.trim())
                    .filter(|c| !c.is_empty());
                let open = self.meeting.subject.as_deref() == Some(axis.as_str());
                let row = table.row(
                    ui,
                    axis,
                    crate::meeting::subject_value(shown, axis, false),
                    crate::meeting::subject_value(shown, axis, true),
                    crate::meeting::evolution(&values),
                    false,
                );
                if let Some(comment) = comment {
                    let row = row.on_hover_text("Cliquer pour lire l'appréciation");
                    if row.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if row.clicked() {
                        self.meeting.subject = (!open).then(|| axis.clone());
                    }
                    if open {
                        ui.add(
                            egui::Label::new(
                                RichText::new(comment)
                                    .size(13.0)
                                    .italics()
                                    .color(theme::text(dark)),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                    }
                }
            }
            table.row(
                ui,
                "Moyenne générale",
                shown.general,
                shown.class_general,
                crate::meeting::evolution(&history.iter().map(|b| b.general).collect::<Vec<_>>()),
                true,
            );
            if shown.subjects.iter().any(|s| !s.comment.trim().is_empty()) {
                ui.label(
                    RichText::new("Un clic sur une matière montre l'appréciation du professeur.")
                        .size(12.0)
                        .color(muted),
                );
            }
            ui.add_space(10.0);
            if let Some(r) = synthesis::synthesis(ui, shown, dark) {
                request = Some(match r {
                    synthesis::SynthesisAction::Edit(p) => Request::Edit(p),
                    synthesis::SynthesisAction::Reread(p) => Request::Reread(p),
                });
            }
        });
        request
    }

    fn remove_bulletin(&mut self, student_id: u64, period: &str) {
        self.push_undo_snapshot();
        if let Some(student) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == student_id))
        {
            student.bulletins.retain(|b| b.period != period);
        }
        if self
            .meeting
            .draft
            .as_ref()
            .is_some_and(|d| d.period == period)
        {
            self.meeting.draft = None;
        }
        save(&self.data);
        self.toast(format!(
            "Bulletin du {period} retiré (Annuler pour le récupérer)."
        ));
    }
}

/// Colonnes du tableau des matières, mesurées une fois.
struct Table {
    left: f32,
    width: f32,
    name: f32,
    /// Largeur de la colonne « Évolution » : nulle avec un seul trimestre.
    evolution: f32,
}

const VALUE: f32 = 44.0;
const CLASS_W: f32 = 48.0;
const ROW: f32 = 34.0;

impl Table {
    fn new(ui: &egui::Ui, axes: &[String], evolution: bool) -> Self {
        let name = axes
            .iter()
            .map(String::as_str)
            .chain(["Moyenne générale"])
            .map(|a| {
                ui.painter()
                    .layout_no_wrap(a.to_owned(), theme::bold_font(14.0), Color32::WHITE)
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max)
            .min(190.0)
            + 12.0;
        Self {
            left: ui.cursor().left(),
            width: ui.available_width(),
            name,
            evolution: if evolution { 64.0 } else { 0.0 },
        }
    }

    fn bar_span(&self) -> (f32, f32) {
        let start = self.left + self.name + VALUE + 14.0;
        let end = self.left + self.width - CLASS_W - self.evolution - 14.0;
        (start, end.max(start + 40.0))
    }

    fn header(&self, ui: &mut egui::Ui, period: &str) {
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(self.width, 22.0), egui::Sense::hover());
        let painter = ui.painter();
        let font = FontId::proportional(12.0);
        let y = rect.center().y;
        painter.text(
            Pos2::new(self.left, y),
            egui::Align2::LEFT_CENTER,
            "Matière",
            font.clone(),
            muted,
        );
        painter.text(
            Pos2::new(self.left + self.name + VALUE, y),
            egui::Align2::RIGHT_CENTER,
            period,
            font.clone(),
            muted,
        );
        let (start, _) = self.bar_span();
        painter.line_segment(
            [Pos2::new(start, y - 6.0), Pos2::new(start, y + 6.0)],
            Stroke::new(2.0, theme::text(dark)),
        );
        painter.text(
            Pos2::new(start + 6.0, y),
            egui::Align2::LEFT_CENTER,
            "trait : moyenne de la classe",
            font.clone(),
            muted,
        );
        painter.text(
            Pos2::new(self.left + self.width - self.evolution, y),
            egui::Align2::RIGHT_CENTER,
            "Classe",
            font.clone(),
            muted,
        );
        if self.evolution > 0.0 {
            painter.text(
                Pos2::new(self.left + self.width, y),
                egui::Align2::RIGHT_CENTER,
                "Évolution",
                font,
                muted,
            );
        }
    }

    fn row(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        own: Option<f32>,
        class: Option<f32>,
        evolution: Option<(Trend, String)>,
        total: bool,
    ) -> egui::Response {
        let dark = ui.visuals().dark_mode;
        let muted = theme::muted(dark);
        let text = theme::text(dark);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(self.width, ROW), egui::Sense::click());
        let painter = ui.painter();
        painter.line_segment(
            [rect.left_top(), rect.right_top()],
            Stroke::new(1.0, theme::border(dark)),
        );
        if response.hovered() {
            painter.rect_filled(rect, 4, theme::hover_fill(dark).gamma_multiply(0.6));
        }
        let y = rect.center().y;
        let font = if total {
            theme::bold_font(14.0)
        } else {
            FontId::proportional(14.0)
        };
        let name = painter.layout(label.to_owned(), font, text, self.name - 8.0);
        painter.galley(Pos2::new(self.left, y - name.size().y / 2.0), name, text);
        let score = |v: Option<f32>| {
            v.map(crate::model::format_score)
                .unwrap_or_else(|| "—".into())
        };
        painter.text(
            Pos2::new(self.left + self.name + VALUE, y),
            egui::Align2::RIGHT_CENTER,
            score(own),
            theme::bold_font(14.0),
            text,
        );
        let (start, end) = self.bar_span();
        let track = egui::Rect::from_min_max(Pos2::new(start, y - 4.0), Pos2::new(end, y + 4.0));
        let x = |v: f32| start + (end - start) * (v / 20.0).clamp(0.0, 1.0);
        painter.rect_filled(track, 4, theme::track(dark));
        if let Some(v) = own {
            painter.rect_filled(
                egui::Rect::from_min_max(track.min, Pos2::new(x(v), track.max.y)),
                4,
                theme::accent(dark),
            );
        }
        if let Some(c) = class {
            painter.line_segment(
                [Pos2::new(x(c), y - 8.0), Pos2::new(x(c), y + 8.0)],
                Stroke::new(2.0, text),
            );
        }
        painter.text(
            Pos2::new(self.left + self.width - self.evolution, y),
            egui::Align2::RIGHT_CENTER,
            score(class),
            FontId::proportional(14.0),
            muted,
        );
        if let Some((trend, label)) = evolution {
            let color = match trend {
                Trend::Up => theme::accent_text(dark),
                Trend::Down => theme::warn_text(dark),
                Trend::Same | Trend::About => muted,
            };
            painter.text(
                Pos2::new(self.left + self.width, y),
                egui::Align2::RIGHT_CENTER,
                label,
                FontId::proportional(12.5),
                color,
            );
        }
        response
    }
}

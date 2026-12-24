//! La classe domaine par domaine, et le groupe choisi.
use super::*;

impl ClasseFacileApp {
    pub(super) fn national_class(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[Line],
        evals: &[&NationalEval],
        names: &[String],
        dark: bool,
    ) {
        let subject = self.national.subject;
        let evaluated = evals.len();
        let mut clicked = None;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(card_title(
                format!("La classe en {}", subject.label().to_lowercase()),
                dark,
            ));
            ui.label(
                RichText::new(format!(
                    "{evaluated} élève{} • cliquez sur une couleur pour voir le groupe",
                    if evaluated > 1 { "s" } else { "" }
                ))
                .color(theme::muted(dark)),
            );
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, name) in names.iter().enumerate() {
                let counts = crate::national::band_counts(evals, i);
                ui.horizontal(|ui| {
                    left_label(
                        ui,
                        [250.0, 26.0],
                        egui::Label::new(RichText::new(name).color(theme::text(dark))).truncate(),
                    );
                    if let Some(pick) = self.band_bar(ui, i, &counts, dark) {
                        clicked = Some(pick);
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(254.0);
                for level in crate::national::BANDS {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 3.0, band_color(level, dark));
                    let label = level.map_or("Pas d’évaluation", Level::label);
                    ui.label(RichText::new(label).size(12.5).color(theme::muted(dark)));
                    ui.add_space(8.0);
                }
            });
        });
        if let Some(pick) = clicked {
            self.national.filter = if self.national.filter == Some(pick) {
                None
            } else {
                Some(pick)
            };
        }
        if let Some((domain, level)) = self.national.filter {
            ui.add_space(12.0);
            self.national_group(ui, lines, names, domain, level, dark);
        }
    }

    /// Barre d'un domaine : un segment par niveau, cliquable. Renvoie le
    /// segment cliqué.
    fn band_bar(
        &self,
        ui: &mut egui::Ui,
        domain: usize,
        counts: &[(Option<Level>, usize)],
        dark: bool,
    ) -> Option<(usize, Option<Level>)> {
        let mut clicked = None;
        let width = ui.available_width().max(200.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), egui::Sense::click());
        let total: usize = counts.iter().map(|c| c.1).sum();
        let mut x = rect.left();
        for &(level, n) in counts {
            if n == 0 {
                continue;
            }
            let w = rect.width() * n as f32 / total.max(1) as f32;
            let seg =
                egui::Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, rect.height()));
            let selected = self.national.filter == Some((domain, level));
            let mut fill = band_color(level, dark);
            let hovered = response.hover_pos().is_some_and(|p| seg.contains(p));
            if !(selected || hovered) && self.national.filter.is_some() {
                fill = fill.gamma_multiply(0.55);
            }
            ui.painter()
                .rect_filled(seg.shrink2(Vec2::new(1.0, 0.0)), 5.0, fill);
            if selected {
                ui.painter().rect_stroke(
                    seg.shrink(1.0),
                    5.0,
                    Stroke::new(2.0, theme::text(dark)),
                    egui::StrokeKind::Inside,
                );
            }
            if w > 22.0 {
                ui.painter().text(
                    seg.center(),
                    egui::Align2::CENTER_CENTER,
                    n.to_string(),
                    theme::bold_font(13.0),
                    if level.is_none() {
                        theme::text(dark)
                    } else {
                        Color32::WHITE
                    },
                );
            }
            if response.clicked()
                && response
                    .interact_pointer_pos()
                    .is_some_and(|p| seg.contains(p))
            {
                clicked = Some((domain, level));
            }
            x += w;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        clicked
    }

    /// Les élèves d'un niveau dans un domaine ; un clic ouvre leur fiche.
    fn national_group(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[Line],
        names: &[String],
        domain: usize,
        level: Option<Level>,
        dark: bool,
    ) {
        let group: Vec<&Line> = lines
            .iter()
            .filter(|l| {
                l.eval
                    .is_some_and(|e| crate::national::level_in(e, domain) == level)
            })
            .collect();
        let mut close = false;
        Self::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} • {} ({})",
                        names.get(domain).map(String::as_str).unwrap_or(""),
                        level.map_or("Pas d’évaluation", Level::label),
                        group.len()
                    ))
                    .size(16.0)
                    .family(theme::bold())
                    .color(level_color(level, dark)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fermer").clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for line in &group {
                    if ui.button(line.name).clicked() {
                        self.national.student = Some(line.id);
                    }
                }
            });
        });
        if close {
            self.national.filter = None;
        }
    }
}

//! Dessin de la grille : en-tête des niveaux, puis une ligne par critère.

use super::*;

impl ClasseFacileApp {
    /// Dessine la grille ; renvoie la case touchée (critère, niveau).
    pub(super) fn paint_rubric_grid(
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

    pub(super) fn paint_rubric_rows(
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
}

//! Graphique en araignée des moyennes.
use super::*;
use crate::meeting::short_name;

pub(super) struct Series {
    pub(super) label: String,
    pub(super) color: Color32,
    pub(super) values: Vec<Option<f32>>,
    pub(super) dashed: bool,
}

/// Graphique en araignée : un axe par matière, de 0 (centre) à 20.
pub(super) fn paint_radar(ui: &mut egui::Ui, width: f32, axes: &[String], series: &[Series]) {
    let dark = ui.visuals().dark_mode;
    let height = width * 0.86;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let n = axes.len();
    // Place pour le nom le plus large à gauche et à droite : sans elle, un nom
    // comme « Arts plast. » est rogné par le bord du graphique.
    let side = axes
        .iter()
        .map(|a| {
            ui.painter()
                .layout_no_wrap(
                    short_name(a).to_owned(),
                    theme::bold_font(13.0),
                    Color32::WHITE,
                )
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let radius = (height / 2.0 - 34.0).min(width / 2.0 - (side + 14.0).max(70.0));
    let dir = |k: usize| {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / n as f32;
        Vec2::new(a.cos(), a.sin())
    };
    let at = |k: usize, v: f32| center + dir(k) * radius * (v.clamp(0.0, 20.0) / 20.0);
    let grid = theme::border(dark);
    let muted = theme::muted(dark);

    for ring in [5.0, 10.0, 15.0, 20.0] {
        let points = (0..n).map(|k| at(k, ring)).collect::<Vec<_>>();
        let stroke = if ring == 10.0 {
            Stroke::new(1.6, theme::muted(dark).gamma_multiply(0.6))
        } else {
            Stroke::new(1.0, grid)
        };
        painter.add(egui::Shape::closed_line(points, stroke));
        painter.text(
            at(0, ring) + Vec2::new(4.0, 0.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{ring:.0}"),
            FontId::proportional(10.0),
            muted,
        );
    }
    for (k, axis) in axes.iter().enumerate() {
        painter.line_segment([center, at(k, 20.0)], Stroke::new(1.0, grid));
        let d = dir(k);
        let anchor = egui::Align2([
            if d.x > 0.3 {
                egui::Align::Min
            } else if d.x < -0.3 {
                egui::Align::Max
            } else {
                egui::Align::Center
            },
            if d.y > 0.3 {
                egui::Align::Min
            } else if d.y < -0.3 {
                egui::Align::Max
            } else {
                egui::Align::Center
            },
        ]);
        painter.text(
            center + d * (radius + 10.0),
            anchor,
            short_name(axis),
            theme::bold_font(13.0),
            theme::text(dark),
        );
    }

    let hover = response.hover_pos();
    let mut tip: Option<(Pos2, String)> = None;
    for s in series {
        // Remplissage en éventail depuis le centre : juste même si la forme
        // n'est pas convexe ; un trou là où la moyenne manque.
        if !s.dashed {
            let mut mesh = egui::Mesh::default();
            let fill = s.color.gamma_multiply(0.16);
            for k in 0..n {
                let j = (k + 1) % n;
                if let (Some(a), Some(b)) = (s.values[k], s.values[j]) {
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(center, fill);
                    mesh.colored_vertex(at(k, a), fill);
                    mesh.colored_vertex(at(j, b), fill);
                    mesh.add_triangle(base, base + 1, base + 2);
                }
            }
            painter.add(mesh);
        }
        for k in 0..n {
            let j = (k + 1) % n;
            if let (Some(a), Some(b)) = (s.values[k], s.values[j]) {
                let segment = [at(k, a), at(j, b)];
                if s.dashed {
                    painter.extend(egui::Shape::dashed_line(
                        &segment,
                        Stroke::new(2.0, s.color),
                        6.0,
                        4.0,
                    ));
                } else {
                    painter.line_segment(segment, Stroke::new(2.5, s.color));
                }
            }
        }
        for (k, value) in s.values.iter().enumerate() {
            if let Some(v) = *value {
                let p = at(k, v);
                if s.dashed {
                    painter.circle_stroke(p, 3.0, Stroke::new(1.5, s.color));
                } else {
                    painter.circle_filled(p, 4.0, s.color);
                }
                if hover.is_some_and(|h| h.distance(p) < 9.0) {
                    tip = Some((
                        p,
                        format!(
                            "{} — {} : {}",
                            axes[k],
                            s.label,
                            crate::model::format_score(v)
                        ),
                    ));
                }
            }
        }
    }
    // Légende.
    let mut x = rect.left() + 4.0;
    for s in series {
        let y = rect.bottom() - 10.0;
        if s.dashed {
            painter.extend(egui::Shape::dashed_line(
                &[Pos2::new(x, y), Pos2::new(x + 22.0, y)],
                Stroke::new(2.0, s.color),
                5.0,
                3.0,
            ));
        } else {
            painter.line_segment(
                [Pos2::new(x, y), Pos2::new(x + 22.0, y)],
                Stroke::new(3.0, s.color),
            );
        }
        let galley = painter.layout_no_wrap(s.label.clone(), FontId::proportional(12.0), muted);
        let w = galley.size().x;
        painter.galley(
            Pos2::new(x + 28.0, y - galley.size().y / 2.0),
            galley,
            muted,
        );
        x += 28.0 + w + 18.0;
    }
    if let Some((p, text)) = tip {
        let galley = painter.layout_no_wrap(text, theme::bold_font(13.0), Color32::WHITE);
        let size = galley.size() + Vec2::new(12.0, 8.0);
        let mut min = p + Vec2::new(10.0, -size.y - 6.0);
        min.x = min.x.min(rect.right() - size.x);
        let bubble = egui::Rect::from_min_size(min, size);
        painter.rect_filled(bubble, 6.0, INK);
        painter.galley(bubble.min + Vec2::new(6.0, 4.0), galley, Color32::WHITE);
    }
}

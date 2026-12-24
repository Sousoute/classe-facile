//! Icônes vectorielles dessinées au trait (grille 24 × 24, façon « lucide »).
//! Les polices d’egui n’ont pas ces symboles : les émojis s’affichaient en carrés vides.
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Settings,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    More,
}

pub fn paint(painter: &egui::Painter, rect: Rect, which: Icon, color: Color32) {
    let scale = rect.width() / 24.0;
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x * scale, rect.top() + y * scale);
    let stroke = Stroke::new((1.8 * scale).max(1.2), color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    let circle = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(p(x, y), r * scale, stroke);
    };
    match which {
        Icon::Settings => {
            circle(12.0, 12.0, 3.0);
            circle(12.0, 12.0, 6.8);
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                line(&[
                    (12.0 + 6.8 * a.cos(), 12.0 + 6.8 * a.sin()),
                    (12.0 + 9.3 * a.cos(), 12.0 + 9.3 * a.sin()),
                ]);
            }
        }
        Icon::ChevronDown => line(&[(6.5, 9.5), (12.0, 15.0), (17.5, 9.5)]),
        Icon::ChevronLeft => line(&[(14.5, 6.5), (9.0, 12.0), (14.5, 17.5)]),
        Icon::ChevronRight => line(&[(9.5, 6.5), (15.0, 12.0), (9.5, 17.5)]),
        Icon::More => {
            for x in [5.0, 12.0, 19.0] {
                painter.circle_filled(p(x, 12.0), 1.9 * scale, color);
            }
        }
    }
}

/// Interrupteur « ouvert / fermé » compact, plus lisible qu’une case à cocher dans un tableau.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, accent: Color32, off: Color32) -> egui::Response {
    let size = Vec2::new(38.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let fill = egui::lerp(egui::Rgba::from(off)..=egui::Rgba::from(accent), t);
    ui.painter()
        .rect_filled(rect, rect.height() / 2.0, Color32::from(fill));
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter()
        .circle_filled(Pos2::new(x, rect.center().y), 8.0, Color32::WHITE);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Barre de progression fine (réponses reçues / élèves).
pub fn progress(ui: &mut egui::Ui, width: f32, ratio: f32, fill: Color32, track: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, track);
    let done = Rect::from_min_size(
        rect.min,
        Vec2::new(rect.width() * ratio.clamp(0.0, 1.0), rect.height()),
    );
    if done.width() > 0.0 {
        ui.painter().rect_filled(done, 3.0, fill);
    }
}

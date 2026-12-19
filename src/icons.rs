//! Icônes vectorielles dessinées au trait (grille 24 × 24, façon « lucide »).
//! Les polices d’egui n’ont pas ces symboles : les émojis s’affichaient en carrés vides.
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    Users,
    Grades,
    Seating,
    Wheel,
    Book,
    Library,
    Radar,
    Bank,
    Timer,
    Levels,
    Fluency,
    Diagnostic,
    Settings,
    Undo,
    Redo,
    ChevronDown,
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
    let closed = |points: &[(f32, f32)]| {
        painter.add(Shape::closed_line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    let circle = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(p(x, y), r * scale, stroke);
    };
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let steps = 24;
        let points = (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                p(x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        painter.add(Shape::line(points, stroke));
    };
    let rounded = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        painter.rect_stroke(
            Rect::from_min_max(p(x0, y0), p(x1, y1)),
            r * scale,
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    match which {
        Icon::Home => {
            line(&[(3.0, 11.0), (12.0, 3.5), (21.0, 11.0)]);
            line(&[(5.5, 9.5), (5.5, 20.5), (18.5, 20.5), (18.5, 9.5)]);
            line(&[(10.0, 20.5), (10.0, 14.5), (14.0, 14.5), (14.0, 20.5)]);
        }
        Icon::Users => {
            circle(9.0, 8.0, 3.5);
            arc(9.0, 20.5, 6.0, PI, TAU);
            circle(17.0, 9.0, 2.6);
            arc(17.5, 19.5, 4.5, 1.25 * PI, TAU);
        }
        Icon::Grades => {
            rounded(4.0, 4.0, 20.0, 20.0, 2.5);
            line(&[(4.0, 9.5), (20.0, 9.5)]);
            line(&[(4.0, 14.8), (20.0, 14.8)]);
            line(&[(10.0, 9.5), (10.0, 20.0)]);
        }
        Icon::Seating => {
            rounded(4.0, 4.0, 10.5, 10.5, 1.5);
            rounded(13.5, 4.0, 20.0, 10.5, 1.5);
            rounded(4.0, 13.5, 10.5, 20.0, 1.5);
            rounded(13.5, 13.5, 20.0, 20.0, 1.5);
        }
        Icon::Wheel => {
            circle(12.0, 12.0, 8.5);
            for k in 0..3 {
                let a = -PI / 2.0 + k as f32 * TAU / 3.0;
                line(&[(12.0, 12.0), (12.0 + 8.5 * a.cos(), 12.0 + 8.5 * a.sin())]);
            }
            painter.circle_filled(p(12.0, 12.0), 2.0 * scale, color);
        }
        Icon::Book => {
            closed(&[(12.0, 6.5), (3.0, 4.5), (3.0, 18.0), (12.0, 20.0)]);
            closed(&[(12.0, 6.5), (21.0, 4.5), (21.0, 18.0), (12.0, 20.0)]);
        }
        Icon::Library => {
            // Trois livres debout et un quatrième penché, sur une étagère.
            rounded(3.5, 5.0, 7.5, 19.0, 1.0);
            rounded(8.5, 3.5, 12.5, 19.0, 1.0);
            line(&[
                (13.5, 6.5),
                (17.2, 5.6),
                (20.6, 18.4),
                (16.9, 19.3),
                (13.5, 6.5),
            ]);
            line(&[(2.5, 21.0), (21.5, 21.0)]);
        }
        Icon::Radar => {
            // Toile d'araignée à cinq branches et le profil d'un élève.
            let at = |k: usize, r: f32| {
                let a = -PI / 2.0 + k as f32 * TAU / 5.0;
                (12.0 + r * a.cos(), 12.5 + r * a.sin())
            };
            closed(&(0..5).map(|k| at(k, 9.5)).collect::<Vec<_>>());
            for k in 0..5 {
                line(&[(12.0, 12.5), at(k, 9.5)]);
            }
            closed(&[at(0, 7.0), at(1, 4.5), at(2, 7.5), at(3, 3.5), at(4, 6.0)]);
        }
        Icon::Levels => {
            // Trois barres de longueurs inégales sur un axe, comme sur la fiche.
            line(&[(3.5, 3.0), (3.5, 21.0)]);
            rounded(3.5, 4.5, 17.0, 8.5, 1.5);
            rounded(3.5, 10.0, 10.0, 14.0, 1.5);
            rounded(3.5, 15.5, 20.5, 19.5, 1.5);
        }
        Icon::Bank => {
            // Une pièce marquée du signe euro.
            circle(12.0, 12.0, 9.0);
            arc(13.2, 12.0, 4.6, 0.85, TAU - 0.85);
            line(&[(6.6, 10.6), (12.6, 10.6)]);
            line(&[(6.6, 13.4), (12.6, 13.4)]);
        }
        Icon::Timer => {
            // Un chronomètre : cadran, bouton et aiguille.
            circle(12.0, 13.5, 8.0);
            line(&[(10.0, 2.5), (14.0, 2.5)]);
            line(&[(12.0, 2.5), (12.0, 5.5)]);
            line(&[(12.0, 13.5), (15.5, 10.0)]);
        }
        Icon::Fluency => {
            // Des lignes de texte et un petit chronomètre.
            line(&[(3.0, 5.0), (20.0, 5.0)]);
            line(&[(3.0, 10.5), (9.0, 10.5)]);
            line(&[(3.0, 16.0), (7.5, 16.0)]);
            circle(15.5, 15.5, 5.2);
            line(&[(14.0, 8.6), (17.0, 8.6)]);
            line(&[(15.5, 15.5), (15.5, 12.6)]);
        }
        Icon::Diagnostic => {
            // Une planchette à pince et deux lignes cochées.
            line(&[
                (6.0, 4.5),
                (18.0, 4.5),
                (18.0, 21.0),
                (6.0, 21.0),
                (6.0, 4.5),
            ]);
            line(&[(9.5, 3.0), (14.5, 3.0), (14.5, 6.0), (9.5, 6.0), (9.5, 3.0)]);
            line(&[(8.5, 11.5), (10.0, 13.0), (12.3, 10.2)]);
            line(&[(13.8, 11.8), (15.8, 11.8)]);
            line(&[(8.5, 16.8), (10.0, 18.3), (12.3, 15.5)]);
            line(&[(13.8, 17.1), (15.8, 17.1)]);
        }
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
        Icon::Undo | Icon::Redo => {
            let flip = |x: f32| if which == Icon::Redo { 24.0 - x } else { x };
            let mut points = Vec::new();
            for i in 0..=20 {
                let a = -PI / 2.0 + PI * i as f32 / 20.0;
                points.push((flip(13.0 + 6.0 * a.cos()), 12.0 + 6.0 * a.sin()));
            }
            points.insert(0, (flip(5.0), 6.0));
            points.push((flip(7.0), 18.0));
            line(&points);
            line(&[(flip(8.5), 2.5), (flip(5.0), 6.0), (flip(8.5), 9.5)]);
        }
        Icon::ChevronDown => line(&[(6.5, 9.5), (12.0, 15.0), (17.5, 9.5)]),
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

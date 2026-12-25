//! Le podium dessiné : la nuit, les marches, les photos et les noms. Sert à
//! l'aperçu de la page et à la cérémonie en plein écran.

use super::fireworks;
use crate::podium::{self, METALS, STEP_INK, STEP_W, Winner};
use crate::theme;
use eframe::egui::{
    Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2,
};
use std::f32::consts::TAU;

const NIGHT: Color32 = Color32::from_rgb(12, 18, 52);
const DUSK: Color32 = Color32::from_rgb(62, 36, 98);
const FLOOR: Color32 = Color32::from_rgb(30, 20, 58);
const SOFT: Color32 = Color32::from_rgb(203, 198, 230);

/// Ce qu'on voit d'une marche.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Seen {
    /// La marche seule.
    Empty,
    /// Un rond et un point d'interrogation : les noms restent à découvrir.
    Secret,
    /// Les élèves, dévoilés il y a tant de secondes.
    Shown(f32),
}

pub(super) struct Scene<'a> {
    pub(super) title: &'a str,
    pub(super) subtitle: &'a str,
    pub(super) winners: &'a [Winner],
    /// Photo de chacun ; `None` : ses initiales.
    pub(super) faces: &'a [Option<TextureHandle>],
    pub(super) averages: bool,
}

fn color((r, g, b): (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Où tombe le podium dans `rect` : milieu, sol, et valeur de l'unité.
#[derive(Clone, Copy)]
pub(super) struct Ground {
    pub(super) center: f32,
    pub(super) floor: f32,
    pub(super) unit: f32,
}

pub(super) fn ground(rect: Rect) -> Ground {
    // Au-dessus des photos, 2 unités de titre ; sous les marches, le sol.
    let unit = (rect.height() / (podium::HEIGHT + 2.75)).min(rect.width() / (3.0 * STEP_W + 1.2));
    Ground {
        center: rect.center().x,
        floor: rect.bottom() - 0.65 * unit,
        unit,
    }
}

/// Le ciel, quelques étoiles et le sol. `radius` : coins de l'aperçu.
pub(super) fn backdrop(painter: &Painter, rect: Rect, radius: f32) {
    let sky = |y: f32| theme::mix(NIGHT, DUSK, ((y - rect.top()) / rect.height()).powi(2));
    // Par tranches, plus fines dans les coins : le dégradé suit les coins.
    let mut cuts: Vec<f32> = (0..=24)
        .map(|i| rect.top() + rect.height() * i as f32 / 24.0)
        .collect();
    for i in 1..12 {
        let down = radius * (1.0 - (i as f32 / 12.0 * TAU / 4.0).cos());
        cuts.extend([rect.top() + down, rect.bottom() - down]);
    }
    cuts.sort_by(f32::total_cmp);
    let mut mesh = Mesh::default();
    for (i, y) in cuts.into_iter().enumerate() {
        let edge = (y - rect.top()).min(rect.bottom() - y);
        let inset = if edge < radius {
            radius - (radius * radius - (radius - edge).powi(2)).sqrt()
        } else {
            0.0
        };
        mesh.colored_vertex(Pos2::new(rect.left() + inset, y), sky(y));
        mesh.colored_vertex(Pos2::new(rect.right() - inset, y), sky(y));
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
    for i in 0..90u32 {
        let at = Pos2::new(
            rect.left() + rect.width() * podium::chance(i * 3 + 1000),
            rect.top() + rect.height() * 0.72 * podium::chance(i * 3 + 1001),
        );
        let size = rect.height() * (0.0007 + 0.0012 * podium::chance(i * 3 + 1002));
        painter.circle_filled(at, size.max(0.5), SOFT.gamma_multiply(0.55));
    }
}

fn font(size: f32, bold: bool) -> FontId {
    if bold {
        theme::bold_font(size)
    } else {
        FontId::proportional(size)
    }
}

/// Corps d'un texte, réduit s'il dépasse `width`.
fn fit(painter: &Painter, text: &str, size: f32, width: f32, bold: bool) -> f32 {
    let galley = painter.layout_no_wrap(text.to_owned(), font(size, bold), SOFT);
    if galley.size().x > width {
        size * width / galley.size().x * 0.985
    } else {
        size
    }
}

/// Un texte centré sur `at`.
fn line(painter: &Painter, at: Pos2, text: &str, size: f32, bold: bool, ink: Color32) {
    painter.text(at, Align2::CENTER_CENTER, text, font(size, bold), ink);
}

fn disc(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    text: &str,
    metal: [Color32; 3],
    ink: Color32,
) {
    painter.circle_filled(center, radius, metal[1]);
    painter.text(
        center,
        Align2::CENTER_CENTER,
        text,
        theme::bold_font(radius * 0.85),
        ink,
    );
}

/// Les marches et ce qu'elles portent. Rend la place de chaque élève visible.
pub(super) fn paint(
    painter: &Painter,
    rect: Rect,
    scene: &Scene,
    seen: impl Fn(u8) -> Seen,
) -> Vec<(usize, Rect)> {
    let Ground {
        center,
        floor,
        unit,
    } = ground(rect);
    let mut places = Vec::new();
    let wide = rect.width() - unit;
    let title = Pos2::new(center, rect.top() + 0.72 * unit);
    let size = fit(painter, scene.title, 0.62 * unit, wide, true);
    line(painter, title, scene.title, size, true, Color32::WHITE);
    let under = Pos2::new(center, rect.top() + 1.36 * unit);
    let size = fit(painter, scene.subtitle, 0.34 * unit, wide, false);
    line(painter, under, scene.subtitle, size, false, SOFT);

    // Le sol : une scène vue de face.
    let half = (1.5 * STEP_W + 0.45) * unit;
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(center - half, floor),
            Pos2::new(center + half, floor + 0.2 * unit),
        ),
        0.06 * unit,
        FLOOR,
    );
    let ink = color(STEP_INK);
    for step in podium::steps(scene.winners) {
        let metal = METALS[step.rank as usize - 1].map(color);
        let top = floor - step.height * unit;
        let middle = center + step.x * unit;
        let face = Rect::from_min_max(
            Pos2::new(middle - STEP_W / 2.0 * unit, top),
            Pos2::new(middle + STEP_W / 2.0 * unit, floor),
        );
        painter.rect_filled(face, 0.0, metal[0]);
        painter.rect_filled(face.with_max_y(top + 0.13 * unit), 0.0, metal[1]);
        let number = Pos2::new(middle, top + 0.7 * unit);
        let rank = step.rank.to_string();
        line(painter, number, &rank, 0.95 * unit, true, metal[2]);

        let since = match seen(step.rank) {
            Seen::Empty => continue,
            Seen::Secret => {
                for spot in &step.people {
                    let at = Pos2::new(center + spot.x * unit, floor - spot.up * unit);
                    let radius = spot.radius * unit;
                    painter.circle_filled(at, radius, FLOOR);
                    painter.circle_stroke(at, radius, Stroke::new(0.05 * unit, metal[0]));
                    painter.text(
                        at,
                        Align2::CENTER_CENTER,
                        "?",
                        theme::bold_font(radius * 0.95),
                        metal[0],
                    );
                }
                continue;
            }
            Seen::Shown(since) => since,
        };
        // La photo grandit en dépassant un peu, puis les noms se posent.
        let grow = {
            let t = (since / theme::motion(0.55).max(0.001)).clamp(0.0, 1.0) - 1.0;
            (1.0 + 2.7 * t.powi(3) + 1.7 * t.powi(2)).max(0.0)
        };
        let named = theme::ease_out((since - theme::motion(0.3)) / theme::motion(0.4).max(0.001));
        // Le même corps pour tous ceux d'une marche.
        let same = |text: &dyn Fn(&Winner) -> &str, size: f32| {
            step.people
                .iter()
                .map(|s| {
                    let name = text(&scene.winners[s.winner]);
                    fit(painter, name, size * unit, s.width * unit, true)
                })
                .fold(f32::MAX, f32::min)
        };
        let first_size = same(&|w| &w.first, 0.5);
        let last_size = same(&|w| &w.last, 0.29);
        for spot in &step.people {
            let winner = &scene.winners[spot.winner];
            let at = Pos2::new(center + spot.x * unit, floor - spot.up * unit);
            let radius = spot.radius * unit * grow;
            if radius > 0.5 {
                painter.circle_filled(at, radius, metal[0]);
                match &scene.faces[spot.winner] {
                    Some(texture) => crate::wheel::round_photo(painter, at, radius * 0.93, texture),
                    None => disc(painter, at, radius * 0.93, &winner.initials(), metal, ink),
                }
                painter.circle_stroke(at, radius * 0.90, Stroke::new(radius * 0.09, metal[0]));
            }
            let mut faded = painter.clone();
            faded.multiply_opacity(named);

            let y = |down: f32| Pos2::new(at.x, top + down * unit);
            line(&faded, y(1.5), &winner.first, first_size, true, ink);
            line(&faded, y(1.94), &winner.last, last_size, true, ink);
            if scene.averages {
                let text = podium::average_text(winner.average);
                line(&faded, y(2.29), &text, 0.27 * unit, false, ink);
            }
            places.push((
                spot.winner,
                Rect::from_center_size(at, Vec2::splat(2.0 * spot.radius * unit)),
            ));
        }
    }
    places
}

#[allow(clippy::too_many_arguments)]
/// Les deux projecteurs. `lock` : 0 ils balaient la scène, 1 ils tiennent la
/// marche `rank` ; `t` fait avancer le balayage.
pub(super) fn beams(
    painter: &Painter,
    rect: Rect,
    winners: &[Winner],
    rank: u8,
    lock: f32,
    t: f32,
    strength: f32,
) {
    let ground = ground(rect);
    let steps = podium::steps(winners);
    let Some(step) = steps.iter().find(|s| s.rank == rank) else {
        return;
    };
    let aim = Pos2::new(
        ground.center + step.x * ground.unit,
        ground.floor - step.height * ground.unit,
    );
    for (side, from) in [
        (
            -1.0,
            Pos2::new(rect.left() + 0.12 * rect.width(), rect.top()),
        ),
        (
            1.0,
            Pos2::new(rect.right() - 0.12 * rect.width(), rect.top()),
        ),
    ] {
        let swing = Pos2::new(
            ground.center + side * 4.6 * ground.unit * (TAU * 0.36 * t).cos(),
            ground.floor,
        );
        let to = swing.lerp(aim, lock);
        fireworks::beam(painter, from, to, 3.0 * ground.unit, strength);
    }
}

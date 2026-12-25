//! Feux d'artifice et projecteurs. Tout se calcule à partir du temps écoulé :
//! rien à garder d'une image à l'autre. La lumière s'ajoute au fond (couleurs
//! additives) ; jamais d'éclair plein écran, gênant pour un élève
//! photosensible.

use crate::podium::chance;
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

const COLORS: [(u8, u8, u8); 6] = [
    (255, 205, 92),
    (255, 122, 104),
    (120, 214, 255),
    (186, 146, 255),
    (134, 240, 172),
    (255, 160, 216),
];

/// Montée de la fusée, puis vie des étincelles.
const RISE: f32 = 0.85;
const LIFE: f32 = 2.4;

/// Lumière : la couleur s'ajoute à ce qui est dessous.
fn light((r, g, b): (u8, u8, u8), strength: f32) -> Color32 {
    let s = strength.clamp(0.0, 1.0);
    let part = |c: u8| (c as f32 * s) as u8;
    Color32::from_rgba_premultiplied(part(r), part(g), part(b), 0)
}

/// Une explosion d'âge `age`, de rayon `radius`.
pub(super) fn burst(painter: &Painter, at: Pos2, radius: f32, age: f32, seed: u32) {
    if !(0.0..LIFE).contains(&age) {
        return;
    }
    let pick = (chance(seed ^ 0x51) * COLORS.len() as f32) as usize;
    let color = COLORS[pick];
    let second = COLORS[(pick + 2) % COLORS.len()];
    let ring = chance(seed ^ 0x77) > 0.72;
    let count = if ring { 44 } else { 72 };
    let place = |i: u32, t: f32| {
        let s = seed.wrapping_mul(131).wrapping_add(i * 3);
        let turn = TAU * chance(s);
        // Une direction au hasard sur une sphère, vue de face.
        let depth = if ring { 0.0 } else { 2.0 * chance(s + 1) - 1.0 };
        let flat = (1.0 - depth * depth).sqrt() * (0.86 + 0.14 * chance(s + 2));
        let far = radius * flat * (1.0 - (-2.7 * t).exp());
        at + Vec2::new(turn.cos() * far, turn.sin() * far + radius * 0.17 * t * t)
    };
    let fade = (1.0 - age / LIFE).powf(1.4);
    for i in 0..count {
        // Vers la fin, les étincelles scintillent chacune à son rythme.
        let twinkle = if age > LIFE * 0.45 {
            0.55 + 0.45 * (age * 17.0 + i as f32 * 2.4).sin()
        } else {
            1.0
        };
        let tint = if i % 3 == 0 { second } else { color };
        let width = radius * 0.013 * (0.5 + 0.5 * fade);
        // Une traîne qui s'amincit, la tête à peine plus claire.
        let mut tip = place(i, age);
        for k in 0..4 {
            let back = place(i, (age - 0.075 * (k + 1) as f32).max(0.0));
            let rest = 1.0 - k as f32 / 4.0;
            painter.line_segment(
                [back, tip],
                Stroke::new(
                    width * (0.4 + 0.6 * rest),
                    light(tint, 0.8 * fade * twinkle * rest),
                ),
            );
            tip = back;
        }
        painter.circle_filled(
            place(i, age),
            width * 0.75,
            light((255, 246, 224), 0.8 * fade * twinkle),
        );
    }
}

/// Une fusée partie du sol il y a `age` secondes, qui explose en `target`.
pub(super) fn rocket(
    painter: &Painter,
    ground: f32,
    target: Pos2,
    radius: f32,
    age: f32,
    seed: u32,
) {
    if (0.0..RISE).contains(&age) {
        let height = |t: f32| {
            let t = (t / RISE).clamp(0.0, 1.0);
            ground + (target.y - ground) * (1.0 - (1.0 - t) * (1.0 - t))
        };
        for k in 0..6 {
            let (a, b) = (age - 0.03 * k as f32, age - 0.03 * (k + 1) as f32);
            let strength = 0.8 * (1.0 - k as f32 / 6.0);
            painter.line_segment(
                [
                    Pos2::new(target.x, height(a)),
                    Pos2::new(target.x, height(b)),
                ],
                Stroke::new(radius * 0.010, light(COLORS[0], strength)),
            );
        }
    }
    burst(painter, target, radius, age - RISE, seed);
}

/// Le bouquet du premier : des fusées sans fin, serrées au début.
pub(super) fn show(painter: &Painter, rect: Rect, t: f32) {
    const EVERY: f32 = 0.36;
    /// Après ce temps, une fusée sur trois.
    const CALM: f32 = 45.0;
    let last = (t / EVERY) as i32;
    let alive = ((RISE + LIFE) / EVERY) as i32 + 2;
    for k in (last - alive).max(0)..=last {
        let seed = k as u32 * 97 + 41;
        let start = k as f32 * EVERY + 0.3 * chance(seed);
        if start > CALM && k % 3 != 0 {
            continue;
        }
        // À gauche et à droite tour à tour : le titre et les visages restent
        // lisibles.
        let across = 0.03 + 0.27 * chance(seed + 1);
        let across = if k % 2 == 0 { across } else { 1.0 - across };
        let target = Pos2::new(
            rect.left() + rect.width() * across,
            rect.top() + rect.height() * (0.10 + 0.42 * chance(seed + 2)),
        );
        let radius = rect.height() * (0.20 + 0.15 * chance(seed + 3));
        rocket(painter, rect.bottom(), target, radius, t - start, seed);
    }
}

/// Un faisceau de projecteur, de `from` vers `to`, qui s'éteint en route.
pub(super) fn beam(painter: &Painter, from: Pos2, to: Pos2, width: f32, strength: f32) {
    let along = to - from;
    let side = along.normalized().rot90() * width / 2.0;
    let mut mesh = Mesh::default();
    let warm = (255, 240, 205);
    // Clair au milieu, rien sur les bords.
    let lamp = side * 0.12;
    for (at, half, middle) in [(from, lamp, 0.34), (to, side, 0.10)] {
        mesh.colored_vertex(at - half, Color32::TRANSPARENT);
        mesh.colored_vertex(at, light(warm, middle * strength));
        mesh.colored_vertex(at + half, Color32::TRANSPARENT);
    }
    for k in [0, 1] {
        mesh.add_triangle(k, k + 1, k + 3);
        mesh.add_triangle(k + 1, k + 3, k + 4);
    }
    painter.add(Shape::mesh(mesh));
}

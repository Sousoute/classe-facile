//! Roulette des élèves : quartiers aux nuances de la couleur d'accent, prénom écrit le long du rayon,
//! médaillon rond (photo ou initiales) au bord, étoile au centre, flèche en haut.
use crate::theme;
use eframe::egui::{self, Color32, Mesh, Pos2, Shape, Stroke, Vec2, epaint::TextShape};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub struct WheelChoice {
    pub id: u64,
    pub label: String,
    pub initials: String,
    pub photo: Option<egui::TextureHandle>,
}

/// Nombre de teintes des quartiers.
const SHADES: usize = 6;

/// Couleur de fond d'un quartier et couleur du texte posé dessus : six
/// nuances de la couleur d'accent, claires et foncées en alternance, pour
/// que deux voisins se distinguent sans bariolage.
fn shade(k: usize, dark: bool) -> (Color32, Color32) {
    let accent = theme::accent(dark);
    let light = |t: f32| (theme::mix(accent, Color32::WHITE, t), INK_ON_LIGHT);
    let deep = |t: f32| (theme::mix(accent, INK_ON_LIGHT, t), Color32::WHITE);
    match k % SHADES {
        0 => light(0.82),
        1 => deep(0.18),
        2 => light(0.55),
        3 => deep(0.42),
        4 => light(0.68),
        _ => deep(0.30),
    }
}
const INK_ON_LIGHT: Color32 = Color32::from_rgb(24, 33, 43);

/// Index de couleur du quartier : on évite que le dernier et le premier se touchent
/// avec la même couleur quand le nombre d'élèves n'est pas un multiple de 6.
fn color_index(index: usize, count: usize) -> usize {
    let n = SHADES;
    if count > n && count % n == 1 && index == count - 1 {
        2
    } else {
        index % n
    }
}

fn polar(center: Pos2, radius: f32, theta: f32) -> Pos2 {
    Pos2::new(
        center.x + radius * theta.cos(),
        center.y + radius * theta.sin(),
    )
}

/// Disque texturé : la photo est recadrée au carré central puis découpée en rond.
pub(crate) fn round_photo(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    texture: &egui::TextureHandle,
) {
    let [w, h] = texture.size();
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let (half_u, half_v) = if w > h {
        (h / w * 0.5, 0.5)
    } else {
        (0.5, w / h * 0.5)
    };
    let mut mesh = Mesh::with_texture(texture.id());
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: Pos2::new(0.5, 0.5),
        color: Color32::WHITE,
    });
    let steps = 72;
    for step in 0..=steps {
        let theta = TAU * step as f32 / steps as f32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: polar(center, radius, theta),
            uv: Pos2::new(0.5 + half_u * theta.cos(), 0.5 + half_v * theta.sin()),
            color: Color32::WHITE,
        });
    }
    for step in 0..steps as u32 {
        mesh.add_triangle(0, step + 1, step + 2);
    }
    painter.add(Shape::mesh(mesh));
}

fn star(painter: &egui::Painter, center: Pos2, outer: f32, fill: Color32, edge: Color32) {
    let points: Vec<Pos2> = (0..10)
        .map(|k| {
            let r = if k % 2 == 0 { outer } else { outer * 0.45 };
            polar(center, r, -FRAC_PI_2 + k as f32 * PI / 5.0)
        })
        .collect();
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill);
    for p in &points {
        mesh.colored_vertex(*p, fill);
    }
    for k in 0..10u32 {
        mesh.add_triangle(0, k + 1, (k + 1) % 10 + 1);
    }
    painter.add(Shape::mesh(mesh));
    let mut outline = points;
    outline.push(outline[0]);
    painter.add(Shape::line(outline, Stroke::new(1.5, edge)));
}

pub fn draw(
    ui: &mut egui::Ui,
    choices: &[WheelChoice],
    angle: f32,
    winner: Option<u64>,
    side: f32,
) -> egui::Response {
    let (response, painter) = ui.allocate_painter(Vec2::splat(side), egui::Sense::click());
    let center = response.rect.center() + Vec2::new(0.0, side * 0.02);
    let radius = side * 0.45;
    let dark = ui.visuals().dark_mode;

    painter.circle_filled(
        center + Vec2::new(0.0, 4.0),
        radius + 6.0,
        Color32::from_black_alpha(40),
    );
    let rim = theme::control_stroke(dark);
    painter.circle_filled(center, radius + 5.0, rim);
    if choices.is_empty() {
        painter.circle_filled(center, radius, theme::card_fill(dark));
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            "Tous les élèves ont été tirés",
            theme::bold_font(18.0),
            theme::muted(dark),
        );
        return response;
    }

    let count = choices.len();
    let slice = TAU / count as f32;
    // Médaillon : aussi grand que la corde du quartier le permet, sans dépasser 46 px.
    let avatar_r = ((radius * 0.86 * slice).min(radius * 0.25) * 0.42).clamp(7.0, 23.0);
    let avatar_dist = radius - avatar_r - 6.0;
    let hub_r = radius * 0.13;
    // Le prénom occupe l'espace entre le moyeu et le médaillon.
    let text_inner = hub_r + 8.0;
    let text_outer = avatar_dist - avatar_r - 6.0;
    let text_len = (text_outer - text_inner).max(20.0);
    let chord_at_text = (text_inner + text_len * 0.35) * slice;
    let font_size = (chord_at_text * 0.62).clamp(8.0, 19.0);

    for (index, choice) in choices.iter().enumerate() {
        let start = angle + index as f32 * slice - FRAC_PI_2;
        let mid = start + slice * 0.5;
        let (fill, ink) = shade(color_index(index, count), dark);
        let won = winner == Some(choice.id);

        let steps = ((slice / TAU) * 160.0).ceil().max(3.0) as usize;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(center, fill);
        for step in 0..=steps {
            let theta = start + slice * step as f32 / steps as f32;
            mesh.colored_vertex(polar(center, radius, theta), fill);
        }
        for step in 0..steps as u32 {
            mesh.add_triangle(0, step + 1, step + 2);
        }
        painter.add(Shape::mesh(mesh));
        painter.line_segment(
            [center, polar(center, radius, start)],
            Stroke::new(1.0, Color32::from_black_alpha(60)),
        );

        // Médaillon.
        let avatar_c = polar(center, avatar_dist, mid);
        painter.circle_filled(avatar_c, avatar_r + 2.0, Color32::from_black_alpha(70));
        match &choice.photo {
            Some(texture) => round_photo(&painter, avatar_c, avatar_r, texture),
            None => {
                painter.circle_filled(avatar_c, avatar_r, Color32::from_white_alpha(235));
                painter.text(
                    avatar_c,
                    egui::Align2::CENTER_CENTER,
                    &choice.initials,
                    theme::bold_font((avatar_r * 0.8).max(7.0)),
                    INK_ON_LIGHT,
                );
            }
        }
        painter.circle_stroke(
            avatar_c,
            avatar_r,
            Stroke::new(
                if won { 3.0 } else { 1.5 },
                if won { Color32::WHITE } else { rim },
            ),
        );

        // Prénom le long du rayon, toujours lisible de gauche à droite.
        let flipped = mid.rem_euclid(TAU) > FRAC_PI_2 && mid.rem_euclid(TAU) < 3.0 * FRAC_PI_2;
        let text_angle = if flipped { mid + PI } else { mid };
        let galley = painter.layout(
            choice.label.clone(),
            theme::bold_font(font_size),
            ink,
            f32::INFINITY,
        );
        let galley = if galley.size().x > text_len {
            let mut job = egui::text::LayoutJob::simple_singleline(
                choice.label.clone(),
                theme::bold_font(font_size),
                ink,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(text_len);
            painter.layout_job(job)
        } else {
            galley
        };
        let size = galley.size();
        let along = Vec2::new(text_angle.cos(), text_angle.sin());
        let across = Vec2::new(-text_angle.sin(), text_angle.cos());
        // Texte calé contre le médaillon, comme sur une roue de tirage au sort.
        let anchor_r = text_outer - size.x * 0.5;
        let text_c = polar(center, anchor_r, mid);
        let pos = text_c - along * size.x * 0.5 - across * size.y * 0.5;
        painter.add(TextShape::new(pos, galley, ink).with_angle(text_angle));

        if won {
            let mut edge: Vec<Pos2> = vec![center];
            for step in 0..=steps {
                edge.push(polar(
                    center,
                    radius - 1.5,
                    start + slice * step as f32 / steps as f32,
                ));
            }
            edge.push(center);
            painter.add(Shape::line(edge, Stroke::new(3.0, Color32::WHITE)));
        }
    }

    // Moyeu et étoile.
    let accent = theme::accent(dark);
    painter.circle_filled(center, hub_r + 3.0, rim);
    painter.circle_filled(center, hub_r, theme::card_fill(dark));
    star(
        &painter,
        center,
        hub_r * 0.72,
        accent,
        theme::mix(accent, INK_ON_LIGHT, 0.3),
    );

    // Flèche en haut, pointée vers le quartier tiré.
    let tip = Pos2::new(center.x, center.y - radius + 10.0);
    let w = (radius * 0.07).clamp(11.0, 20.0);
    let pointer = vec![
        tip,
        Pos2::new(center.x - w, tip.y - w * 1.9),
        Pos2::new(center.x + w, tip.y - w * 1.9),
    ];
    painter.add(Shape::convex_polygon(
        pointer.iter().map(|p| *p + Vec2::new(0.0, 2.0)).collect(),
        Color32::from_black_alpha(60),
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        pointer,
        theme::text(dark),
        Stroke::new(1.5, theme::card_fill(dark)),
    ));

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Quartier qui se trouve sous la flèche pour un angle donné.
#[cfg(test)]
fn index_under_pointer(angle: f32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let slice = TAU / count as f32;
    (((-angle).rem_euclid(TAU)) / slice) as usize % count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_never_share_a_colour() {
        for count in 2..=40 {
            for i in 0..count {
                let next = (i + 1) % count;
                assert_ne!(
                    color_index(i, count),
                    color_index(next, count),
                    "{count} élèves, {i}"
                );
            }
        }
    }

    #[test]
    fn spin_target_lands_under_the_pointer() {
        for count in 1..=35 {
            let slice = TAU / count as f32;
            for i in 0..count {
                for offset in [0.2, 0.5, 0.8] {
                    let desired = (-(i as f32 + offset) * slice).rem_euclid(TAU);
                    assert_eq!(index_under_pointer(desired + 9.0 * TAU, count), i);
                }
            }
        }
    }
}

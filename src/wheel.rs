use eframe::egui::{self, Color32, Pos2, Shape, Stroke, Vec2};

pub struct WheelChoice {
    pub id: u64,
    pub label: String,
    pub photo: Option<egui::TextureHandle>,
}

pub fn draw(
    ui: &mut egui::Ui,
    choices: &[WheelChoice],
    angle: f32,
    winner: Option<u64>,
) -> egui::Response {
    let side = ui.available_width().clamp(220.0, 520.0);
    let (response, painter) = ui.allocate_painter(Vec2::splat(side), egui::Sense::hover());
    let center = response.rect.center();
    let radius = side * 0.43;
    painter.circle_filled(center, radius + 8.0, Color32::from_rgb(225, 231, 243));
    painter.circle_filled(center, radius, Color32::WHITE);
    if choices.is_empty() {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            "Ajoutez des élèves",
            egui::FontId::proportional(18.0),
            Color32::DARK_GRAY,
        );
        return response;
    }
    let slice = std::f32::consts::TAU / choices.len() as f32;
    for (index, choice) in choices.iter().enumerate() {
        let start = angle + index as f32 * slice - std::f32::consts::FRAC_PI_2;
        let end = start + slice;
        let color = if winner == Some(choice.id) {
            Color32::from_rgb(69, 190, 133)
        } else {
            [
                Color32::from_rgb(85, 128, 242),
                Color32::from_rgb(245, 173, 70),
                Color32::from_rgb(169, 123, 220),
                Color32::from_rgb(56, 184, 174),
            ][index % 4]
        };
        let mut points = vec![center];
        for step in 0..=24 {
            let theta = start + (end - start) * step as f32 / 24.0;
            points.push(Pos2::new(
                center.x + radius * theta.cos(),
                center.y + radius * theta.sin(),
            ));
        }
        painter.add(Shape::convex_polygon(
            points,
            color,
            Stroke::new(1.0, Color32::WHITE),
        ));
        let mid = (start + end) * 0.5;
        let label_radius = radius * if choices.len() > 16 { 0.66 } else { 0.62 };
        let label_pos = Pos2::new(
            center.x + label_radius * mid.cos(),
            center.y + label_radius * mid.sin(),
        );
        if choices.len() <= 16 {
            if let Some(photo) = &choice.photo {
                let photo_pos = Pos2::new(
                    center.x + radius * 0.42 * mid.cos(),
                    center.y + radius * 0.42 * mid.sin(),
                );
                let half = Vec2::splat(17.0);
                painter.image(
                    photo.id(),
                    egui::Rect::from_center_size(photo_pos, half * 2.0),
                    egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            painter.text(
                label_pos,
                egui::Align2::CENTER_CENTER,
                &choice.label,
                egui::FontId::proportional(
                    (14.0 - (choices.len().saturating_sub(10) as f32 * 0.3)).max(9.0),
                ),
                Color32::WHITE,
            );
        }
    }
    painter.circle_filled(center, radius * 0.12, Color32::WHITE);
    painter.circle_stroke(
        center,
        radius * 0.12,
        Stroke::new(2.0, Color32::from_rgb(60, 76, 105)),
    );
    let pointer = [
        Pos2::new(center.x, center.y - radius - 12.0),
        Pos2::new(center.x - 17.0, center.y - radius - 43.0),
        Pos2::new(center.x + 17.0, center.y - radius - 43.0),
    ];
    painter.add(Shape::convex_polygon(
        pointer.to_vec(),
        Color32::from_rgb(210, 67, 67),
        Stroke::new(1.0, Color32::WHITE),
    ));
    response
}

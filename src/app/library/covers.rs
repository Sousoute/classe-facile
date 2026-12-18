//! Couvertures des livres : image recadrée ou couverture unie avec le titre,
//! et case à cocher du mode sélection.

use super::*;

impl ClasseFacileApp {
    /// Couverture en bonne définition (les photos d'élèves sont réduites à 128 px).
    pub(super) fn cover_texture(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        let key = format!("cover://{path}");
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| *saved == key) {
            return Some(texture.clone());
        }
        let bytes = fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes)
            .ok()?
            .thumbnail(360, 360)
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(key.clone(), pixels, egui::TextureOptions::LINEAR);
        self.textures.push((key, texture.clone()));
        Some(texture)
    }

    /// Couverture recadrée à la taille donnée ; sans image, une couverture
    /// unie avec le titre.
    pub(super) fn paint_cover(
        &mut self,
        ui: &mut egui::Ui,
        book: &Book,
        size: Vec2,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let texture = book
            .cover
            .as_deref()
            .and_then(|path| self.cover_texture(ui.ctx(), path));
        let radius = CornerRadius::same(if size.x > 60.0 { 6 } else { 3 });
        match texture {
            Some(texture) => {
                let [w, h] = texture.size().map(|v| v.max(1) as f32);
                let (want, have) = (size.x / size.y, w / h);
                let uv = if have > want {
                    let m = (1.0 - want / have) / 2.0;
                    egui::Rect::from_min_max(Pos2::new(m, 0.0), Pos2::new(1.0 - m, 1.0))
                } else {
                    let m = (1.0 - have / want) / 2.0;
                    egui::Rect::from_min_max(Pos2::new(0.0, m), Pos2::new(1.0, 1.0 - m))
                };
                egui::Image::new(&texture)
                    .uv(uv)
                    .corner_radius(radius)
                    .paint_at(ui, rect);
            }
            None => {
                let hue = [
                    Color32::from_rgb(27, 107, 95),
                    Color32::from_rgb(122, 78, 0),
                    Color32::from_rgb(64, 86, 160),
                    Color32::from_rgb(150, 60, 90),
                ][(book.id % 4) as usize];
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, radius, hue);
                if size.x > 60.0 {
                    let galley = painter.layout(
                        book.title.clone(),
                        theme::bold_font(13.0),
                        Color32::WHITE,
                        rect.width() - 16.0,
                    );
                    painter.galley(
                        rect.left_top() + Vec2::new(8.0, 12.0),
                        galley,
                        Color32::WHITE,
                    );
                }
            }
        }
        response
    }
}

/// Case à cocher dessinée sur la couverture, en mode sélection.
pub(crate) fn paint_check(ui: &egui::Ui, cover: egui::Rect, checked: bool, accent: Color32) {
    let center = cover.right_top() + Vec2::new(-16.0, 16.0);
    let painter = ui.painter();
    if checked {
        painter.circle_filled(center, 11.0, accent);
        painter.line(
            vec![
                center + Vec2::new(-5.0, 0.0),
                center + Vec2::new(-1.5, 4.0),
                center + Vec2::new(5.5, -4.5),
            ],
            Stroke::new(2.4, Color32::WHITE),
        );
    } else {
        painter.circle(
            center,
            11.0,
            Color32::from_black_alpha(90),
            Stroke::new(2.0, Color32::WHITE),
        );
    }
}

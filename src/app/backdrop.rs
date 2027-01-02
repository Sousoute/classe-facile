//! Fond de la page d'accueil : le peindre, et le choisir dans les Paramètres.

use super::*;
use crate::backdrop::{self, Backdrop, STYLES, Style, Surface};

const TILE: Vec2 = Vec2::new(112.0, 64.0);

impl ClasseFacileApp {
    /// Le fond à montrer, et la texture de l'image s'il y en a une. Une image
    /// disparue du disque laisse la place au fond par défaut.
    fn backdrop(&mut self, ctx: &egui::Context) -> (Style, Option<egui::TextureHandle>) {
        let style = self.data.backdrop.style;
        if style != Style::Image {
            return (style, None);
        }
        let texture = self
            .data
            .backdrop
            .image
            .clone()
            .and_then(|path| self.backdrop_texture(ctx, &path));
        match texture {
            Some(texture) => (style, Some(texture)),
            None => (Style::default(), None),
        }
    }

    fn backdrop_texture(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        let key = format!("fond://{path}");
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| *saved == key) {
            return Some(texture.clone());
        }
        let limit = ctx.input(|i| i.max_texture_side) as u32;
        let mut decoded = crate::media::read_image(std::path::Path::new(path)).ok()?;
        if decoded.width().max(decoded.height()) > limit {
            decoded = decoded.thumbnail(limit, limit);
        }
        let decoded = decoded.to_rgb8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgb(size, decoded.as_raw());
        let options =
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
        let texture = ctx.load_texture(key.clone(), pixels, options);
        self.textures.push((key, texture.clone()));
        Some(texture)
    }

    /// Peint le fond derrière la page d'accueil ; il ne défile pas avec elle.
    pub(super) fn paint_backdrop(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        text: egui::Rangef,
    ) {
        let (style, texture) = self.backdrop(painter.ctx());
        if let Some(texture) = texture {
            let uv = backdrop::cover(texture.size_vec2(), rect.size());
            painter.image(texture.id(), rect, uv, Color32::WHITE);
        } else {
            // Le point des tâches urgentes pend dans la marge.
            let calm = Some(text.expand(24.0));
            style.paint(painter, rect, self.dark_theme, 1.0, calm);
        }
    }

    /// Encres de la page d'accueil, et le panneau à glisser sous le texte
    /// quand une image est derrière.
    pub(super) fn home_surface(&mut self, ctx: &egui::Context) -> (Surface, Option<Color32>) {
        let dark = self.dark_theme;
        let (style, texture) = self.backdrop(ctx);
        (
            style.surface(dark),
            texture.map(|_| backdrop::sheet_fill(dark)),
        )
    }

    /// Les fonds en vignettes, l'image de l'enseignant en dernier.
    pub(super) fn backdrop_settings(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label("Fond de la page d’accueil");
        ui.add_space(4.0);
        let own = self.data.backdrop.image.clone();
        let texture = own
            .as_deref()
            .and_then(|path| self.backdrop_texture(ui.ctx(), path));
        let (mut picked, mut browse) = (None, false);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for style in STYLES {
                let chosen = self.data.backdrop.style == style;
                let paint = |p: &egui::Painter, r: egui::Rect| style.paint(p, r, dark, 0.45, None);
                if tile(ui, style.name(), chosen, paint).clicked() {
                    picked = Some(style);
                }
            }
            let chosen = self.data.backdrop.style == Style::Image && texture.is_some();
            let name = if texture.is_some() {
                Style::Image.name()
            } else {
                "Mon image…"
            };
            let paint = |p: &egui::Painter, r: egui::Rect| match &texture {
                Some(texture) => {
                    let uv = backdrop::cover(texture.size_vec2(), r.size());
                    p.image(texture.id(), r, uv, Color32::WHITE);
                }
                None => {
                    p.rect_filled(r, 0.0, theme::card_fill(dark));
                    let (c, ink) = (r.center(), Stroke::new(1.5, theme::muted(dark)));
                    p.hline(c.x - 8.0..=c.x + 8.0, c.y, ink);
                    p.vline(c.x, c.y - 8.0..=c.y + 8.0, ink);
                }
            };
            if tile(ui, name, chosen, paint).clicked() {
                if texture.is_some() {
                    picked = Some(Style::Image);
                } else {
                    browse = true;
                }
            }
        });
        if texture.is_some() {
            ui.horizontal(|ui| {
                browse = ui.button("Changer d’image…").clicked();
                if ui.button("Retirer l’image").clicked() {
                    let style = match self.data.backdrop.style {
                        Style::Image => Style::default(),
                        other => other,
                    };
                    self.set_backdrop(Backdrop { style, image: None });
                }
            });
        }
        if let Some(style) = picked {
            self.set_backdrop(Backdrop { style, image: own });
        }
        if browse {
            self.choose_backdrop();
        }
    }

    fn choose_backdrop(&mut self) {
        let Some(source) = rfd::FileDialog::new()
            .add_filter("Images", &crate::media::IMAGE_EXTENSIONS)
            .add_filter("Tous les fichiers", &["*"])
            .pick_file()
        else {
            return;
        };
        match crate::media::store_backdrop(&source) {
            Ok(path) => self.set_backdrop(Backdrop {
                style: Style::Image,
                image: Some(path),
            }),
            Err(error) => self.toast(format!("Fond non changé : {error}.")),
        }
    }

    /// Enregistre le choix ; la copie d'une image remplacée ne sert plus.
    fn set_backdrop(&mut self, new: Backdrop) {
        let old = std::mem::replace(&mut self.data.backdrop, new);
        if let Some(path) = old.image
            && self.data.backdrop.image.as_ref() != Some(&path)
        {
            let key = format!("fond://{path}");
            self.textures.retain(|(saved, _)| *saved != key);
            let _ = fs::remove_file(path);
        }
        save(&self.data);
    }
}

/// Vignette d'un fond, son nom dessous ; cernée d'accent quand il est choisi.
fn tile(
    ui: &mut egui::Ui,
    name: &str,
    chosen: bool,
    paint: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let (rect, response) =
        ui.allocate_exact_size(TILE + Vec2::new(0.0, 20.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, chosen, name)
    });
    let picture = egui::Rect::from_min_size(rect.min, TILE).shrink(3.0);
    let painter = ui.painter();
    paint(painter, picture);
    let (width, color) = if chosen {
        (2.0, theme::accent(dark))
    } else if response.hovered() || response.has_focus() {
        (1.5, theme::muted(dark))
    } else {
        (1.0, theme::control_stroke(dark))
    };
    painter.rect_stroke(
        picture,
        CornerRadius::ZERO,
        Stroke::new(width, color),
        egui::StrokeKind::Outside,
    );
    painter.text(
        Pos2::new(picture.center().x, rect.bottom()),
        egui::Align2::CENTER_BOTTOM,
        name,
        FontId::proportional(12.0),
        if chosen {
            theme::text(dark)
        } else {
            theme::muted(dark)
        },
    );
    response
}

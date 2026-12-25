//! Textures des photos d'élèves et du logo, décodées une fois puis gardées.

use super::*;

impl ClasseFacileApp {
    pub(crate) fn load_photo_texture(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| saved == path) {
            return Some(texture.clone());
        }
        let bytes = fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes)
            .ok()?
            .thumbnail(128, 128)
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(path.to_owned(), pixels, Default::default());
        self.textures.push((path.to_owned(), texture.clone()));
        Some(texture)
    }
    /// La même photo, assez grande pour un plein écran.
    pub(crate) fn load_large_photo(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        let key = format!("grande://{path}");
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| *saved == key) {
            return Some(texture.clone());
        }
        let decoded = crate::media::read_image(std::path::Path::new(path))
            .ok()?
            .thumbnail(1024, 1024)
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let options =
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
        let texture = ctx.load_texture(key.clone(), pixels, options);
        self.textures.push((key, texture.clone()));
        Some(texture)
    }
    /// Logo de l'application, décodé une fois puis gardé en mémoire.
    pub(crate) fn logo_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        const KEY: &str = "logo://classe-facile";
        if let Some((_, texture)) = self.textures.iter().find(|(saved, _)| saved == KEY) {
            return texture.clone();
        }
        let decoded = image::load_from_memory(crate::desktop::icon_png(128))
            .map(|image| image.to_rgba8())
            .unwrap_or_default();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(KEY, pixels, egui::TextureOptions::LINEAR);
        self.textures.push((KEY.to_owned(), texture.clone()));
        texture
    }
}

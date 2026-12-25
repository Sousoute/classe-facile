//! Page « Podium » : les trois meilleures moyennes d'une période. Aperçu,
//! réglages et affiche ici ; la cérémonie en plein écran dans `ceremony`, le
//! dessin dans `stage` et `fireworks`, le classement dans `crate::podium`.

mod ceremony;
mod fireworks;
mod stage;

use super::*;
use crate::podium::{self, Winner};
use stage::{Scene, Seen};

const TITLE: &str = "Podium de français";
const YEAR: &str = "Année";

/// Hauteurs : l'en-tête, la ligne d'avertissement, les commandes.
const HEADER: f32 = 48.0;
const NOTE: f32 = 24.0;
const CONTROLS: f32 = 48.0;
const GAP: f32 = 18.0;

#[derive(Default)]
pub(crate) struct PodiumUi {
    /// Période choisie (`None` : l'année) et classe pour laquelle elle l'a été.
    period: Option<String>,
    class: Option<usize>,
    /// Les noms sont visibles sur l'aperçu. Cachés à l'ouverture : l'écran est
    /// souvent déjà projeté.
    names: bool,
    show: Option<ceremony::Show>,
}

impl PodiumUi {
    /// La cérémonie occupe tout l'écran.
    pub(crate) fn on_stage(&self) -> bool {
        self.show.is_some()
    }
}

/// « 1 note sur 4 ».
fn marks(winner: &Winner) -> String {
    let s = if winner.marks > 1 { "s" } else { "" };
    format!("{} note{s} sur {}", winner.marks, winner.of)
}

/// Ce qu'il vaut mieux vérifier avant de projeter ou d'imprimer. Sans nommer
/// personne quand les noms sont cachés.
fn warning(winners: &[Winner], names: bool) -> Option<String> {
    let few: Vec<&Winner> = winners.iter().filter(|w| w.few_marks()).collect();
    let bare: Vec<&Winner> = winners
        .iter()
        .filter(|w| w.photo.is_none() && !w.photo_hidden)
        .collect();
    if few.is_empty() && bare.is_empty() {
        return None;
    }
    if !names {
        return Some("À vérifier avant : affichez les noms, une remarque vous attend.".to_owned());
    }
    let mut parts = Vec::new();
    if !few.is_empty() {
        let list: Vec<String> = few
            .iter()
            .map(|w| format!("{} ({})", w.first, marks(w)))
            .collect();
        parts.push(format!("Peu de notes : {}.", list.join(", ")));
    }
    if !bare.is_empty() {
        let list: Vec<&str> = bare.iter().map(|w| w.first.as_str()).collect();
        parts.push(format!(
            "Sans photo : {}. Cliquez sur le rond pour en choisir une.",
            list.join(", ")
        ));
    }
    Some(parts.join(" "))
}

impl ClasseFacileApp {
    /// Ouvre la page depuis le carnet, sur la période affichée.
    pub(crate) fn open_podium(&mut self) {
        let period =
            (self.selected_period != gradebook::ALL_TABS).then(|| self.selected_period.clone());
        self.podium.period = period;
        self.podium.class = Some(self.data.active_class);
        self.podium.names = false;
        self.page = Page::Podium;
    }

    /// Musique du podium ; vrai pendant la cérémonie : la page Banque n'a pas
    /// la main.
    pub(crate) fn podium_music(&mut self) -> bool {
        let Some(show) = &self.podium.show else {
            return false;
        };
        let settings = &self.data.podium;
        if show.finale().is_none() || !settings.music_on {
            self.music.stop();
            return true;
        }
        let error = match &settings.music {
            Some(path) => self
                .music
                .play_loop(std::path::Path::new(path), settings.volume),
            None => self.music.play_march(settings.volume),
        };
        if let Some(error) = error {
            self.toast(format!("Musique du podium : {error}."));
        }
        true
    }

    pub(crate) fn podium_page(&mut self, ui: &mut egui::Ui) {
        crate::fanfare::prepare();
        if self.podium.class != Some(self.data.active_class) {
            self.podium.class = Some(self.data.active_class);
            self.podium.period = self.current().and_then(podium::last_period);
            self.podium.names = false;
        }
        let Some(class) = self.current() else { return };
        // Période renommée ou supprimée entre-temps.
        let known = |p: &String| class.periods.contains(p);
        let period = self.podium.period.clone().filter(known);
        let periods = class.periods.clone();
        let class_name = class.name.trim().to_owned();
        let winners = podium::ranking(class, period.as_deref());
        self.podium.period = period.clone();
        let subtitle = format!("{class_name}, {}", self.podium_period());

        ui.spacing_mut().item_spacing.y = 0.0;
        let room = ui.available_height();
        self.podium_header(ui, &periods);
        ui.add_space(GAP);
        if winners.is_empty() {
            let dark = ui.visuals().dark_mode;
            ui.label(
                RichText::new("Aucune note dans cette période : pas encore de podium.")
                    .size(16.0)
                    .color(theme::muted(dark)),
            );
            if widgets::text_action(ui, "Ouvrir le carnet de notes", 15.0).clicked() {
                self.page = Page::Notes;
            }
            return;
        }

        let faces = self.podium_faces(ui.ctx(), &winners);
        let height = (room - HEADER - 3.0 * GAP - NOTE - CONTROLS).max(260.0);
        let (area, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let width = area.width().min(height * 1.9);
        let panel = egui::Rect::from_center_size(area.center(), Vec2::new(width, height));
        stage::backdrop(ui.painter(), panel, 14.0);
        let scene = Scene {
            title: TITLE,
            subtitle: &subtitle,
            winners: &winners,
            faces: &faces,
            averages: self.data.podium.averages,
        };
        let seen = if self.podium.names {
            Seen::Shown(f32::MAX)
        } else {
            Seen::Secret
        };
        let places = stage::paint(ui.painter(), panel, &scene, |_| seen);
        for (i, place) in places {
            let id = ui.id().with(("photo", winners[i].id));
            let response = ui
                .interact(place, id, egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            self.podium_photo_menu(&response, &winners[i]);
        }

        ui.add_space(GAP);
        let (line, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), NOTE), egui::Sense::hover());
        if let Some(text) = warning(&winners, self.podium.names) {
            let dark = ui.visuals().dark_mode;
            let mut job = egui::text::LayoutJob::simple_singleline(
                text,
                FontId::proportional(14.0),
                theme::muted(dark),
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(line.width());
            let galley = ui.painter().layout_job(job);
            let at = line.center() - galley.size() / 2.0;
            ui.painter().galley(at, galley, theme::muted(dark));
        }
        ui.add_space(GAP);
        self.podium_controls(ui, &winners, &subtitle, faces);
    }

    /// « Trimestre 1, 2026-2027 » ; pour l'année entière, « 2026-2027 ».
    fn podium_period(&self) -> String {
        let year = crate::national::school_year(&crate::library::today());
        match &self.podium.period {
            Some(period) => format!("{period}, {year}"),
            None => year,
        }
    }

    /// Le titre ; à droite, la période.
    fn podium_header(&mut self, ui: &mut egui::Ui, periods: &[String]) {
        let dark = ui.visuals().dark_mode;
        ui.horizontal(|ui| {
            ui.set_height(HEADER);
            ui.label(widgets::title_job("Podium", 36.0, theme::text(dark)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut labels: Vec<&str> = periods.iter().map(String::as_str).collect();
                labels.push(YEAR);
                let selected = self
                    .podium
                    .period
                    .as_ref()
                    .and_then(|p| periods.iter().position(|q| q == p))
                    .unwrap_or(periods.len());
                let picked = if labels.len() <= 4 {
                    widgets::segmented(ui, &labels, selected)
                } else {
                    let mut picked = None;
                    egui::ComboBox::from_id_salt("podium_period")
                        .selected_text(labels[selected])
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for (i, label) in labels.iter().enumerate() {
                                if ui.selectable_label(i == selected, *label).clicked() {
                                    picked = Some(i);
                                }
                            }
                        });
                    picked
                };
                if let Some(i) = picked {
                    self.podium.period = periods.get(i).cloned();
                }
            });
        });
    }

    fn podium_controls(
        &mut self,
        ui: &mut egui::Ui,
        winners: &[Winner],
        subtitle: &str,
        faces: Vec<Option<egui::TextureHandle>>,
    ) {
        let ink = theme::text(ui.visuals().dark_mode);
        widgets::centered_row(ui, "podium_controls", CONTROLS, |ui| {
            ui.spacing_mut().item_spacing.x = 26.0;
            toggle(ui, &mut self.podium.names, "Voir les noms");
            let mut averages = self.data.podium.averages;
            if toggle(ui, &mut averages, "Moyennes")
                .on_hover_text("Écrites sur les marches, à l’écran et sur l’affiche")
                .changed()
            {
                self.data.podium.averages = averages;
                save(&self.data);
            }
            if widgets::pill_button(ui, "Lancer la cérémonie").clicked() {
                self.podium.show = Some(ceremony::Show::new(
                    TITLE.to_owned(),
                    subtitle.to_owned(),
                    winners.to_vec(),
                    faces,
                ));
                self.music.reset_failure();
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
            let music = widgets::text_button(ui, "Musique…", 15.0, ink, 0.0);
            self.podium_music_menu(&music);
            if widgets::text_action(ui, "Affiche A3…", 15.0)
                .on_hover_text("Enregistrer le podium en PDF, au format A3")
                .clicked()
            {
                self.export_poster(winners);
            }
        });
    }

    fn podium_music_menu(&mut self, button: &egui::Response) {
        let before = self.data.podium.clone();
        let mut settings = before.clone();
        let mut choose = false;
        let (mut dragging, mut released) = (false, false);
        egui::Popup::menu(button)
            .gap(4.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                egui::Frame::new().inner_margin(8.0).show(ui, |ui| {
                    ui.set_min_width(270.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    toggle(ui, &mut settings.music_on, "Tambour et musique");
                    ui.horizontal(|ui| {
                        ui.label("Volume");
                        let mut volume = (settings.volume * 100.0).round();
                        let slider =
                            ui.add(egui::Slider::new(&mut volume, 0.0..=100.0).suffix(" %"));
                        if slider.changed() {
                            settings.volume = volume / 100.0;
                        }
                        dragging = slider.dragged();
                        released = slider.drag_stopped();
                    });
                    ui.separator();
                    if ui
                        .radio(settings.music.is_none(), "Fanfare de Classe Facile")
                        .clicked()
                    {
                        settings.music = None;
                    }
                    let own = settings.music.is_some();
                    if ui.radio(own, "Ma musique…").clicked() {
                        choose = true;
                        ui.close();
                    }
                });
            });
        if choose
            && let Some(source) = rfd::FileDialog::new()
                .add_filter("Musique", &crate::media::MUSIC_EXTENSIONS)
                .pick_file()
        {
            match crate::media::store_music(&source) {
                Ok(path) => {
                    settings.music = Some(path);
                    self.music.reset_failure();
                    self.toast("Musique enregistrée : elle jouera à la première place.");
                }
                Err(error) => self.toast(format!("Musique non ajoutée : {error}.")),
            }
        }
        // Une autre musique : l'ancienne copie ne sert plus.
        if settings.music != before.music
            && let Some(old) = &before.music
        {
            let _ = fs::remove_file(old);
        }
        let changed = settings != before;
        self.data.podium = settings;
        // Pendant qu'on tire le curseur, rien ne s'écrit : au relâchement.
        if released || (changed && !dragging) {
            save(&self.data);
        }
    }

    /// Clic sur la photo d'un gagnant : la choisir, ou ne pas la montrer.
    fn podium_photo_menu(&mut self, response: &egui::Response, winner: &Winner) {
        let Some(student) = self
            .current()
            .and_then(|c| c.students.iter().find(|s| s.id == winner.id))
        else {
            return;
        };
        let has_photo = student.photo.is_some();
        let before = !student.podium_no_photo;
        let mut shown = before;
        let mut choose = false;
        widgets::menu(response, 230.0, |ui| {
            ui.label(
                RichText::new(format!("{} {}", winner.first, winner.last)).family(theme::bold()),
            );
            let average = podium::average_text(winner.average);
            ui.label(format!("{average} de moyenne, {}", marks(winner)));
            ui.add_space(6.0);
            if has_photo {
                toggle(ui, &mut shown, "Montrer sa photo");
            }
            let label = if has_photo {
                "Changer de photo…"
            } else {
                "Choisir une photo…"
            };
            choose = ui.button(label).clicked();
        });
        if shown != before {
            self.edit_student(winner.id, |s| s.podium_no_photo = !shown);
        }
        if choose
            && let Some(source) = rfd::FileDialog::new()
                .add_filter("Images", &crate::media::IMAGE_EXTENSIONS)
                .pick_file()
        {
            match crate::media::store_photo(&source) {
                Ok(path) => self.edit_student(winner.id, |s| {
                    s.photo = Some(path);
                    s.podium_no_photo = false;
                }),
                Err(error) => self.toast(format!("Photo refusée : {error}.")),
            }
        }
    }

    fn edit_student(&mut self, id: u64, change: impl FnOnce(&mut Student)) {
        self.push_undo_snapshot();
        if let Some(student) = self
            .current_mut()
            .and_then(|c| c.students.iter_mut().find(|s| s.id == id))
        {
            change(student);
        }
        save(&self.data);
    }

    /// Les photos en grand : celles des autres pages sont des vignettes.
    fn podium_faces(
        &mut self,
        ctx: &egui::Context,
        winners: &[Winner],
    ) -> Vec<Option<egui::TextureHandle>> {
        winners
            .iter()
            .map(|w| self.load_large_photo(ctx, w.photo.as_deref()?))
            .collect()
    }

    fn export_poster(&mut self, winners: &[Winner]) {
        let Some(class) = self.current() else { return };
        let class_name = class.name.trim().to_owned();
        let label = self.podium.period.as_deref().unwrap_or(YEAR);
        let file = format!("Podium {class_name} - {label}.pdf");
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(file.replace(['/', '\\', ':'], "-"))
            .save_file()
        else {
            return;
        };
        let bytes = crate::report_pdf::poster_pdf(&crate::report_pdf::Poster {
            title: TITLE,
            class_name: &class_name,
            period: &self.podium_period(),
            school: &self.data.school_name,
            winners,
            averages: self.data.podium.averages,
        });
        match fs::write(&path, bytes) {
            Ok(()) => {
                self.toast("Affiche enregistrée. À l’impression, choisissez le papier A3.");
                crate::desktop::open_with_system(&path);
            }
            Err(error) => self.toast(format!("Enregistrement impossible : {error}.")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn winner(first: &str, marks: usize, photo: bool) -> Winner {
        Winner {
            id: 1,
            rank: 1,
            first: first.into(),
            last: String::new(),
            photo: photo.then(|| "p.jpg".to_owned()),
            photo_hidden: false,
            average: 15.0,
            marks,
            of: 5,
        }
    }

    #[test]
    fn les_remarques_ne_devoilent_personne() {
        assert_eq!(warning(&[winner("Léa", 5, true)], true), None);
        // Photo masquée exprès : rien à réclamer.
        let mut masked = winner("Léa", 5, false);
        masked.photo_hidden = true;
        assert_eq!(warning(&[masked], true), None);
        let list = [winner("Léa", 1, true), winner("Tom", 4, false)];
        let hidden = warning(&list, false).unwrap();
        assert!(!hidden.contains("Léa") && !hidden.contains("Tom"));
        let shown = warning(&list, true).unwrap();
        assert!(shown.starts_with("Peu de notes : Léa (1 note sur 5). Sans photo : Tom."));
    }
}

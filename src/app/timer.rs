//! Page « Minuteur » : un disque qui se vide, lisible du fond de la classe.
//! Le temps restant se voit d'un coup d'œil, sans savoir lire l'heure.
use super::*;
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

const PRESETS: [u32; 8] = [1, 2, 3, 5, 10, 15, 20, 30];
/// Couleur du temps restant (rouge doux, comme les minuteurs de classe).
const DISC: Color32 = Color32::from_rgb(214, 72, 72);

#[derive(Default)]
pub(crate) struct Timer {
    /// Durée choisie, en secondes.
    total: f32,
    /// Temps restant quand le minuteur est arrêté.
    left: f32,
    /// En marche : instant du départ et temps restant à ce moment-là.
    running: Option<(Instant, f32)>,
    /// La fin a déjà été annoncée.
    rang: bool,
    /// Plein écran, sans la barre de gauche.
    pub(crate) projection: bool,
    hide_digits: bool,
}

impl Timer {
    fn remaining(&self) -> f32 {
        match self.running {
            Some((start, from)) => (from - start.elapsed().as_secs_f32()).max(0.0),
            None => self.left,
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    fn set(&mut self, seconds: f32) {
        self.total = seconds.max(1.0);
        self.left = self.total;
        self.running = None;
        self.rang = false;
    }

    fn start(&mut self) {
        if self.remaining() <= 0.0 {
            self.left = self.total;
        }
        self.running = Some((Instant::now(), self.left));
        self.rang = false;
    }

    fn pause(&mut self) {
        self.left = self.remaining();
        self.running = None;
    }

    /// Ajoute (ou retire) du temps, en marche comme à l'arrêt.
    fn adjust(&mut self, delta: f32) {
        let left = (self.remaining() + delta).clamp(0.0, 99.0 * 60.0);
        if left > self.total {
            self.total = left;
        }
        if self.running.is_some() {
            self.running = Some((Instant::now(), left));
        } else {
            self.left = left;
        }
        if left > 0.0 {
            self.rang = false;
        }
    }

    /// « 4:05 » ; au-delà d'une heure, « 1:02:05 ».
    pub(crate) fn clock(&self) -> String {
        let s = self.remaining().ceil() as u32;
        if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        } else {
            format!("{}:{:02}", s / 60, s % 60)
        }
    }
}

impl ClasseFacileApp {
    /// À chaque image, sur n'importe quelle page : fin du compte à rebours.
    pub(crate) fn tick_timer(&mut self, ctx: &egui::Context) {
        if self.timer.total == 0.0 {
            self.timer.set(self.data.timer_seconds.max(1) as f32);
        }
        if !self.timer.is_running() {
            return;
        }
        if self.timer.remaining() <= 0.0 {
            self.timer.pause();
            if !self.timer.rang {
                self.timer.rang = true;
                if self.data.timer_sound {
                    self.music.chime();
                }
                if self.page != Page::Minuteur {
                    self.toast("Minuteur : temps écoulé !");
                }
            }
        } else {
            // Le disque bouge en continu ; ailleurs, la barre de gauche suffit.
            let every = if self.page == Page::Minuteur { 50 } else { 500 };
            ctx.request_repaint_after(Duration::from_millis(every));
        }
    }

    fn choose_timer(&mut self, seconds: u32) {
        self.timer.set(seconds as f32);
        self.data.timer_seconds = seconds;
        save(&self.data);
    }

    pub(crate) fn timer_page(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let projection = self.timer.projection;
        if projection && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.set_projection(ui.ctx(), false);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input() {
            self.toggle_timer();
        }
        if !projection {
            Self::heading(
                ui,
                "Minuteur",
                "Le disque rouge montre le temps qui reste. Espace : lancer ou mettre en pause.",
            );
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for minutes in PRESETS {
                    let selected = self.timer.total == (minutes * 60) as f32;
                    if ui
                        .selectable_label(selected, format!("{minutes} min"))
                        .clicked()
                    {
                        self.choose_timer(minutes * 60);
                    }
                }
                ui.separator();
                ui.label("Autre :");
                let mut minutes = (self.data.timer_seconds / 60).max(1);
                if ui
                    .add(
                        egui::DragValue::new(&mut minutes)
                            .range(1..=99)
                            .suffix(" min"),
                    )
                    .changed()
                {
                    self.choose_timer(minutes * 60);
                }
            });
            ui.add_space(8.0);
        }

        // Le disque occupe toute la place restante, moins les commandes.
        let controls = if projection { 70.0 } else { 110.0 };
        let digits = if self.timer.hide_digits { 0.0 } else { 90.0 };
        let size = (ui.available_height() - controls - digits - 20.0)
            .min(ui.available_width())
            .clamp(160.0, 900.0);
        ui.vertical_centered(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
            if response
                .on_hover_text("Cliquer pour lancer ou mettre en pause")
                .clicked()
            {
                self.toggle_timer();
            }
            self.paint_timer(ui, rect, dark);
            if !self.timer.hide_digits {
                let done = self.timer.remaining() <= 0.0;
                ui.label(
                    RichText::new(if done {
                        "Temps écoulé !".to_owned()
                    } else {
                        self.timer.clock()
                    })
                    .size(if projection { 72.0 } else { 56.0 })
                    .family(theme::bold())
                    .color(if done { DISC } else { theme::text(dark) }),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                // Centre la rangée de boutons sous le disque.
                let width = 560.0_f32.min(ui.available_width());
                ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                ui.spacing_mut().item_spacing.x = 8.0;
                let running = self.timer.is_running();
                if Self::accent_button(ui, if running { "Pause" } else { "Lancer" }) {
                    self.toggle_timer();
                }
                if ui.button("−1 min").clicked() {
                    self.timer.adjust(-60.0);
                }
                if ui.button("+1 min").clicked() {
                    self.timer.adjust(60.0);
                }
                if ui.button("Recommencer").clicked() {
                    let total = self.timer.total;
                    self.timer.set(total);
                }
                if ui
                    .button(if projection {
                        "Quitter la projection"
                    } else {
                        "Projeter"
                    })
                    .on_hover_text("Plein écran, sans la barre de gauche. Échap pour revenir.")
                    .clicked()
                {
                    self.set_projection(ui.ctx(), !projection);
                }
            });
            if !projection {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let width = 380.0_f32.min(ui.available_width());
                    ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                    let mut digits = !self.timer.hide_digits;
                    if ui.checkbox(&mut digits, "Afficher les chiffres").changed() {
                        self.timer.hide_digits = !digits;
                    }
                    let mut sound = self.data.timer_sound;
                    if ui.checkbox(&mut sound, "Son à la fin").changed() {
                        self.data.timer_sound = sound;
                        save(&self.data);
                    }
                });
            }
        });
    }

    fn toggle_timer(&mut self) {
        if self.timer.is_running() {
            self.timer.pause();
        } else {
            self.timer.start();
        }
    }

    pub(crate) fn set_projection(&mut self, ctx: &egui::Context, on: bool) {
        self.timer.projection = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    fn paint_timer(&self, ui: &egui::Ui, rect: egui::Rect, dark: bool) {
        let painter = ui.painter_at(rect.expand(2.0));
        let center = rect.center();
        let radius = rect.width() / 2.0 - 4.0;
        painter.circle_filled(center, radius, theme::card_fill(dark));
        painter.circle_stroke(center, radius, Stroke::new(2.0, theme::border(dark)));
        let total = self.timer.total.max(1.0);
        let fraction = (self.timer.remaining() / total).clamp(0.0, 1.0);
        if fraction > 0.0 {
            // Secteur du temps restant, à gauche de midi : son bord avance dans le sens
            // des aiguilles d'une montre, comme sur les minuteurs de classe.
            let inner = radius * 0.94;
            let steps = (240.0 * fraction).ceil().max(2.0) as usize;
            let mut points = vec![center];
            for i in 0..=steps {
                let a = -PI / 2.0 - TAU * fraction * i as f32 / steps as f32;
                points.push(center + inner * Vec2::new(a.cos(), a.sin()));
            }
            // Un seul maillage, sans lissage entre triangles : pas de coutures visibles.
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(center, DISC);
            for p in &points[1..] {
                mesh.colored_vertex(*p, DISC);
            }
            for k in 1..points.len() as u32 - 1 {
                mesh.add_triangle(0, k, k + 1);
            }
            painter.add(egui::Shape::mesh(mesh));
            // Bords lissés par-dessus le maillage.
            let mut outline = points.clone();
            outline.push(center);
            painter.add(egui::Shape::line(outline, Stroke::new(1.2, DISC)));
        }
        // Graduations : une par minute jusqu'à 15 min, sinon toutes les 5 min.
        let minutes = (total / 60.0).round().max(1.0) as usize;
        let marks = if minutes <= 15 { minutes } else { 12 };
        for k in 0..marks {
            let a = -PI / 2.0 + TAU * k as f32 / marks as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            painter.line_segment(
                [center + dir * radius * 0.86, center + dir * radius * 0.98],
                Stroke::new(3.0, theme::text(dark).gamma_multiply(0.55)),
            );
        }
        painter.circle_filled(center, radius * 0.06, theme::text(dark));
    }
}

#[cfg(test)]
mod tests {
    use super::Timer;

    #[test]
    fn affichage_et_reglages() {
        let mut t = Timer::default();
        t.set(300.0);
        assert_eq!(t.clock(), "5:00");
        t.adjust(-60.0);
        assert_eq!(t.clock(), "4:00");
        assert_eq!(t.total, 300.0);
        t.adjust(120.0);
        assert_eq!(t.clock(), "6:00");
        assert_eq!(t.total, 360.0, "le disque s'agrandit au-delà de la durée");
        t.adjust(-1000.0);
        assert_eq!(t.clock(), "0:00");
        t.set(3725.0);
        assert_eq!(t.clock(), "1:02:05");
    }

    #[test]
    fn relancer_apres_la_fin_repart_du_debut() {
        let mut t = Timer::default();
        t.set(90.0);
        t.adjust(-90.0);
        t.start();
        assert!(t.is_running());
        assert!(t.remaining() > 89.0);
        t.pause();
        assert!(!t.is_running());
        assert!(t.remaining() > 89.0);
    }
}

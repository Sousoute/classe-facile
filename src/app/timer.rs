//! Page « Minuteur » : un disque qui se vide, lisible du fond de la classe.
//! Le temps restant se voit d'un coup d'œil, sans savoir lire l'heure.
use super::*;
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

const PRESETS: [u32; 8] = [1, 2, 3, 5, 10, 15, 20, 30];
/// Couleur du temps restant (rouge doux, comme les minuteurs de classe).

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
                "L’anneau se vide à mesure que le temps passe. Espace : lancer ou mettre en pause.",
            );
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let labels: Vec<String> = PRESETS.iter().map(|m| format!("{m} min")).collect();
                let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
                let selected = PRESETS
                    .iter()
                    .position(|m| self.timer.total == (m * 60) as f32)
                    .unwrap_or(usize::MAX);
                if let Some(i) = widgets::segmented(ui, &labels, selected) {
                    self.choose_timer(PRESETS[i] * 60);
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Autre").color(theme::muted(dark)));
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

        // L'anneau occupe toute la place restante, moins les commandes.
        let controls = if projection { 70.0 } else { 110.0 };
        let size = (ui.available_height() - controls - 20.0)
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
                    if toggle(ui, &mut digits, "Afficher les chiffres").changed() {
                        self.timer.hide_digits = !digits;
                    }
                    let mut sound = self.data.timer_sound;
                    if toggle(ui, &mut sound, "Son à la fin").changed() {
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

    /// Un anneau neutre qui se vide dans le sens des aiguilles d'une montre ;
    /// il passe à l'orange dans la dernière minute seulement : un repère, pas
    /// une alarme permanente. Les chiffres au centre.
    fn paint_timer(&self, ui: &egui::Ui, rect: egui::Rect, dark: bool) {
        let painter = ui.painter_at(rect.expand(2.0));
        let center = rect.center();
        let width = (rect.width() * 0.07).clamp(10.0, 48.0);
        let radius = rect.width() / 2.0 - width / 2.0 - 2.0;
        let total = self.timer.total.max(1.0);
        let remaining = self.timer.remaining();
        let fraction = (remaining / total).clamp(0.0, 1.0);
        let last_minute = remaining <= 60.0 && total > 60.0;
        let color = if last_minute || remaining <= 0.0 {
            theme::urgent(dark)
        } else {
            theme::accent(dark)
        };
        // Un trait de cercle s'épaissit vers l'extérieur : la piste est donc un
        // tracé fermé, centré comme l'arc qui la recouvre.
        let track: Vec<Pos2> = (0..240)
            .map(|i| {
                let a = TAU * i as f32 / 240.0;
                center + radius * Vec2::new(a.cos(), a.sin())
            })
            .collect();
        painter.add(egui::Shape::closed_line(
            track,
            Stroke::new(width, theme::track(dark)),
        ));
        if fraction > 0.0 {
            // Temps restant, à gauche de midi : son bord avance dans le sens
            // des aiguilles d'une montre, comme sur les minuteurs de classe.
            let steps = (240.0 * fraction).ceil().max(2.0) as usize;
            let points: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = -PI / 2.0 - TAU * fraction * i as f32 / steps as f32;
                    center + radius * Vec2::new(a.cos(), a.sin())
                })
                .collect();
            for end in [points[0], points[steps]] {
                painter.circle_filled(end, width / 2.0, color);
            }
            painter.add(egui::Shape::line(points, Stroke::new(width, color)));
        }
        // Graduations discrètes à l'extérieur : une par minute jusqu'à 15 min,
        // sinon douze.
        let minutes = (total / 60.0).round().max(1.0) as usize;
        let marks = if minutes <= 15 { minutes } else { 12 };
        for k in 0..marks {
            let a = -PI / 2.0 + TAU * k as f32 / marks as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            let inner = radius - width / 2.0 - 4.0;
            painter.line_segment(
                [center + dir * (inner - width * 0.35), center + dir * inner],
                Stroke::new(2.0, theme::muted(dark).gamma_multiply(0.6)),
            );
        }
        if !self.timer.hide_digits {
            let done = remaining <= 0.0;
            let text = if done {
                "Temps écoulé".to_owned()
            } else {
                self.timer.clock()
            };
            let size = if done { radius * 0.22 } else { radius * 0.42 };
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                text,
                theme::bold_font(size.max(18.0)),
                if done { color } else { theme::text(dark) },
            );
        }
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

//! Page « Minuteur » : un disque qui se vide, lisible du fond de la classe.
//! Le temps restant se voit d'un coup d'œil, sans savoir lire l'heure.
use super::*;
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

const PRESETS: [u32; 8] = [1, 2, 3, 5, 10, 15, 20, 30];

/// Hauteurs, de haut en bas : les durées, les commandes, les réglages. Leur
/// place est gardée pendant le décompte : l'anneau ne bouge pas.
const CHOICES: f32 = 34.0;
const CONTROLS: f32 = 48.0;
const OPTIONS: f32 = 32.0;
const GAP: f32 = 30.0;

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
    /// Plein écran, sans la barre du haut.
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

    /// Ajoute (ou retire) du temps. Avant le départ, c'est la durée elle-même
    /// qui change ; ensuite, seulement ce qui reste.
    fn adjust(&mut self, delta: f32) {
        if !self.is_running() && self.left == self.total {
            self.set((self.total + delta).clamp(60.0, 99.0 * 60.0));
            return;
        }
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

    /// Arrêté avant la fin, le décompte entamé.
    fn is_paused(&self) -> bool {
        !self.is_running() && self.left > 0.0 && self.left < self.total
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
            // L'anneau bouge en continu ; ailleurs, la barre du haut suffit.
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
        let projection = self.timer.projection;
        if projection && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.set_projection(ui.ctx(), false);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input() {
            self.toggle_timer();
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let room = ui.available_height();
        // Les durées et les réglages s'effacent pendant le décompte.
        let settings = ui.ctx().animate_bool_with_time(
            ui.id().with("settings"),
            !self.timer.is_running(),
            theme::motion(0.25),
        );
        let around = if projection {
            self.leave_projection(ui);
            GAP + CONTROLS
        } else {
            self.timer_choices(ui, settings);
            ui.add_space(GAP);
            CHOICES + GAP + GAP + CONTROLS + GAP + OPTIONS
        };
        let size = (room - around).min(ui.available_width()).max(160.0);
        let (area, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), size), egui::Sense::hover());
        let ring = egui::Rect::from_center_size(area.center(), Vec2::splat(size));
        let response = ui
            .interact(ring, ui.id().with("ring"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            self.toggle_timer();
        }
        self.paint_timer(ui, ring);
        ui.add_space(GAP);
        self.timer_controls(ui);
        if !projection {
            ui.add_space(GAP);
            self.timer_options(ui, settings);
        }
    }

    /// Les durées toutes prêtes, une durée libre, et la projection à droite.
    fn timer_choices(&mut self, ui: &mut egui::Ui, shown: f32) {
        let top = ui.cursor().top();
        let running = self.timer.is_running();
        widgets::centered_row(ui, "choices", CHOICES, |ui| {
            if shown <= 0.0 {
                return;
            }
            ui.multiply_opacity(shown);
            if running {
                ui.disable();
            }
            ui.spacing_mut().item_spacing.x = 10.0;
            let labels = PRESETS.map(|m| m.to_string());
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let selected = PRESETS
                .iter()
                .position(|m| self.timer.total == (m * 60) as f32)
                .unwrap_or(usize::MAX);
            if let Some(i) = widgets::segmented(ui, &labels, selected) {
                self.choose_timer(PRESETS[i] * 60);
            }
            let mut minutes = (self.data.timer_seconds / 60).max(1);
            let free = egui::DragValue::new(&mut minutes)
                .range(1..=99)
                .suffix(" min");
            if ui
                .add(free)
                .on_hover_text("Une autre durée : cliquez et tapez les minutes")
                .changed()
            {
                self.choose_timer(minutes * 60);
            }
        });
        let ink = theme::accent_text(ui.visuals().dark_mode);
        if corner_button(ui, top, "Projeter", ink)
            .on_hover_text("Plein écran, l’anneau seul. Échap pour revenir.")
            .clicked()
        {
            self.set_projection(ui.ctx(), true);
        }
    }

    /// En projection, la sortie ne se montre que si la souris bouge.
    fn leave_projection(&mut self, ui: &mut egui::Ui) {
        const SHOWN: f32 = 2.5;
        let still = ui.input(|i| i.pointer.time_since_last_movement());
        if still > SHOWN {
            return;
        }
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f32(SHOWN - still + 0.1));
        let ink = theme::muted(ui.visuals().dark_mode);
        let top = ui.cursor().top();
        if corner_button(ui, top, "Quitter (Échap)", ink).clicked() {
            self.set_projection(ui.ctx(), false);
        }
    }

    /// Une minute de moins, lancer ou mettre en pause, une minute de plus.
    fn timer_controls(&mut self, ui: &mut egui::Ui) {
        let ink = theme::text(ui.visuals().dark_mode);
        let label = match (self.timer.is_running(), self.timer.is_paused()) {
            (true, _) => "Pause",
            (_, true) => "Reprendre",
            _ if self.timer.left <= 0.0 => "Relancer",
            _ => "Lancer",
        };
        widgets::centered_row(ui, "controls", CONTROLS, |ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if widgets::text_button(ui, "−1 min", 16.0, ink, 76.0).clicked() {
                self.timer.adjust(-60.0);
            }
            if widgets::pill_button(ui, label).clicked() {
                self.toggle_timer();
            }
            if widgets::text_button(ui, "+1 min", 16.0, ink, 76.0).clicked() {
                self.timer.adjust(60.0);
            }
        });
    }

    /// Ce qui se règle une fois pour toutes, et le retour au départ.
    fn timer_options(&mut self, ui: &mut egui::Ui, shown: f32) {
        let running = self.timer.is_running();
        widgets::centered_row(ui, "options", OPTIONS, |ui| {
            if shown <= 0.0 {
                return;
            }
            ui.multiply_opacity(shown);
            if running {
                ui.disable();
            }
            ui.spacing_mut().item_spacing.x = 28.0;
            if self.timer.left != self.timer.total
                && widgets::text_action(ui, "Recommencer", 14.0).clicked()
            {
                self.timer.set(self.timer.total);
            }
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
    /// une alarme permanente. Au centre, le temps restant et la durée choisie.
    fn paint_timer(&self, ui: &egui::Ui, rect: egui::Rect) {
        let dark = ui.visuals().dark_mode;
        let painter = ui.painter_at(rect.expand(2.0));
        let center = rect.center();
        let size = rect.width();
        let width = (size * 0.053).clamp(9.0, 44.0);
        let radius = size / 2.0 - width / 2.0 - 2.0;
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
        if remaining <= 0.0 {
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "Temps écoulé",
                theme::bold_font((size * 0.11).max(18.0)),
                color,
            );
            return;
        }
        if self.timer.hide_digits {
            self.minute_marks(&painter, center, radius - width, dark);
            return;
        }
        let clock = self.timer.clock();
        let fitted = clock_size(&painter, &clock, size);
        let shown =
            ui.ctx()
                .animate_value_with_time(ui.id().with("digits"), fitted, theme::motion(0.3));
        paint_clock(
            &painter,
            center - Vec2::new(0.0, size * 0.045),
            &clock,
            shown,
            theme::text(dark),
        );
        let under = if self.timer.is_running() {
            format!("sur {}", spoken(self.timer.total))
        } else if self.timer.is_paused() {
            "en pause".to_owned()
        } else if self.timer.projection {
            String::new()
        } else {
            "Espace pour lancer".to_owned()
        };
        painter.text(
            center + Vec2::new(0.0, size * 0.162),
            egui::Align2::CENTER_CENTER,
            under,
            FontId::proportional((size * 0.044).max(14.0)),
            theme::muted(dark),
        );
    }

    /// Sans les chiffres, des repères : un par minute jusqu'à 15, sinon douze.
    fn minute_marks(&self, painter: &egui::Painter, center: Pos2, outer: f32, dark: bool) {
        let minutes = (self.timer.total / 60.0).round().max(1.0) as usize;
        let marks = if minutes <= 15 { minutes } else { 12 };
        for k in 0..marks {
            let a = -PI / 2.0 + TAU * k as f32 / marks as f32;
            let dir = Vec2::new(a.cos(), a.sin());
            painter.line_segment(
                [center + dir * (outer * 0.95), center + dir * outer],
                Stroke::new(2.0, theme::muted(dark).gamma_multiply(0.6)),
            );
        }
    }
}

/// Bouton en texte dans le coin haut droit de la page, hors de la mise en page.
fn corner_button(ui: &mut egui::Ui, top: f32, text: &str, ink: Color32) -> egui::Response {
    let right = ui.max_rect().right();
    let corner = egui::Rect::from_min_max(
        Pos2::new(right - 200.0, top),
        Pos2::new(right, top + CHOICES),
    );
    let mut corner = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("corner")
            .max_rect(corner)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    widgets::text_button(&mut corner, text, 15.0, ink, 0.0)
}

/// « 10 minutes », « 1 min 30 », « 1 h 05 ».
fn spoken(seconds: f32) -> String {
    let s = seconds.round() as u32;
    match (s / 3600, s / 60 % 60, s % 60) {
        (0, 1, 0) => "1 minute".to_owned(),
        (0, 0, s) => format!("{s} secondes"),
        (0, m, 0) => format!("{m} minutes"),
        (0, m, s) => format!("{m} min {s:02}"),
        (h, 0, _) => format!("{h} h"),
        (h, m, _) => format!("{h} h {m:02}"),
    }
}

/// Largeur d'un chiffre, la même pour tous : le temps ne tremble pas quand un
/// 1 succède à un 2.
fn digit_width(painter: &egui::Painter, font: &FontId) -> f32 {
    ('0'..='9')
        .map(|d| {
            let ink = Color32::PLACEHOLDER;
            let galley = painter.layout_no_wrap(d.to_string(), font.clone(), ink);
            galley.size().x
        })
        .fold(0.0, f32::max)
        * 0.97
}

/// Chaque caractère et la largeur de sa place. Le premier chiffre garde la
/// sienne : il change rarement, et un 1 en tête laisserait un trou.
fn clock_slots(painter: &egui::Painter, clock: &str, font: &FontId) -> Vec<(char, f32)> {
    let digit = digit_width(painter, font);
    clock
        .chars()
        .enumerate()
        .map(|(i, c)| match c {
            ':' => (c, digit * 0.46),
            '1' if i == 0 => (c, digit * 0.74),
            _ => (c, digit),
        })
        .collect()
}

/// Taille des chiffres dans un anneau de diamètre `ring` : la plus grande qui
/// laisse de l'air sur les côtés.
fn clock_size(painter: &egui::Painter, clock: &str, ring: f32) -> f32 {
    let probe = 100.0;
    let slots = clock_slots(painter, clock, &theme::bold_font(probe));
    let width: f32 = slots.iter().map(|(_, w)| w).sum();
    (ring * 0.31).min(probe * ring * 0.68 / width)
}

fn paint_clock(painter: &egui::Painter, center: Pos2, clock: &str, size: f32, ink: Color32) {
    let font = theme::bold_font(size);
    let slots = clock_slots(painter, clock, &font);
    let mut x = center.x - slots.iter().map(|(_, w)| w).sum::<f32>() / 2.0;
    for (c, width) in slots {
        // Les deux-points à mi-hauteur des chiffres, pas sur la ligne.
        let lift = if c == ':' { size * 0.06 } else { 0.0 };
        painter.text(
            Pos2::new(x + width / 2.0, center.y - lift),
            egui::Align2::CENTER_CENTER,
            c,
            font.clone(),
            ink,
        );
        x += width;
    }
}

#[cfg(test)]
mod tests {
    use super::{Timer, spoken};

    #[test]
    fn affichage_et_reglages() {
        let mut t = Timer::default();
        t.set(300.0);
        assert_eq!(t.clock(), "5:00");
        // Avant le départ, c'est la durée qui change, jamais sous une minute.
        t.adjust(-60.0);
        assert_eq!((t.clock().as_str(), t.total), ("4:00", 240.0));
        t.adjust(-1000.0);
        assert_eq!((t.clock().as_str(), t.total), ("1:00", 60.0));
        // Décompte entamé : la durée reste, il en reste plus ou moins.
        t.set(300.0);
        t.left = 200.0;
        t.adjust(-60.0);
        assert_eq!((t.clock().as_str(), t.total), ("2:20", 300.0));
        t.adjust(220.0);
        assert_eq!(t.clock(), "6:00");
        assert_eq!(t.total, 360.0, "l'anneau repart plein au-delà de la durée");
        t.left = 200.0;
        t.adjust(-1000.0);
        assert_eq!(t.clock(), "0:00");
        t.set(3725.0);
        assert_eq!(t.clock(), "1:02:05");
    }

    #[test]
    fn duree_dite_en_toutes_lettres() {
        assert_eq!(spoken(60.0), "1 minute");
        assert_eq!(spoken(600.0), "10 minutes");
        assert_eq!(spoken(90.0), "1 min 30");
        assert_eq!(spoken(45.0), "45 secondes");
        assert_eq!(spoken(3600.0), "1 h");
        assert_eq!(spoken(3900.0), "1 h 05");
    }

    #[test]
    fn en_pause_seulement_si_le_decompte_est_entame() {
        let mut t = Timer::default();
        t.set(300.0);
        assert!(!t.is_paused(), "pas encore lancé");
        t.left = 240.0;
        assert!(t.is_paused());
        t.start();
        assert!(!t.is_paused());
        t.pause();
        t.adjust(-600.0);
        assert!(!t.is_paused(), "terminé");
    }

    #[test]
    fn relancer_apres_la_fin_repart_du_debut() {
        let mut t = Timer::default();
        t.set(90.0);
        t.left = 0.0;
        t.start();
        assert!(t.is_running());
        assert!(t.remaining() > 89.0);
        t.pause();
        assert!(!t.is_running());
        assert!(t.remaining() > 89.0);
    }
}

use super::*;

impl ClasseFacileApp {
    /// Notification en pastille, en bas au centre : elle glisse vers le haut
    /// en apparaissant, reste le temps de la lire puis s'efface.
    fn show_toast(&mut self, ctx: &egui::Context, message: &str) {
        let dark = self.dark_theme;
        let shown = self.notice_at.elapsed().as_secs_f32();
        let stay = (2.6 + message.chars().count() as f32 * 0.035).min(7.0);
        let fade = theme::motion(0.3).max(0.01);
        if shown > stay + fade {
            self.notice = None;
            return;
        }
        let enter = widgets::progress(ctx, self.notice_at, 0.28);
        let leave = ((shown - stay) / fade).clamp(0.0, 1.0);
        let opacity = enter * (1.0 - leave);
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let offset = (1.0 - enter) * 18.0 + leave * 8.0;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -26.0 + offset])
            .interactable(false)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                ui.multiply_opacity(opacity);
                egui::Frame::new()
                    .fill(if dark {
                        Color32::from_rgb(58, 58, 62)
                    } else {
                        Color32::from_rgb(36, 36, 40)
                    })
                    .corner_radius(20)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(60),
                    })
                    .inner_margin(egui::Margin::symmetric(18, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0);
                        ui.label(RichText::new(message).color(Color32::WHITE));
                    });
            });
    }

    fn show_page(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Accueil => self.home(ui),
            Page::Eleves => self.students_page(ui),
            Page::Notes => self.grades_page(ui),
            Page::Plan => self.seating_page(ui),
            Page::Roulette => self.wheel_page(ui),
            Page::Qcm => self.quiz_page(ui),
            Page::Bibliotheque => self.library_page(ui),
            Page::Banque => self.bank_page(ui),
            Page::Minuteur => self.timer_page(ui),
            Page::Evaluations => self.national_page(ui),
            Page::Fluence => self.fluency_page(ui),
            Page::Diagnostic => self.diagnostic_page(ui),
            Page::Reunion => self.meeting_page(ui),
            Page::Podium => self.podium_page(ui),
        }
    }

    /// Ctrl+Z et Ctrl+Y : la dernière action, ou la frappe quand on est en
    /// train d'écrire. La touche est retirée de la file, sinon le champ qui a
    /// le curseur déferait autre chose en même temps.
    fn undo_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.text_edit_focused() && !self.sheet.cell_untouched() {
            return;
        }
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let (redo, undo) = ctx.input_mut(|i| {
            let redo = i.consume_key(shift, Key::Z) | i.consume_key(Modifiers::COMMAND, Key::Y);
            (redo, i.consume_key(Modifiers::COMMAND, Key::Z))
        });
        if redo {
            self.redo();
        }
        if undo {
            self.undo();
        }
    }

    pub(crate) fn draw(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.sync_from_server();
        self.sync_portal(false);
        if self.portal.is_some() {
            // Sans interaction, egui ne redessine pas : on se réveille pour recevoir les notes.
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        self.undo_keys(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            // Dernière image avant la fermeture : le champ en cours de saisie
            // perd le curseur, ce qui l'enregistre.
            ctx.memory_mut(|m| {
                if let Some(field) = m.focused() {
                    m.surrender_focus(field);
                }
            });
        }
        self.tick_timer(&ctx);
        theme::apply(&ctx, self.dark_theme);
        // egui clears unpainted panel gaps with the renderer's black clear color.
        // Paint the whole client area first so stale panel geometry cannot leave a black strip.
        let client_rect = ctx.content_rect();
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            client_rect,
            CornerRadius::ZERO,
            theme::canvas(self.dark_theme),
        );
        if self.podium.on_stage() {
            self.update_music();
            self.ceremony(root_ui);
            return;
        }
        if self.page.is_french() && !self.data.french {
            self.page = Page::Accueil;
        }
        self.top_bar(root_ui);
        if self.settings_open {
            self.settings_window(&ctx);
        }
        self.class_windows(&ctx);
        self.term_window(&ctx);
        self.roster_tick(&ctx);
        self.roster_window(&ctx);
        self.update_music();
        if self.page != self.shown_page {
            self.shown_page = self.page;
            self.page_since = std::time::Instant::now();
        }
        // Changement de page : la nouvelle apparaît en fondu en remontant un peu.
        let appear = widgets::progress(&ctx, self.page_since, 0.32);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::canvas(self.dark_theme)))
            .show(root_ui, |ui| {
                if self.page == Page::Accueil {
                    let mut painter = ui.painter().clone();
                    painter.multiply_opacity(appear);
                    let text = page_column(ui.max_rect(), self.widest(self.page)).x_range();
                    self.paint_backdrop(&painter, ui.max_rect(), text);
                }
                let output = egui::ScrollArea::vertical()
                    .id_salt(("page", self.page as u8))
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.multiply_opacity(appear);
                        ui.add_space((1.0 - appear) * 14.0);
                        // Rien entre la page et sa marge : une page qui remplit
                        // juste la fenêtre ne défile pas.
                        let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
                        let column = page_column(ui.max_rect(), self.widest(self.page));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                            ui.spacing_mut().item_spacing.y = spacing;
                            ui.set_width(column.width());
                            self.show_page(ui);
                        });
                        ui.add_space(MARGIN_BOTTOM);
                    });
                // Un filet sous la barre du haut dès que la page passe dessous.
                let hidden = (output.state.offset.y / 12.0).clamp(0.0, 1.0);
                if hidden > 0.0 {
                    let top = ui.max_rect().top() + 0.5;
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        top,
                        Stroke::new(1.0, theme::border(self.dark_theme).gamma_multiply(hidden)),
                    );
                }
            });
        if let Some(alert) = take_storage_alert() {
            self.storage_alert = Some(alert);
        }
        if let Some(alert) = self.storage_alert.clone() {
            egui::Window::new("⚠ Problème de données")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 40.0])
                .show(&ctx, |ui| {
                    ui.set_max_width(460.0);
                    ui.label(RichText::new(alert).color(Color32::from_rgb(174, 52, 52)));
                    ui.add_space(8.0);
                    if ui.button("J’ai compris").clicked() {
                        self.storage_alert = None;
                    }
                });
        }
        if let Some(message) = self.notice.clone() {
            if !message.starts_with("seat:") && !message.starts_with("student:") {
                self.show_toast(&ctx, &message);
            }
        }
    }
}

/// Marges d'une page : sur les côtés, et sous son dernier élément.
const MARGIN: f32 = 32.0;
const MARGIN_TOP: f32 = 28.0;
const MARGIN_BOTTOM: f32 = 28.0;

impl ClasseFacileApp {
    /// Largeur au-delà de laquelle une page cesse de s'étirer : sur un grand
    /// écran, un nom et sa note restent à portée de regard. Les écrans qui
    /// montrent toute une salle ou un grand tableau prennent toute la place.
    fn widest(&self, page: Page) -> f32 {
        match page {
            Page::Accueil => 720.0,
            Page::Eleves => 980.0,
            Page::Notes => self.grades_width(),
            Page::Banque | Page::Qcm | Page::Fluence | Page::Diagnostic => 1180.0,
            Page::Bibliotheque => 1400.0,
            Page::Plan
            | Page::Roulette
            | Page::Minuteur
            | Page::Evaluations
            | Page::Reunion
            | Page::Podium => f32::INFINITY,
        }
    }
}

/// Colonne d'une page, centrée dans la fenêtre.
fn page_column(window: egui::Rect, widest: f32) -> egui::Rect {
    let width = (window.width() - 2.0 * MARGIN).min(widest);
    egui::Rect::from_min_max(
        Pos2::new(window.center().x - width / 2.0, window.top() + MARGIN_TOP),
        Pos2::new(
            window.center().x + width / 2.0,
            window.bottom() - MARGIN_BOTTOM,
        ),
    )
}

impl eframe::App for ClasseFacileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui, _frame);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Fenêtre réduite : elle se ferme sans dernière image.
        if self.grades.unsaved() {
            save(&self.data);
        }
    }
}

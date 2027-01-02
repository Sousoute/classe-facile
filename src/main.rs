// Sous Windows, pas de console noire derrière la fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(
    clippy::collapsible_if,
    clippy::manual_is_multiple_of,
    clippy::manual_next_back,
    clippy::possible_missing_else
)]

mod app;
mod backdrop;
mod bank;
mod bulletin;
mod cards_pdf;
mod dates;
mod desktop;
mod diagnostic;
mod export;
mod fanfare;
mod fluency;
mod grading;
mod icons;
mod library;
mod media;
mod meeting;
mod model;
mod music;
mod national;
mod plan;
mod podium;
mod portal;
mod profile;
mod pronote;
mod pronote_list;
mod rallye;
mod report_pdf;
mod roster;
mod rubric;
mod server;
mod shared;
mod snapshots;
mod stats;
mod storage;
mod term;
mod theme;
mod today;
mod voice;
mod wheel;

pub(crate) use model::*;

use eframe::egui;

/// Petite fenêtre qui annonce la mise à jour faite pendant que l'ancienne
/// version est encore ouverte.
fn updated_window() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([460.0, 190.0])
        .with_resizable(false)
        .with_title("Classe Facile est à jour")
        .with_app_id(desktop::APP_ID);
    if let Some(icon) = desktop::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    let mut ready = false;
    eframe::run_ui_native("Classe Facile est à jour", options, move |ui, _| {
        if !ready {
            // Les polices servent dès l'image suivante.
            theme::install_fonts(ui.ctx());
            ready = true;
            ui.ctx().request_repaint();
            return;
        }
        theme::apply(ui.ctx(), false);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::canvas(false))
                    .inner_margin(24.0),
            )
            .show(ui, |ui| {
                let title = concat!("Version ", env!("CARGO_PKG_VERSION"), " installée");
                ui.label(
                    egui::RichText::new(title)
                        .font(theme::bold_font(20.0))
                        .color(theme::text(false)),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "L’ancienne version est encore ouverte. Fermez sa fenêtre, puis \
                         rouvrez Classe Facile depuis votre raccourci habituel.",
                    )
                    .size(15.0)
                    .color(theme::muted(false)),
                );
                ui.add_space(12.0);
                if ui.button("J’ai compris").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
    })
}

/// Demande le mot de passe des données chiffrées, avant d'ouvrir l'application.
/// Linux et Mac ont pour cela une boîte de dialogue du système (`storage`).
#[cfg_attr(not(windows), allow(dead_code))]
fn unlock_window() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([460.0, 230.0])
        .with_resizable(false)
        .with_title("Classe Facile");
    if let Some(icon) = desktop::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    let (mut ready, mut wrong, mut typed) = (false, false, String::new());
    eframe::run_ui_native("Classe Facile, mot de passe", options, move |ui, _| {
        if !ready {
            theme::install_fonts(ui.ctx());
            ready = true;
            ui.ctx().request_repaint();
            return;
        }
        theme::apply(ui.ctx(), false);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::canvas(false))
                    .inner_margin(24.0),
            )
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Déverrouiller Classe Facile")
                        .font(theme::bold_font(20.0))
                        .color(theme::text(false)),
                );
                ui.add_space(8.0);
                let field = ui.add(
                    egui::TextEdit::singleline(&mut typed)
                        .password(true)
                        .hint_text("Mot de passe")
                        .margin(egui::Margin::symmetric(10, 8))
                        .desired_width(f32::INFINITY),
                );
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !entered && !field.has_focus() {
                    field.request_focus();
                }
                ui.add_space(4.0);
                let (text, ink) = if wrong {
                    ("Mot de passe incorrect.", theme::warn_text(false))
                } else {
                    (
                        "En cas de perte, les données sont irrécupérables.",
                        theme::muted(false),
                    )
                };
                ui.label(egui::RichText::new(text).size(14.0).color(ink));
                ui.add_space(12.0);
                if ui.button("Déverrouiller").clicked() || entered {
                    if storage::unlock(&typed) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        wrong = true;
                    }
                }
            });
    })
}

fn main() -> eframe::Result<()> {
    let _instance_lock = match storage::acquire_instance_lock() {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            // Une fenêtre est déjà ouverte : la nouvelle version s'installe
            // quand même, et dit comment passer à elle.
            return if desktop::integrate() {
                updated_window()
            } else {
                Ok(())
            };
        }
        Err(error) => {
            eprintln!("Impossible de vérifier si Classe Facile est déjà ouvert : {error}");
            return Ok(());
        }
    };
    desktop::integrate();
    #[cfg(windows)]
    if storage::secure_store_exists() {
        unlock_window()?;
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([850.0, 600.0])
        .with_title("Classe Facile")
        // Doit correspondre au lanceur (classe-facile.desktop) pour que GNOME
        // rattache la fenêtre à son icône et permette de l'épingler.
        .with_app_id(desktop::APP_ID)
        // Sous Linux, l'application dessine sa barre de titre (`titlebar`).
        .with_decorations(!cfg!(target_os = "linux"));
    if let Some(icon) = desktop::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Classe Facile",
        options,
        Box::new(|cc| {
            theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(app::ClasseFacileApp::default()))
        }),
    )
}

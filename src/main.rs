#![allow(
    clippy::collapsible_if,
    clippy::manual_is_multiple_of,
    clippy::manual_next_back,
    clippy::possible_missing_else
)]

mod app;
mod bank;
mod bulletin;
mod cards_pdf;
mod dates;
mod desktop;
mod diagnostic;
mod export;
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
mod portal;
mod profile;
mod pronote;
mod rallye;
mod report_pdf;
mod rubric;
mod server;
mod snapshots;
mod stats;
mod storage;
mod theme;
mod today;
mod voice;
mod wheel;

pub(crate) use model::*;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let _instance_lock = match storage::acquire_instance_lock() {
        Ok(Some(lock)) => lock,
        Ok(None) => return Ok(()),
        Err(error) => {
            eprintln!("Impossible de vérifier si Classe Facile est déjà ouvert : {error}");
            return Ok(());
        }
    };
    desktop::integrate();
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

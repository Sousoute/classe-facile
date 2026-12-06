#![allow(
    clippy::collapsible_if,
    clippy::manual_is_multiple_of,
    clippy::manual_next_back,
    clippy::possible_missing_else
)]

mod app;
mod export;
mod icons;
mod model;
mod portal;
mod server;
mod stats;
mod storage;
mod theme;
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([850.0, 600.0])
            .with_title("Classe Facile"),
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

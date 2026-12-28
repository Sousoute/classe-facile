//! « Changer d'ordinateur » : exporter tout le profil dans un fichier, le
//! reprendre sur une autre machine (Linux ou Mac).

use super::*;
use crate::profile::{self, UnpackError};

#[derive(Default)]
pub(crate) struct Transfer {
    password: String,
    confirm: String,
    pending: Option<PendingImport>,
    import_password: String,
    /// Dernier résultat : (réussi, texte).
    message: Option<(bool, String)>,
}

struct PendingImport {
    bytes: Vec<u8>,
    file_name: String,
    encrypted: bool,
}

impl ClasseFacileApp {
    pub(crate) fn transfer_settings(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new(
                "Un seul fichier contient vos classes, notes, plans, QCM, livres, ainsi que \
                 les photos, PDF et sons. Copiez-le sur une clé USB ou dans un dossier \
                 partagé, puis ouvrez-le avec « Importer » sur l’autre ordinateur, Linux, Windows ou Mac.",
            )
            .color(theme::muted(dark)),
        );
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.transfer.password)
                .password(true)
                .hint_text("Mot de passe du fichier (recommandé)")
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(340.0),
        );
        if !self.transfer.password.is_empty() {
            ui.add(
                egui::TextEdit::singleline(&mut self.transfer.confirm)
                    .password(true)
                    .hint_text("Confirmer le mot de passe")
                    .margin(egui::Margin::symmetric(10, 7))
                    .desired_width(340.0),
            );
        }
        ui.label(
            RichText::new(
                "Le fichier contient des données d’élèves : protégez-le s’il voyage sur une clé.",
            )
            .size(12.0)
            .color(theme::muted(dark)),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if widgets::filled_button(ui, "Exporter mon profil…", None, 34.0).clicked() {
                self.export_profile();
            }
            if ui.button("Importer un profil…").clicked() {
                self.pick_profile();
            }
        });

        if self.transfer.pending.is_some() {
            ui.add_space(8.0);
            self.confirm_import(ui);
        }
        self.transfer_message(ui);
    }

    /// Première ouverture sur un nouvel ordinateur : reprendre un profil exporté.
    pub(crate) fn welcome_import(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        ui.label(
            RichText::new("Vous changez d’ordinateur ?")
                .size(17.0)
                .family(theme::bold())
                .color(theme::text(dark)),
        );
        ui.label(
            RichText::new(
                "Ouvrez le fichier .classefacile exporté depuis l’ancien ordinateur \
                 (Paramètres → Changer d’ordinateur) : classes, notes, photos et réglages \
                 reviennent tels quels.",
            )
            .color(theme::muted(dark)),
        );
        ui.add_space(6.0);
        if ui.button("Importer un profil…").clicked() {
            self.pick_profile();
        }
        if self.transfer.pending.is_some() {
            ui.add_space(8.0);
            self.confirm_import(ui);
        }
        self.transfer_message(ui);
    }

    fn transfer_message(&self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        if let Some((ok, text)) = &self.transfer.message {
            ui.add_space(6.0);
            ui.label(RichText::new(text).color(if *ok {
                theme::accent_text(dark)
            } else {
                theme::warn_text(dark)
            }));
        }
    }

    fn export_profile(&mut self) {
        let password = self.transfer.password.clone();
        if !password.is_empty() {
            if password.chars().count() < 8 {
                self.transfer.message = Some((
                    false,
                    "Mot de passe trop court : 8 caractères minimum.".into(),
                ));
                return;
            }
            if password != self.transfer.confirm {
                self.transfer.message = Some((
                    false,
                    "Les deux mots de passe ne sont pas identiques.".into(),
                ));
                return;
            }
        }
        let name = format!(
            "profil-classe-facile-{}.{}",
            crate::library::today(),
            profile::EXTENSION
        );
        let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(&name)
            .add_filter("Profil Classe Facile", &[profile::EXTENSION])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension(profile::EXTENSION);
        }
        let result = profile::pack(&self.data, Some(&password)).and_then(|packed| {
            std::fs::write(&path, &packed.bytes)
                .map(|()| packed)
                .map_err(|e| e.to_string())
        });
        self.transfer.message = Some(match result {
            Ok(packed) => {
                let mut text = format!(
                    "Profil exporté ({}, {} fichier{} joint{}){}.",
                    size_text(packed.bytes.len()),
                    packed.files,
                    if packed.files > 1 { "s" } else { "" },
                    if packed.files > 1 { "s" } else { "" },
                    if password.is_empty() {
                        ", sans mot de passe"
                    } else {
                        ", protégé par mot de passe"
                    }
                );
                if !packed.missing.is_empty() {
                    text.push_str(&format!(
                        " {} fichier{} déjà introuvable{} sur cet ordinateur n’a pas pu être joint.",
                        packed.missing.len(),
                        if packed.missing.len() > 1 { "s" } else { "" },
                        if packed.missing.len() > 1 { "s" } else { "" },
                    ));
                }
                self.transfer.password.clear();
                self.transfer.confirm.clear();
                (true, text)
            }
            Err(error) => (false, format!("Export impossible : {error}")),
        });
    }

    fn pick_profile(&mut self) {
        #[cfg(debug_assertions)]
        let picked = std::env::var_os("CF_PICK").map(std::path::PathBuf::from);
        #[cfg(not(debug_assertions))]
        let picked: Option<std::path::PathBuf> = None;
        let Some(path) = picked.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Profil Classe Facile", &[profile::EXTENSION])
                .pick_file()
        }) else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.transfer.message = None;
                self.transfer.import_password.clear();
                self.transfer.pending = Some(PendingImport {
                    encrypted: profile::is_encrypted(&bytes),
                    bytes,
                    file_name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                });
            }
            Err(error) => {
                self.transfer.message = Some((false, format!("Lecture impossible : {error}")));
            }
        }
    }

    fn confirm_import(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let Some(pending) = &self.transfer.pending else {
            return;
        };
        let (file_name, encrypted) = (pending.file_name.clone(), pending.encrypted);
        let empty = self.data.classes.is_empty();
        let action = if empty {
            "Importer"
        } else {
            "Remplacer mes données"
        };
        let mut replace = false;
        let mut cancel = false;
        egui::Frame::new()
            .fill(theme::card_fill(dark))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.visuals_mut().text_edit_bg_color = Some(theme::control_fill(dark));
                ui.label(RichText::new(format!("Importer « {file_name} »")).strong());
                if empty {
                    ui.label(
                        RichText::new("Le profil sera installé sur cet ordinateur.")
                            .color(theme::muted(dark)),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            "Toutes les données de cet ordinateur seront remplacées par celles \
                             du profil. Une copie des données actuelles est gardée à côté du \
                             fichier de données.",
                        )
                        .color(theme::warn_text(dark)),
                    );
                }
                if encrypted {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.transfer.import_password)
                            .password(true)
                            .hint_text("Mot de passe du profil")
                            .margin(egui::Margin::symmetric(10, 7))
                            .desired_width(340.0),
                    );
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        replace = true;
                    }
                }
                ui.horizontal(|ui| {
                    if widgets::filled_button(ui, action, None, 34.0).clicked() {
                        replace = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            self.transfer.pending = None;
        } else if replace {
            self.import_profile();
        }
    }

    fn import_profile(&mut self) {
        let Some(pending) = &self.transfer.pending else {
            return;
        };
        let folder = profile::import_folder();
        let password = self.transfer.import_password.clone();
        let (data, files) = match profile::unpack(&pending.bytes, Some(&password), &folder) {
            Ok(unpacked) => unpacked,
            Err(UnpackError::Password) => {
                self.transfer.message = Some((false, "Mot de passe incorrect.".into()));
                return;
            }
            Err(UnpackError::Invalid(error)) => {
                let _ = std::fs::remove_dir_all(&folder);
                self.transfer.message = Some((false, format!("Import impossible : {error}")));
                return;
            }
        };
        if let Err(error) = keep_copy_before("import") {
            let _ = std::fs::remove_dir_all(&folder);
            self.transfer.message = Some((
                false,
                format!("Import annulé : copie des données actuelles impossible ({error})."),
            ));
            return;
        }
        self.replace_data(data);
        let classes = self.data.classes.len();
        self.transfer = Transfer::default();
        self.transfer.message = Some((
            true,
            format!(
                "Profil importé : {classes} classe{}, {files} fichier{}.",
                if classes > 1 { "s" } else { "" },
                if files > 1 { "s" } else { "" },
            ),
        ));
        self.toast("Profil importé. Bienvenue sur ce nouvel ordinateur !");
    }
}

impl ClasseFacileApp {
    /// Remplace toutes les données (profil importé, retour à une sauvegarde).
    /// Le dossier de sauvegarde, propre à cet ordinateur, est conservé.
    pub(crate) fn replace_data(&mut self, mut data: Data) {
        data.backup_folder = self.data.backup_folder.take();
        data.roster_folder = self.data.roster_folder.take();
        self.roster = Default::default();
        self.data = data;
        self.data.active_class = self
            .data
            .active_class
            .min(self.data.classes.len().saturating_sub(1));
        self.dark_theme = self.data.dark_theme;
        theme::set_accent(self.data.accent);
        theme::set_reduce_motion(self.data.reduce_motion);
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.textures.clear();
        self.class_changed();
        self.page = Page::Accueil;
        save(&self.data);
    }
}

pub(crate) fn size_text(bytes: usize) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1.0 {
        format!("{mb:.1} Mo").replace('.', ",")
    } else {
        format!("{} Ko", (bytes / 1024).max(1))
    }
}

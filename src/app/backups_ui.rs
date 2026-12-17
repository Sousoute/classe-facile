//! Paramètres → Sauvegardes : revenir à un jour précédent, copie quotidienne
//! vers un dossier choisi.

use super::*;
use crate::snapshots;

#[derive(Default)]
pub(crate) struct Backups {
    chosen: Option<String>,
    confirm: bool,
    message: Option<(bool, String)>,
}

impl ClasseFacileApp {
    pub(crate) fn backup_settings(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let saved = snapshots::list(&snapshots::snapshot_dir());
        ui.label(
            RichText::new(format!(
                "Chaque jour, avant la première modification, Classe Facile garde une copie de \
                 vos données ; les {} derniers jours sont conservés. Une erreur remarquée le \
                 lendemain se répare en revenant à la veille.",
                snapshots::KEEP_DAYS
            ))
            .color(theme::muted(dark)),
        );
        ui.add_space(6.0);
        if saved.is_empty() {
            ui.label(
                RichText::new("Pas encore de sauvegarde : la première sera faite à la prochaine modification.")
                    .color(theme::muted(dark)),
            );
        } else {
            ui.horizontal(|ui| {
                let selected = self
                    .backups
                    .chosen
                    .as_deref()
                    .map(snapshots::label)
                    .unwrap_or_else(|| "Choisir un jour…".into());
                egui::ComboBox::from_id_salt("backup_day")
                    .selected_text(selected)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for snapshot in &saved {
                            let text = format!(
                                "{} — {}",
                                snapshots::label(&snapshot.date),
                                super::transfer::size_text(snapshot.bytes as usize)
                            );
                            if ui
                                .selectable_label(
                                    self.backups.chosen.as_deref() == Some(&snapshot.date),
                                    text,
                                )
                                .clicked()
                            {
                                self.backups.chosen = Some(snapshot.date.clone());
                                self.backups.confirm = false;
                                self.backups.message = None;
                            }
                        }
                    });
                if ui
                    .add_enabled(
                        self.backups.chosen.is_some(),
                        egui::Button::new("Revenir à ce jour…"),
                    )
                    .clicked()
                {
                    self.backups.confirm = true;
                }
            });
        }
        if self.backups.confirm
            && let Some(date) = self.backups.chosen.clone()
        {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Les données reviendront à leur état du {}, avant la première modification \
                     de ce jour-là. Tout ce qui a été fait depuis sera retiré ; une copie des \
                     données actuelles est gardée.",
                    snapshots::label(&date)
                ))
                .color(theme::warn_text(dark)),
            );
            ui.horizontal(|ui| {
                if widgets::filled_button(ui, "Revenir à ce jour", None, 34.0).clicked() {
                    self.restore_snapshot(&date, &saved);
                }
                if ui.button("Annuler").clicked() {
                    self.backups.confirm = false;
                }
            });
        }

        ui.add_space(10.0);
        ui.label(RichText::new("Copie quotidienne vers un dossier").strong());
        ui.label(
            RichText::new(format!(
                "Une clé USB ou un dossier synchronisé : en cas de panne ou de vol de cet \
                 ordinateur, vos données sont ailleurs. Chaque jour, un profil complet \
                 (.classefacile, photos et PDF compris) y est déposé ; les {} derniers sont \
                 gardés. Il s’ouvre avec « Importer un profil… ».",
                snapshots::KEEP_EXTERNAL
            ))
            .color(theme::muted(dark)),
        );
        match self.data.backup_folder.clone() {
            Some(folder) => {
                ui.label(RichText::new(&folder).monospace().size(12.0));
                ui.label(
                    RichText::new(if secure_store_exists() {
                        "Protégé par le mot de passe de chiffrement de vos données."
                    } else {
                        "Non chiffré : activez le chiffrement ci-dessous si ce dossier quitte le collège ou la maison."
                    })
                    .size(12.0)
                    .color(if secure_store_exists() {
                        theme::muted(dark)
                    } else {
                        theme::warn_text(dark)
                    }),
                );
                ui.horizontal(|ui| {
                    if ui.button("Sauvegarder maintenant").clicked() {
                        self.export_backup_now(&folder);
                    }
                    if ui.button("Changer de dossier…").clicked() {
                        self.pick_backup_folder();
                    }
                    if ui.button("Arrêter").clicked() {
                        self.data.backup_folder = None;
                        save(&self.data);
                        self.backups.message = Some((true, "Copie quotidienne arrêtée.".into()));
                    }
                });
            }
            None => {
                if ui.button("Choisir un dossier…").clicked() {
                    self.pick_backup_folder();
                }
            }
        }
        if let Some((ok, text)) = &self.backups.message {
            ui.add_space(4.0);
            ui.label(RichText::new(text).color(if *ok {
                theme::accent_text(dark)
            } else {
                theme::warn_text(dark)
            }));
        }
    }

    fn pick_backup_folder(&mut self) {
        #[cfg(debug_assertions)]
        let picked = std::env::var_os("CF_PICK_DIR").map(std::path::PathBuf::from);
        #[cfg(not(debug_assertions))]
        let picked: Option<std::path::PathBuf> = None;
        let Some(folder) = picked.or_else(|| rfd::FileDialog::new().pick_folder()) else {
            return;
        };
        let folder = folder.to_string_lossy().into_owned();
        self.data.backup_folder = Some(folder.clone());
        save(&self.data);
        self.export_backup_now(&folder);
    }

    fn export_backup_now(&mut self, folder: &str) {
        let password = store_password().lock().ok().and_then(|p| p.clone());
        let password = password.filter(|_| secure_store_exists());
        self.backups.message = Some(
            match snapshots::export_now(
                std::path::Path::new(folder),
                &self.data,
                &crate::library::today(),
                password.as_deref(),
            ) {
                Ok(path) => (
                    true,
                    format!(
                        "Profil déposé : {}",
                        path.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    ),
                ),
                Err(error) => (false, format!("Copie impossible : {error}")),
            },
        );
    }

    fn restore_snapshot(&mut self, date: &str, saved: &[snapshots::Snapshot]) {
        let Some(snapshot) = saved.iter().find(|s| s.date == date) else {
            return;
        };
        let result = std::fs::read(&snapshot.path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let plain = if bytes.starts_with(b"CFENC1") {
                    let password = store_password().lock().ok().and_then(|p| p.clone()).ok_or(
                        "cette sauvegarde est chiffrée ; activez le chiffrement pour la lire",
                    )?;
                    decrypt_store(&bytes, password.as_bytes())
                        .ok_or("cette sauvegarde a été chiffrée avec un autre mot de passe")?
                } else {
                    bytes
                };
                let mut data: Data = serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
                check_version(&data)?;
                migrate_data(&mut data);
                Ok(data)
            })
            .and_then(|data| keep_copy_before("retour").map(|()| data));
        match result {
            Ok(data) => {
                self.replace_data(data);
                self.backups = Backups::default();
                self.backups.message = Some((
                    true,
                    format!("Données revenues au {}.", snapshots::label(date)),
                ));
                self.toast(format!("Retour au {} effectué.", snapshots::label(date)));
            }
            Err(error) => {
                self.backups.message = Some((false, format!("Retour impossible : {error}")));
            }
        }
    }
}

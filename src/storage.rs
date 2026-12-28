use crate::model::{Data, migrate_data};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use std::{fs, path::PathBuf, sync::Mutex};

pub(crate) struct InstanceLock(fs::File);
impl InstanceLock {
    pub(crate) fn acquire() -> std::io::Result<Option<Self>> {
        let path = directories::BaseDirs::new()
            .map(|dirs| dirs.data_dir().join("classe-facile/app.lock"))
            .unwrap_or_else(|| PathBuf::from("classe-facile.lock"));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        use fs2::FileExt;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Some(Self(file))),
            // Windows a son propre code pour « déjà verrouillé ».
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.raw_os_error() == fs2::lock_contended_error().raw_os_error() =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}
impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.0);
    }
}
pub(crate) fn acquire_instance_lock() -> std::io::Result<Option<InstanceLock>> {
    InstanceLock::acquire()
}
pub(crate) fn data_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().join(".classe-facile.json"))
        .unwrap_or_else(|| PathBuf::from(".classe-facile.json"))
}
static STORE_PASSWORD: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
pub(crate) fn store_password() -> &'static Mutex<Option<String>> {
    STORE_PASSWORD.get_or_init(|| Mutex::new(None))
}
pub(crate) fn load() -> Data {
    let result = if secure_store_exists() {
        let password = ask_password();
        let Some(password) = password else {
            set_storage_alert(
                "Déverrouillage annulé : aucune donnée chiffrée n’a été chargée.".into(),
            );
            return Data::default();
        };
        let Ok(bytes) = fs::read(secure_store_path()) else {
            set_storage_alert("Lecture du fichier chiffré impossible.".into());
            return Data::default();
        };
        let Some(plain) = decrypt_store(&bytes, password.as_bytes()) else {
            set_storage_alert(
                "Mot de passe incorrect : les données chiffrées n’ont pas pu être déverrouillées."
                    .into(),
            );
            return Data::default();
        };
        if let Ok(mut saved) = store_password().lock() {
            *saved = Some(password);
        }
        serde_json::from_slice::<Data>(&plain)
    } else {
        match fs::read(data_path()) {
            Ok(bytes) if bytes.starts_with(b"CFENC1") => return Data::default(),
            Ok(bytes) => serde_json::from_slice::<Data>(&bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Data::default(),
            Err(error) => {
                set_storage_alert(format!("Lecture des données impossible : {error}"));
                return Data::default();
            }
        }
    };
    match result {
        Ok(mut data) => {
            migrate_data(&mut data);
            if let Err(reason) = check_version(&data) {
                set_storage_alert(format!("{reason} Rien ne sera enregistré d’ici là."));
                if let Ok(mut lock) = READ_ONLY.lock() {
                    *lock = Some(reason);
                }
            }
            if data.classes.iter().any(|class| {
                class.name == "0"
                    && class.students.is_empty()
                    && class.grades.is_empty()
                    && class.quizzes.is_empty()
            }) {
                data.classes.retain(|class| {
                    !(class.name == "0"
                        && class.students.is_empty()
                        && class.grades.is_empty()
                        && class.quizzes.is_empty())
                });
                data.active_class = data.active_class.min(data.classes.len().saturating_sub(1));
                set_storage_alert("Une classe vide nommée « 0 » a été supprimée au chargement. Les autres classes et leurs données ont été conservées.".into());
            }
            data
        }
        Err(error) => {
            let path = if secure_store_exists() {
                secure_store_path()
            } else {
                data_path()
            };
            match quarantine_corrupt_file(&path) {
                Ok(()) => set_storage_alert("Le fichier de données était invalide. Il a été conservé sous un nom .corrupt-*. Aucune sauvegarde ne l’écrasera; récupérez ou restaurez vos données avant de continuer.".into()),
                Err(rename_error) => set_storage_alert(format!("Données invalides ({error}); déplacement de protection impossible : {rename_error}. Aucune sauvegarde ne sera effectuée.")),
            }
            Data::default()
        }
    }
}
static STORAGE_ALERT: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
pub(crate) fn set_storage_alert(message: String) {
    if let Ok(mut alert) = STORAGE_ALERT.get_or_init(|| Mutex::new(None)).lock() {
        *alert = Some(message);
    }
}
/// Retire l’alerte en attente, pour que l’interface l’affiche une seule fois.
pub(crate) fn take_storage_alert() -> Option<String> {
    STORAGE_ALERT
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut alert| alert.take())
}
/// Avant de remplacer toutes les données (import d'un profil, retour à une
/// sauvegarde) : garde une copie du fichier actuel, chiffré ou non, tel quel,
/// sous le nom `….avant-<what>-<horodatage>`.
pub(crate) fn keep_copy_before(what: &str) -> Result<(), String> {
    let path = if secure_store_exists() {
        secure_store_path()
    } else {
        data_path()
    };
    if !path.exists() {
        return Ok(());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let target = path.with_file_name(format!(
        "{}.avant-{what}-{stamp}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    fs::copy(&path, target)
        .map(|_| ())
        .map_err(|error| error.to_string())
}
pub(crate) fn quarantine_corrupt_file(path: &std::path::Path) -> std::io::Result<()> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let target = path.with_file_name(format!(
        "{}.corrupt-{stamp}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    fs::rename(path, &target)
}
pub(crate) fn save(data: &Data) {
    if let Err(error) = save_inner(data) {
        set_storage_alert(format!("Sauvegarde impossible : {error}"));
    }
}
/// Fichier écrit par une version plus récente : on ne l'écrase pas, pour ne
/// pas perdre ce que cette version ne connaît pas.
static READ_ONLY: Mutex<Option<String>> = Mutex::new(None);
/// L'échec de la copie externe n'est signalé qu'une fois par séance.
static EXTERNAL_WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Refuse un fichier venu d'une version plus récente de Classe Facile.
pub(crate) fn check_version(data: &Data) -> Result<(), String> {
    if crate::snapshots::is_newer(&data.version, VERSION) {
        Err(format!(
            "Ces données viennent de Classe Facile {}, plus récente que cette version ({VERSION}). \
             Mettez Classe Facile à jour pour les ouvrir sans rien perdre.",
            data.version
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn save_inner(data: &Data) -> Result<(), String> {
    if let Some(reason) = READ_ONLY.lock().map_err(|e| e.to_string())?.clone() {
        return Err(reason);
    }
    let mut value = serde_json::to_value(data).map_err(|error| error.to_string())?;
    value["version"] = serde_json::Value::String(VERSION.into());
    let json = serde_json::to_vec_pretty(&value).map_err(|error| error.to_string())?;
    let encrypted = secure_store_exists();
    let destination = if encrypted {
        secure_store_path()
    } else {
        data_path()
    };
    let password = if encrypted {
        let saved = store_password().lock().map_err(|error| error.to_string())?;
        Some(
            saved
                .clone()
                .ok_or_else(|| "Mot de passe de sauvegarde indisponible.".to_owned())?,
        )
    } else {
        None
    };
    let bytes = match &password {
        Some(password) => encrypt_store(&json, password.as_bytes())
            .ok_or_else(|| "Chiffrement de sauvegarde impossible.".to_owned())?,
        None => json,
    };
    let today = crate::library::today();
    if destination.exists() {
        // L'état d'avant la première modification du jour.
        if let Err(error) =
            crate::snapshots::take_daily(&crate::snapshots::snapshot_dir(), &destination, &today)
        {
            set_storage_alert(format!("Sauvegarde du jour impossible : {error}"));
        }
        rotate_backups(&destination)?;
    } else if !encrypted && backup_path(&destination, 1).exists() {
        return Err("Une sauvegarde de récupération existe déjà; restaurez ou retirez-la avant de créer un nouveau fichier.".into());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    crate::snapshots::write_durably(&destination, &bytes)?;
    if let Some(folder) = &data.backup_folder {
        match crate::snapshots::export_daily(
            std::path::Path::new(folder),
            data,
            &today,
            password.as_deref(),
        ) {
            Ok(_) => EXTERNAL_WARNED.store(false, std::sync::atomic::Ordering::Relaxed),
            Err(error) => {
                if !EXTERNAL_WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    set_storage_alert(format!(
                        "Copie du jour vers le dossier de sauvegarde impossible : {error}. \
                         Vos données sont bien enregistrées sur cet ordinateur."
                    ));
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn rotate_backups(destination: &std::path::Path) -> Result<(), String> {
    for rotation in (1..=3).rev() {
        let old = backup_path(destination, rotation);
        let new = backup_path(destination, rotation + 1);
        if rotation == 3 {
            if old.exists() {
                fs::remove_file(old).map_err(|error| error.to_string())?;
            }
        } else if old.exists() {
            fs::rename(old, new).map_err(|error| error.to_string())?;
        }
    }
    fs::copy(destination, backup_path(destination, 1)).map_err(|error| error.to_string())?;
    Ok(())
}
pub(crate) fn backup_path(destination: &std::path::Path, rotation: usize) -> PathBuf {
    let suffix = if rotation == 1 {
        ".bak".to_owned()
    } else {
        format!(".bak.{}", rotation - 1)
    };
    let name = destination
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(".classe-facile.json");
    destination.with_file_name(format!("{name}{suffix}"))
}
pub(crate) fn secure_store_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().join(".classe-facile.secure"))
        .unwrap_or_else(|| PathBuf::from(".classe-facile.secure"))
}
pub(crate) fn secure_store_exists() -> bool {
    secure_store_path().exists()
}
pub(crate) fn derive_key(password: &[u8], salt: &[u8]) -> Option<[u8; 32]> {
    let params = argon2::Params::new(19456, 2, 1, Some(32)).ok()?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut key = [0u8; 32];
    argon.hash_password_into(password, salt, &mut key).ok()?;
    Some(key)
}
pub(crate) fn encrypt_store(plain: &[u8], password: &[u8]) -> Option<Vec<u8>> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut salt).ok()?;
    getrandom::fill(&mut nonce).ok()?;
    let key = derive_key(password, &salt)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&key).ok()?;
    let encrypted = cipher.encrypt(XNonce::from_slice(&nonce), plain).ok()?;
    let mut out = b"CFENC1".to_vec();
    out.extend(salt);
    out.extend(nonce);
    out.extend(encrypted);
    Some(out)
}
pub(crate) fn decrypt_store(bytes: &[u8], password: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 46 {
        return None;
    }
    let salt = &bytes[6..22];
    let nonce = &bytes[22..46];
    let key = derive_key(password, salt)?;
    XChaCha20Poly1305::new_from_slice(&key)
        .ok()?
        .decrypt(XNonce::from_slice(nonce), &bytes[46..])
        .ok()
}

/// Retient le mot de passe s'il ouvre bien les données chiffrées.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn unlock(password: &str) -> bool {
    let right = fs::read(secure_store_path())
        .is_ok_and(|bytes| decrypt_store(&bytes, password.as_bytes()).is_some());
    if right && let Ok(mut saved) = store_password().lock() {
        *saved = Some(password.to_owned());
    }
    right
}

/// Demande le mot de passe du stockage chiffré dans une fenêtre du système
/// (zenity sous Linux, boîte de dialogue AppleScript sous macOS).
fn ask_password() -> Option<String> {
    // Sous Windows, `unlock_window` l'a déjà demandé et vérifié.
    if cfg!(windows) {
        return store_password().lock().ok()?.clone();
    }
    const TITLE: &str = "Déverrouiller Classe Facile";
    const TEXT: &str =
        "Saisissez le mot de passe. En cas de perte, les données sont irrécupérables.";
    let mut command = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("osascript");
        c.args([
            "-e",
            &format!(
                "display dialog \"{TEXT}\" default answer \"\" with hidden answer with title \"{TITLE}\""
            ),
            "-e",
            "text returned of result",
        ]);
        c
    } else {
        let mut c = std::process::Command::new("zenity");
        c.args([
            "--password",
            &format!("--title={TITLE}"),
            &format!("--text={TEXT}"),
        ]);
        c
    };
    command
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .trim_end_matches('\n')
                .to_owned()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_path_preserves_destination_name() {
        assert_eq!(
            backup_path(std::path::Path::new("/tmp/.classe-facile.json"), 1),
            PathBuf::from("/tmp/.classe-facile.json.bak")
        );
        assert_eq!(
            backup_path(std::path::Path::new("/tmp/.classe-facile.secure"), 2),
            PathBuf::from("/tmp/.classe-facile.secure.bak.1")
        );
    }

    #[test]
    fn encrypt_and_decrypt_store_roundtrip() {
        let plain = br#"{"classes":[]}"#;
        let encrypted = encrypt_store(plain, b"mot-de-passe-long").unwrap();
        assert!(encrypted.starts_with(b"CFENC1"));
        assert_eq!(
            decrypt_store(&encrypted, b"mot-de-passe-long").as_deref(),
            Some(plain.as_slice())
        );
        assert!(decrypt_store(&encrypted, b"mauvais-mot-de-passe").is_none());
    }

    #[test]
    fn decrypt_rejects_truncated_or_tampered_files() {
        let mut encrypted = encrypt_store(b"notes", b"mot-de-passe-long").unwrap();
        assert!(decrypt_store(&encrypted[..40], b"mot-de-passe-long").is_none());
        let last = encrypted.len() - 1;
        encrypted[last] ^= 1;
        assert!(decrypt_store(&encrypted, b"mot-de-passe-long").is_none());
    }

    #[test]
    fn rotate_backups_keeps_three_generations() {
        let dir = std::env::temp_dir().join(format!("classe-facile-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("data.json");
        for generation in 1..=5 {
            fs::write(&file, format!("v{generation}")).unwrap();
            rotate_backups(&file).unwrap();
        }
        let read = |rotation| fs::read_to_string(backup_path(&file, rotation)).unwrap();
        assert_eq!(read(1), "v5");
        assert_eq!(read(2), "v4");
        assert_eq!(read(3), "v3");
        assert!(!backup_path(&file, 4).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn storage_alert_is_delivered_once() {
        set_storage_alert("Sauvegarde impossible".into());
        assert_eq!(
            take_storage_alert().as_deref(),
            Some("Sauvegarde impossible")
        );
        assert_eq!(take_storage_alert(), None);
    }
}

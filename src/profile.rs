//! Profil transportable : toutes les données et tous les fichiers qu'elles
//! citent (photos, couvertures, PDF, sons) dans un seul fichier `.classefacile`,
//! à reprendre sur un autre ordinateur, Linux ou Mac.
//!
//! Les données enregistrent des chemins absolus, propres à chaque machine
//! (`/home/…` sous Linux, `/Users/…/Library/…` sur Mac). À l'export, chaque
//! chemin vers un fichier existant est remplacé par une référence interne ;
//! à l'import, les fichiers sont recopiés dans le dossier de l'application et
//! les références redeviennent des chemins de la nouvelle machine.
//!
//! Format : `CFPROFIL1`, le nombre d'entrées, puis pour chacune son nom et son
//! contenu ; la première est `profil.json`. Avec un mot de passe, le tout est
//! chiffré comme le fichier de données (Argon2id + XChaCha20-Poly1305).

use crate::model::Data;
use crate::storage::{decrypt_store, encrypt_store};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const EXTENSION: &str = "classefacile";
const MAGIC: &[u8] = b"CFPROFIL1";
const ENCRYPTED: &[u8] = b"CFENC1";
const DATA_ENTRY: &str = "profil.json";
const REFERENCE: &str = "cf-profil:";

pub(crate) struct Packed {
    pub(crate) bytes: Vec<u8>,
    /// Fichiers embarqués.
    pub(crate) files: usize,
    /// Chemins cités par les données mais absents du disque.
    pub(crate) missing: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum UnpackError {
    /// Le profil est chiffré et le mot de passe manque ou est faux.
    Password,
    Invalid(String),
}

pub(crate) fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.starts_with(ENCRYPTED)
}

/// Emballe les données et leurs fichiers.
pub(crate) fn pack(data: &Data, password: Option<&str>) -> Result<Packed, String> {
    let mut value = serde_json::to_value(data).map_err(|e| e.to_string())?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut missing = Vec::new();
    let mut failure = None;
    walk_strings(&mut value, &mut |text| {
        if failure.is_some() || !looks_like_path(text) {
            return;
        }
        if let Some(reference) = seen.get(text.as_str()) {
            *text = reference.clone();
            return;
        }
        let path = Path::new(text.as_str());
        if path.is_dir() {
            return;
        }
        if !path.is_file() {
            if !missing.contains(text) {
                missing.push(text.clone());
            }
            return;
        }
        match fs::read(path) {
            Ok(bytes) => {
                let name = format!(
                    "fichiers/{}-{}",
                    entries.len() + 1,
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "fichier".into())
                );
                let reference = format!("{REFERENCE}{name}");
                seen.insert(text.clone(), reference.clone());
                entries.push((name, bytes));
                *text = reference;
            }
            Err(error) => failure = Some(format!("{text} : {error}")),
        }
    });
    if let Some(error) = failure {
        return Err(format!("Lecture impossible de {error}"));
    }
    let json = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
    let files = entries.len();
    entries.insert(0, (DATA_ENTRY.into(), json));

    let mut bytes = MAGIC.to_vec();
    bytes.extend((entries.len() as u32).to_le_bytes());
    for (name, content) in &entries {
        bytes.extend((name.len() as u32).to_le_bytes());
        bytes.extend(name.as_bytes());
        bytes.extend((content.len() as u64).to_le_bytes());
        bytes.extend(content);
    }
    if let Some(password) = password.filter(|p| !p.is_empty()) {
        bytes = encrypt_store(&bytes, password.as_bytes())
            .ok_or_else(|| "Chiffrement du profil impossible.".to_owned())?;
    }
    Ok(Packed {
        bytes,
        files,
        missing,
    })
}

/// Déballe un profil : les fichiers vont dans `folder`, les données reviennent
/// avec des chemins qui pointent vers eux.
pub(crate) fn unpack(
    bytes: &[u8],
    password: Option<&str>,
    folder: &Path,
) -> Result<(Data, usize), UnpackError> {
    let plain;
    let bytes = if is_encrypted(bytes) {
        let password = password
            .filter(|p| !p.is_empty())
            .ok_or(UnpackError::Password)?;
        plain = decrypt_store(bytes, password.as_bytes()).ok_or(UnpackError::Password)?;
        &plain[..]
    } else {
        bytes
    };
    let invalid = || UnpackError::Invalid("Ce fichier n’est pas un profil Classe Facile.".into());
    let mut reader = Reader {
        bytes: bytes.strip_prefix(MAGIC).ok_or_else(invalid)?,
    };
    let count = reader.u32().ok_or_else(invalid)?;
    let mut json = None;
    let mut written: HashMap<String, PathBuf> = HashMap::new();
    for _ in 0..count {
        let name_len = reader.u32().ok_or_else(invalid)? as usize;
        let name = String::from_utf8(reader.take(name_len).ok_or_else(invalid)?.to_vec())
            .map_err(|_| invalid())?;
        let len = usize::try_from(reader.u64().ok_or_else(invalid)?).map_err(|_| invalid())?;
        let content = reader.take(len).ok_or_else(invalid)?;
        if name == DATA_ENTRY {
            json = Some(content);
            continue;
        }
        // Seul le nom du fichier compte : rien ne peut sortir du dossier.
        let Some(file_name) = Path::new(&name).file_name() else {
            continue;
        };
        let target = folder.join(file_name);
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&target, content))
            .map_err(|e| UnpackError::Invalid(format!("Écriture impossible : {e}")))?;
        written.insert(name, target);
    }
    let json = json.ok_or_else(invalid)?;
    let mut value: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| UnpackError::Invalid(e.to_string()))?;
    walk_strings(&mut value, &mut |text| {
        if let Some(name) = text.strip_prefix(REFERENCE)
            && let Some(path) = written.get(name)
        {
            *text = path.to_string_lossy().into_owned();
        }
    });
    let mut data: Data =
        serde_json::from_value(value).map_err(|e| UnpackError::Invalid(e.to_string()))?;
    crate::storage::check_version(&data).map_err(UnpackError::Invalid)?;
    crate::model::migrate_data(&mut data);
    // Le dossier de sauvegarde désigne un emplacement de l'ancien ordinateur.
    data.backup_folder = None;
    data.roster_folder = None;
    Ok((data, written.len()))
}

/// Dossier où ranger les fichiers d'un profil importé.
pub(crate) fn import_folder() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile"))
        .unwrap_or_else(|| PathBuf::from("classe-facile"))
        .join(format!("profil-importe-{stamp}"))
}

fn looks_like_path(text: &str) -> bool {
    // Un chemin de Linux ou de Mac reste un chemin, même lu sous Windows.
    text.len() < 4096
        && !text.contains('\n')
        && (Path::new(text).is_absolute() || text.starts_with('/'))
}

fn walk_strings(value: &mut serde_json::Value, visit: &mut impl FnMut(&mut String)) {
    match value {
        serde_json::Value::String(text) => visit(text),
        serde_json::Value::Array(items) => {
            for item in items {
                walk_strings(item, visit);
            }
        }
        serde_json::Value::Object(map) => {
            for (_, item) in map.iter_mut() {
                walk_strings(item, visit);
            }
        }
        _ => {}
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.bytes.len() < n {
            return None;
        }
        let (head, tail) = self.bytes.split_at(n);
        self.bytes = tail;
        Some(head)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cf-profil-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample(dir: &Path) -> Data {
        let photo = dir.join("photo.jpg");
        fs::write(&photo, b"jpeg").unwrap();
        let music = dir.join("banque.mp3");
        fs::write(&music, b"mp3").unwrap();
        let mut data = Data {
            bank_music: Some(music.to_string_lossy().into_owned()),
            ..Default::default()
        };
        let mut class = crate::model::Classroom {
            name: "5e B".into(),
            ..Default::default()
        };
        for (id, last) in [(1, "MARTIN"), (2, "BERNARD")] {
            class.students.push(crate::model::Student {
                id,
                last: last.into(),
                first: "Léa".into(),
                photo: Some(photo.to_string_lossy().into_owned()),
                ..Default::default()
            });
        }
        data.classes.push(class);
        data
    }

    #[test]
    fn un_profil_change_de_machine_avec_ses_fichiers() {
        let dir = scratch("aller");
        let data = sample(&dir);
        let packed = pack(&data, None).unwrap();
        assert_eq!(
            packed.files, 2,
            "la photo partagée n’est copiée qu’une fois"
        );
        assert!(packed.missing.is_empty());
        // L'ancienne machine disparaît : seuls les fichiers du profil restent.
        fs::remove_dir_all(&dir).unwrap();

        let arrival = scratch("retour").join("profil");
        let (back, files) = unpack(&packed.bytes, None, &arrival).unwrap();
        assert_eq!(files, 2);
        assert_eq!(back.classes[0].students.len(), 2);
        let photo = back.classes[0].students[1].photo.clone().unwrap();
        assert!(photo.starts_with(arrival.to_string_lossy().as_ref()));
        assert_eq!(fs::read(&photo).unwrap(), b"jpeg");
        assert_eq!(fs::read(back.bank_music.as_ref().unwrap()).unwrap(), b"mp3");
    }

    #[test]
    fn mot_de_passe_exige_et_verifie() {
        let dir = scratch("secret");
        let packed = pack(&sample(&dir), Some("correct horse")).unwrap();
        assert!(is_encrypted(&packed.bytes));
        let out = dir.join("out");
        assert_eq!(
            unpack(&packed.bytes, None, &out).err(),
            Some(UnpackError::Password)
        );
        assert_eq!(
            unpack(&packed.bytes, Some("faux"), &out).err(),
            Some(UnpackError::Password)
        );
        assert!(unpack(&packed.bytes, Some("correct horse"), &out).is_ok());
    }

    #[test]
    fn fichiers_absents_signales_et_texte_intact() {
        let dir = scratch("absent");
        let mut data = sample(&dir);
        data.classes[0].students[0].photo = Some("/nulle/part/photo.jpg".into());
        data.classes[0].students[0].comment = "1/2 + 1/2 = 1".into();
        let packed = pack(&data, None).unwrap();
        assert_eq!(packed.missing, vec!["/nulle/part/photo.jpg".to_owned()]);
        let (back, _) = unpack(&packed.bytes, None, &dir.join("out")).unwrap();
        assert_eq!(back.classes[0].students[0].comment, "1/2 + 1/2 = 1");
        assert_eq!(
            back.classes[0].students[0].photo.as_deref(),
            Some("/nulle/part/photo.jpg")
        );
    }

    #[test]
    fn profil_d_une_version_plus_recente_refuse() {
        let dir = scratch("recent");
        let mut data = sample(&dir);
        data.backup_folder = Some(dir.to_string_lossy().into_owned());
        let packed = pack(&data, None).unwrap();
        assert!(
            packed.missing.is_empty(),
            "un dossier n’est pas un fichier manquant"
        );
        let (back, _) = unpack(&packed.bytes, None, &dir.join("a")).unwrap();
        assert_eq!(back.backup_folder, None);

        data.version = "99.0.0".into();
        let packed = pack(&data, None).unwrap();
        match unpack(&packed.bytes, None, &dir.join("b")) {
            Err(UnpackError::Invalid(reason)) => assert!(reason.contains("99.0.0")),
            _ => panic!("un profil plus récent doit être refusé"),
        }
    }

    #[test]
    fn fichier_etranger_refuse() {
        let dir = scratch("etranger");
        assert!(matches!(
            unpack(b"PK\x03\x04 pas un profil", None, &dir),
            Err(UnpackError::Invalid(_))
        ));
        let mut truncated = pack(&sample(&dir), None).unwrap().bytes;
        truncated.truncate(truncated.len() - 2);
        assert!(matches!(
            unpack(&truncated, None, &dir.join("out")),
            Err(UnpackError::Invalid(_))
        ));
    }

    /// Emballe un vrai fichier de données (essai manuel) :
    /// CF_PROFILE_JSON=… CF_PROFILE_OUT=… CF_PROFILE_PASSWORD=… cargo test profil_reel -- --ignored
    #[test]
    #[ignore]
    fn profil_reel() {
        let input = std::env::var("CF_PROFILE_JSON").unwrap();
        let output = std::env::var("CF_PROFILE_OUT").unwrap();
        let password = std::env::var("CF_PROFILE_PASSWORD").ok();
        let data: Data = serde_json::from_slice(&fs::read(input).unwrap()).unwrap();
        let packed = pack(&data, password.as_deref()).unwrap();
        println!(
            "{} fichiers, {} absents",
            packed.files,
            packed.missing.len()
        );
        fs::write(output, packed.bytes).unwrap();
    }
}

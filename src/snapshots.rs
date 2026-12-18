//! Sauvegardes quotidiennes.
//!
//! - Chaque jour, juste avant la première modification, le fichier de données
//!   (chiffré ou non, tel quel) est copié dans `sauvegardes/AAAA-MM-JJ.json`
//!   (ou `.secure`). Les 30 derniers jours sont gardés : une erreur remarquée
//!   le lendemain se répare en revenant à la veille.
//! - Si un dossier est choisi (clé USB, dossier synchronisé), un profil
//!   complet `.classefacile` (avec photos et PDF) y est déposé une fois par
//!   jour ; les 7 derniers sont gardés.

use crate::model::Data;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const KEEP_DAYS: usize = 30;
pub(crate) const KEEP_EXTERNAL: usize = 7;
const EXTERNAL_PREFIX: &str = "classe-facile-";

pub(crate) struct Snapshot {
    /// AAAA-MM-JJ
    pub(crate) date: String,
    pub(crate) path: PathBuf,
    pub(crate) bytes: u64,
}

pub(crate) fn snapshot_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/sauvegardes"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/sauvegardes"))
}

/// Copie `source` comme sauvegarde du jour si elle n'existe pas encore.
/// Rend `true` si une copie a été faite.
pub(crate) fn take_daily(dir: &Path, source: &Path, today: &str) -> Result<bool, String> {
    if !source.is_file() || !is_date(today) {
        return Ok(false);
    }
    let extension = source
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_else(|| "json".into());
    let target = dir.join(format!("{today}.{extension}"));
    if list(dir).iter().any(|s| s.date == today) {
        return Ok(false);
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let bytes = fs::read(source).map_err(|e| e.to_string())?;
    write_durably(&target, &bytes)?;
    for old in list(dir).into_iter().skip(KEEP_DAYS) {
        let _ = fs::remove_file(old.path);
    }
    Ok(true)
}

/// Les sauvegardes, de la plus récente à la plus ancienne.
pub(crate) fn list(dir: &Path) -> Vec<Snapshot> {
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut found: Vec<Snapshot> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            let extension = path.extension()?.to_string_lossy();
            (is_date(&stem) && (extension == "json" || extension == "secure")).then(|| Snapshot {
                date: stem,
                bytes: entry.metadata().map(|m| m.len()).unwrap_or(0),
                path,
            })
        })
        .collect();
    found.sort_by(|a, b| b.date.cmp(&a.date));
    found
}

/// Dépose le profil complet du jour dans `folder`, s'il n'y est pas encore.
pub(crate) fn export_daily(
    folder: &Path,
    data: &Data,
    today: &str,
    password: Option<&str>,
) -> Result<bool, String> {
    if !folder.is_dir() {
        return Err(format!(
            "le dossier {} est introuvable (clé USB débranchée ?)",
            folder.display()
        ));
    }
    let target = folder.join(format!(
        "{EXTERNAL_PREFIX}{today}.{}",
        crate::profile::EXTENSION
    ));
    if target.exists() {
        return Ok(false);
    }
    export_now(folder, data, today, password).map(|_| true)
}

/// Dépose le profil complet maintenant (remplace celui du jour s'il existe).
pub(crate) fn export_now(
    folder: &Path,
    data: &Data,
    today: &str,
    password: Option<&str>,
) -> Result<PathBuf, String> {
    let target = folder.join(format!(
        "{EXTERNAL_PREFIX}{today}.{}",
        crate::profile::EXTENSION
    ));
    let packed = crate::profile::pack(data, password)?;
    write_durably(&target, &packed.bytes)?;
    let mut olds: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().is_some_and(|n| {
                n.to_string_lossy()
                    .strip_prefix(EXTERNAL_PREFIX)
                    .and_then(|rest| rest.strip_suffix(crate::profile::EXTENSION))
                    .and_then(|rest| rest.strip_suffix('.'))
                    .is_some_and(is_date)
            })
        })
        .collect();
    olds.sort();
    olds.reverse();
    for old in olds.into_iter().skip(KEEP_EXTERNAL) {
        let _ = fs::remove_file(old);
    }
    Ok(target)
}

/// Écrit via un fichier temporaire forcé sur le disque, puis le renomme :
/// une coupure de courant laisse l'ancien fichier ou le nouveau, jamais un
/// fichier vide.
pub(crate) fn write_durably(target: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let temp = target.with_extension("tmp");
    let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(&temp, target).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    if let Some(parent) = target.parent()
        && let Ok(dir) = fs::File::open(parent)
    {
        let _ = dir.sync_all();
    }
    Ok(())
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// « 17 décembre 2026 »
pub(crate) fn label(date: &str) -> String {
    const MONTHS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let parts: Vec<u32> = date.split('-').filter_map(|p| p.parse().ok()).collect();
    match parts[..] {
        [y, m, d] if (1..=12).contains(&m) => {
            let day = if d == 1 {
                "1er".to_owned()
            } else {
                d.to_string()
            };
            format!("{day} {} {y}", MONTHS[m as usize - 1])
        }
        _ => date.to_owned(),
    }
}

/// Compare deux numéros de version « 1.27.0 » : `true` si `file` est plus
/// récent que `running`.
pub(crate) fn is_newer(file: &str, running: &str) -> bool {
    fn parse(v: &str) -> Option<(u32, u32, u32)> {
        let mut parts = v.trim().split('.').map(|p| p.parse::<u32>().ok());
        Some((parts.next()??, parts.next()??, parts.next()??))
    }
    match (parse(file), parse(running)) {
        (Some(f), Some(r)) => f > r,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cf-sauv-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn une_sauvegarde_par_jour_trente_jours_gardes() {
        let dir = scratch("jour");
        let source = dir.join(".classe-facile.json");
        let saves = dir.join("sauvegardes");
        fs::write(&source, b"matin").unwrap();
        assert!(take_daily(&saves, &source, "2026-12-17").unwrap());
        // Les modifications suivantes du même jour ne touchent pas la copie
        // du matin : c'est l'état d'avant la journée qui est gardé.
        fs::write(&source, b"midi").unwrap();
        assert!(!take_daily(&saves, &source, "2026-12-17").unwrap());
        assert_eq!(fs::read(saves.join("2026-12-17.json")).unwrap(), b"matin");

        for day in 1..=40 {
            let date = format!("2027-01-{day:02}");
            let date = if day > 31 {
                format!("2027-02-{:02}", day - 31)
            } else {
                date
            };
            take_daily(&saves, &source, &date).unwrap();
        }
        let kept = list(&saves);
        assert_eq!(kept.len(), KEEP_DAYS);
        assert_eq!(kept[0].date, "2027-02-09");
        assert_eq!(kept.last().unwrap().date, "2027-01-11");
    }

    #[test]
    fn fichier_chiffre_garde_son_extension() {
        let dir = scratch("chiffre");
        let source = dir.join(".classe-facile.secure");
        fs::write(&source, b"CFENC1....").unwrap();
        take_daily(&dir.join("s"), &source, "2026-12-17").unwrap();
        assert!(dir.join("s/2026-12-17.secure").is_file());
        assert_eq!(list(&dir.join("s"))[0].date, "2026-12-17");
    }

    #[test]
    fn profil_externe_quotidien_sept_gardes() {
        let dir = scratch("externe");
        let data = Data::default();
        assert!(export_daily(&dir, &data, "2026-12-01", None).unwrap());
        assert!(!export_daily(&dir, &data, "2026-12-01", None).unwrap());
        for day in 2..=12 {
            export_daily(&dir, &data, &format!("2026-12-{day:02}"), None).unwrap();
        }
        fs::write(dir.join("autre.txt"), b"x").unwrap();
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), KEEP_EXTERNAL + 1, "{names:?}");
        assert_eq!(names[0], "autre.txt");
        assert_eq!(names[1], "classe-facile-2026-12-06.classefacile");
        assert!(export_daily(&dir.join("absent"), &data, "2026-12-13", None).is_err());
    }

    #[test]
    fn versions_et_dates() {
        assert!(is_newer("1.28.0", "1.27.0"));
        assert!(is_newer("2.0.0", "1.99.9"));
        assert!(!is_newer("1.27.0", "1.27.0"));
        assert!(!is_newer("1.9.0", "1.27.0"));
        assert!(!is_newer("", "1.27.0"));
        assert_eq!(label("2026-12-01"), "1er décembre 2026");
        assert_eq!(label("2027-03-17"), "17 mars 2027");
    }
}

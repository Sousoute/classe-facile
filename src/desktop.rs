//! Intégration au bureau quand l'application tourne depuis une AppImage.
//!
//! Une AppImage n'est pas « installée » : GNOME (et donc le Dash de Zorin) ne connaît
//! pas d'entrée de menu pour elle, et refuse de l'épingler. De plus, GNOME écarte un
//! lanceur dont le fichier a disparu : supprimer l'ancienne AppImage faisait perdre
//! l'icône et l'épingle. Au démarrage, l'application se copie donc à un emplacement
//! fixe, et le lanceur `classe-facile.desktop` pointe toujours vers cette copie. Lancer
//! une version plus récente remplace la copie ; une plus ancienne n'y touche pas.
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const APP_ID: &str = "classe-facile";

const ICONS: [(u32, &[u8]); 6] = [
    (32, include_bytes!("../assets/icon/classe-facile-32.png")),
    (48, include_bytes!("../assets/icon/classe-facile-48.png")),
    (64, include_bytes!("../assets/icon/classe-facile-64.png")),
    (128, include_bytes!("../assets/icon/classe-facile-128.png")),
    (256, include_bytes!("../assets/icon/classe-facile-256.png")),
    (512, include_bytes!("../assets/icon/classe-facile-512.png")),
];

pub(crate) fn icon_png(size: u32) -> &'static [u8] {
    ICONS
        .iter()
        .find(|(s, _)| *s == size)
        .map(|(_, bytes)| *bytes)
        .unwrap_or(ICONS[4].1)
}

/// Icône de la fenêtre (barre des tâches, Alt+Tab).
pub(crate) fn window_icon() -> Option<eframe::egui::IconData> {
    let image = image::load_from_memory(icon_png(256)).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

/// Ouvre un fichier avec l'application par défaut (navigateur, lecteur…).
pub(crate) fn open_with_system(path: impl AsRef<Path>) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener)
        .arg(path.as_ref())
        .spawn();
}

/// Guillemets selon la spécification freedesktop pour la clé `Exec`.
fn quote_exec(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut quoted = String::from("\"");
    for c in raw.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        if c == '%' {
            quoted.push('%');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted
}

fn launcher(appimage: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Classe Facile\n\
         Comment=Carnet de notes, plan de classe, roulette et rallye lecture\n\
         Exec={}\n\
         Icon={APP_ID}\n\
         Terminal=false\n\
         Categories=Education;\n\
         StartupWMClass={APP_ID}\n\
         X-AppImage-Integrate=false\n",
        quote_exec(appimage)
    )
}

/// Écrit le fichier seulement s'il a changé (évite de réveiller GNOME à chaque lancement).
fn write_if_changed(path: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    if fs::read(path).ok().as_deref() == Some(bytes) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    Ok(true)
}

fn integrate_into(data_home: &Path, appimage: &Path) -> std::io::Result<bool> {
    let mut changed = false;
    for (size, bytes) in ICONS {
        let path = data_home
            .join("icons/hicolor")
            .join(format!("{size}x{size}"))
            .join("apps")
            .join(format!("{APP_ID}.png"));
        changed |= write_if_changed(&path, bytes)?;
    }
    let desktop = data_home
        .join("applications")
        .join(format!("{APP_ID}.desktop"));
    changed |= write_if_changed(&desktop, launcher(appimage).as_bytes())?;
    Ok(changed)
}

fn parse_version(text: &str) -> Vec<u32> {
    text.trim()
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// Copie l'AppImage lancée dans `folder` si elle est plus récente que celle qui s'y
/// trouve. Rend le chemin de la copie, que le lanceur doit viser, et vrai si une
/// version plus récente vient d'y être mise.
fn install_into(folder: &Path, source: &Path, version: &str) -> std::io::Result<(PathBuf, bool)> {
    let mut newer = false;
    let installed = folder.join("Classe-Facile.AppImage");
    let version_file = folder.join("version.txt");
    let started_from_copy = match (source.canonicalize(), installed.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !started_from_copy {
        let same_size = fs::metadata(&installed)
            .and_then(|copy| Ok(copy.len() == fs::metadata(source)?.len()))
            .unwrap_or(false);
        if installed.is_file() {
            let known = fs::read_to_string(&version_file).unwrap_or_default();
            let (known, new) = (parse_version(&known), parse_version(version));
            if known > new || (known == new && same_size) {
                return Ok((installed, false));
            }
            newer = new > known;
        }
        fs::create_dir_all(folder)?;
        // Copie à côté puis renommage : jamais d'application à moitié écrite, et une
        // version ouverte garde l'ancien fichier.
        let partial = folder.join("Classe-Facile.AppImage.copie");
        let copied = fs::copy(source, &partial)
            .and_then(|_| make_executable(&partial))
            .and_then(|()| {
                // Windows ne force sur le disque qu'un fichier ouvert en écriture.
                fs::OpenOptions::new()
                    .write(true)
                    .open(&partial)?
                    .sync_all()
            })
            .and_then(|()| fs::rename(&partial, &installed));
        if let Err(error) = copied {
            let _ = fs::remove_file(&partial);
            return Err(error);
        }
    }
    write_if_changed(&version_file, version.as_bytes())?;
    Ok((installed, newer))
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// À appeler au démarrage. Ne fait rien hors AppImage (`cargo run`, paquet installé).
/// Vrai si une version plus récente que la précédente vient d'être installée.
pub(crate) fn integrate() -> bool {
    let Some(appimage) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return false;
    };
    let Some(dirs) = directories::BaseDirs::new() else {
        return false;
    };
    let folder = dirs.data_dir().join(APP_ID).join("app");
    // Copie impossible (disque plein…) : le lanceur vise le fichier ouvert, comme avant.
    let (target, newer) =
        install_into(&folder, &appimage, env!("CARGO_PKG_VERSION")).unwrap_or((appimage, false));
    if let Ok(true) = integrate_into(dirs.data_dir(), &target) {
        // Facultatif : accélère la prise en compte par certains bureaux.
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dirs.data_dir().join("applications"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
    newer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_points_to_the_appimage_and_matches_the_window() {
        let text = launcher(Path::new(
            "/home/prof/Téléchargements/Classe Facile.AppImage",
        ));
        assert!(text.contains("Exec=\"/home/prof/Téléchargements/Classe Facile.AppImage\"\n"));
        assert!(text.contains("StartupWMClass=classe-facile\n"));
        assert!(text.contains("Icon=classe-facile\n"));
    }

    #[test]
    fn exec_special_characters_are_escaped() {
        assert_eq!(quote_exec(Path::new("/a/b$c%d")), "\"/a/b\\$c%%d\"");
    }

    #[test]
    fn integration_writes_launcher_and_icons_once() {
        let dir = std::env::temp_dir().join(format!("cf-desktop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let app = Path::new("/opt/Classe-Facile.AppImage");
        assert!(integrate_into(&dir, app).unwrap());
        assert!(dir.join("applications/classe-facile.desktop").is_file());
        assert!(
            dir.join("icons/hicolor/256x256/apps/classe-facile.png")
                .is_file()
        );
        assert!(!integrate_into(&dir, app).unwrap(), "rien à réécrire");
        assert!(integrate_into(&dir, Path::new("/ailleurs/Classe.AppImage")).unwrap());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn la_copie_suit_les_mises_a_jour_sans_changer_de_chemin() {
        let dir = std::env::temp_dir().join(format!("cf-copie-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let folder = dir.join("app");
        let file = |name: &str, content: &str| {
            let path = dir.join(name);
            fs::write(&path, content).unwrap();
            path
        };
        let v9 = file("neuf.AppImage", "neuf");
        let v10 = file("dix(1).AppImage", "dix !");
        let copy = install_into(&folder, &v9, "1.9.0").unwrap().0;
        assert_eq!(fs::read_to_string(&copy).unwrap(), "neuf");
        assert_eq!(
            install_into(&folder, &v10, "1.10.0").unwrap(),
            (copy.clone(), true)
        );
        assert_eq!(fs::read_to_string(&copy).unwrap(), "dix !");
        // Une version plus ancienne ne remplace pas la copie.
        assert_eq!(
            install_into(&folder, &v9, "1.9.0").unwrap(),
            (copy.clone(), false)
        );
        assert_eq!(fs::read_to_string(&copy).unwrap(), "dix !");
        // Fichiers téléchargés supprimés : la copie se lance seule et reste en place.
        fs::remove_file(&v9).unwrap();
        fs::remove_file(&v10).unwrap();
        assert_eq!(
            install_into(&folder, &copy, "1.10.0").unwrap(),
            (copy.clone(), false)
        );
        assert_eq!(fs::read_to_string(&copy).unwrap(), "dix !");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&copy).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
        }
        assert!(install_into(&folder, &dir.join("absent"), "2.0.0").is_err());
        assert!(copy.is_file());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn window_icon_decodes() {
        let icon = window_icon().unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}

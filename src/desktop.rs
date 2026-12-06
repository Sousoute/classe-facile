//! Intégration au bureau quand l'application tourne depuis une AppImage.
//!
//! Une AppImage n'est pas « installée » : GNOME (et donc le Dash de Zorin) ne connaît
//! pas d'entrée de menu pour elle, et refuse de l'épingler. Au démarrage, on dépose
//! donc dans le dossier de l'utilisateur un lanceur `classe-facile.desktop` qui pointe
//! vers l'AppImage, avec son icône. Si l'AppImage est déplacée, le lanceur est mis à
//! jour au lancement suivant.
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

/// À appeler au démarrage. Ne fait rien hors AppImage (`cargo run`, paquet installé).
pub(crate) fn integrate() {
    let Some(appimage) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return;
    };
    let Some(dirs) = directories::BaseDirs::new() else {
        return;
    };
    if let Ok(true) = integrate_into(dirs.data_dir(), &appimage) {
        // Facultatif : accélère la prise en compte par certains bureaux.
        let _ = std::process::Command::new("update-desktop-database")
            .arg(dirs.data_dir().join("applications"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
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
    fn window_icon_decodes() {
        let icon = window_icon().unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}

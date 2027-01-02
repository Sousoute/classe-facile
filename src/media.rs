//! Médias des QCM : couverture du livre et questions lues par l'enseignant.
//!
//! Les fichiers sont recopiés dans le dossier de données de l'application, pour
//! survivre au déplacement ou à la suppression de l'original. La durée des
//! enregistrements est lue dans l'en-tête du fichier : elle s'ajoute au temps
//! accordé à la question, pour que l'écoute ne soit pas prise sur le temps de
//! réflexion.
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// Formats acceptés : lus par les navigateurs des téléphones et des ordinateurs.
pub(crate) const AUDIO_EXTENSIONS: [&str; 5] = ["mp3", "m4a", "wav", "ogg", "opus"];
/// Extensions proposées dans la fenêtre de choix, en minuscules et en
/// majuscules (les appareils photo écrivent « .JPG »). HEIC et AVIF y sont
/// pour que l'enseignant voie ses fichiers et reçoive une explication.
pub(crate) const IMAGE_EXTENSIONS: [&str; 18] = [
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif", "avif", "PNG", "JPG", "JPEG",
    "WEBP", "GIF", "BMP", "HEIC", "HEIF", "AVIF",
];
/// Côté le plus long d'une photo d'élève recopiée.
const PHOTO_SIZE: u32 = 512;
const MAX_AUDIO_BYTES: u64 = 20 * 1024 * 1024;
/// Côté le plus long de la couverture recopiée : nette sur téléphone, légère sur le réseau.
const COVER_SIZE: u32 = 600;
/// Côté le plus long du fond de l'accueil.
const BACKDROP_SIZE: u32 = 2560;

pub(crate) fn media_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/medias"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/medias"))
}

fn unique_name(prefix: &str, ext: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("{prefix}-{nanos}.{ext}")
}

pub(crate) fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// Formats qu'on sait reconnaître sans savoir les lire : un message clair
/// plutôt que « image illisible ».
fn unsupported(bytes: &[u8]) -> Option<String> {
    let brand = bytes
        .get(4..8)
        .filter(|b| *b == b"ftyp")
        .and(bytes.get(8..12));
    match brand {
        Some(b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"heim" | b"heis") => {
            return Some(
                "photo au format HEIC (iPhone), que l’application ne sait pas lire : \
                 enregistrez-la en JPEG (sur Mac, Aperçu › Fichier › Exporter… › JPEG ; \
                 sur l’iPhone, Réglages › Appareil photo › Formats › « Le plus compatible »)"
                    .into(),
            );
        }
        Some(b"avif" | b"avis") => {
            return Some(
                "image au format AVIF, que l’application ne sait pas lire : \
                 enregistrez-la en JPEG ou en PNG"
                    .into(),
            );
        }
        _ => {}
    }
    if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        return Some("image au format TIFF : enregistrez-la en JPEG ou en PNG".into());
    }
    if bytes.starts_with(b"%PDF") {
        return Some("c’est un PDF, pas une image : faites-en une capture d’écran".into());
    }
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).to_lowercase();
    if start.contains("<svg") {
        return Some("image SVG (dessin vectoriel) : enregistrez-la en PNG".into());
    }
    if start.contains("<html") || start.contains("<!doctype") {
        return Some(
            "c’est une page web enregistrée, pas une image : sur la page, \
             clic droit sur l’image › « Enregistrer l’image sous… »"
                .into(),
        );
    }
    None
}

/// Ouvre une image d'après son contenu, pas d'après son extension : une
/// couverture téléchargée nommée « .jpg » est souvent un WebP ou un PNG. La
/// rotation des photos de téléphone (EXIF) est appliquée.
pub(crate) fn read_image(source: &Path) -> Result<image::DynamicImage, String> {
    let bytes = fs::read(source).map_err(|e| format!("fichier inaccessible ({e})"))?;
    decode_image(&bytes)
}

fn decode_image(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    use image::ImageDecoder;
    if let Some(reason) = unsupported(bytes) {
        return Err(reason);
    }
    let unreadable = || {
        "image endommagée ou d’un format inconnu (formats lus : JPEG, PNG, WebP, GIF, BMP)"
            .to_owned()
    };
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| unreadable())?
        .into_decoder()
        .map_err(|_| unreadable())?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|_| unreadable())?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// Enregistre l'image réduite, en JPEG, dans `folder`.
fn store_jpeg(
    image: image::DynamicImage,
    size: u32,
    folder: &Path,
    prefix: &str,
) -> Result<String, String> {
    let image = image.thumbnail(size, size).to_rgb8();
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let target = folder.join(unique_name(prefix, "jpg"));
    image
        .save_with_format(&target, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

/// Recopie la couverture, réduite à 600 px de haut et enregistrée en JPEG.
pub(crate) fn store_cover(source: &Path) -> Result<String, String> {
    store_jpeg(read_image(source)?, COVER_SIZE, &media_dir(), "couverture")
}

/// Recopie l'image de fond de l'accueil : assez grande pour un grand écran,
/// jamais agrandie, ses parties transparentes remplies de blanc.
pub(crate) fn store_backdrop(source: &Path) -> Result<String, String> {
    store_backdrop_in(source, &media_dir())
}

fn store_backdrop_in(source: &Path, folder: &Path) -> Result<String, String> {
    let mut image = read_image(source)?;
    if image.width().max(image.height()) > BACKDROP_SIZE {
        image = image.thumbnail(BACKDROP_SIZE, BACKDROP_SIZE);
    }
    if image.color().has_alpha() {
        let mut flat = image::RgbaImage::from_pixel(
            image.width(),
            image.height(),
            image::Rgba([255, 255, 255, 255]),
        );
        image::imageops::overlay(&mut flat, &image.to_rgba8(), 0, 0);
        image = flat.into();
    }
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
        .encode_image(&image.to_rgb8())
        .map_err(|e| e.to_string())?;
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let target = folder.join(unique_name("fond", "jpg"));
    fs::write(&target, bytes).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

/// Recopie la photo d'un élève, réduite et enregistrée en JPEG.
pub(crate) fn store_photo(source: &Path) -> Result<String, String> {
    let folder = directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/photos"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/photos"));
    store_jpeg(read_image(source)?, PHOTO_SIZE, &folder, "photo")
}

/// Recopie un enregistrement et renvoie (chemin, durée en secondes si connue).
pub(crate) fn store_audio(source: &Path) -> Result<(String, Option<f32>), String> {
    let ext = extension(source);
    if !AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!(
            "format non pris en charge (formats acceptés : {})",
            AUDIO_EXTENSIONS.join(", ")
        ));
    }
    let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if size > MAX_AUDIO_BYTES {
        return Err("fichier trop lourd (20 Mo au maximum)".into());
    }
    let folder = media_dir();
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let target = folder.join(unique_name("question", &ext));
    fs::copy(source, &target).map_err(|e| e.to_string())?;
    let seconds = audio_seconds(&target);
    Ok((target.to_string_lossy().into_owned(), seconds))
}

/// Formats lus par le lecteur de musique de la banque.
pub(crate) const MUSIC_EXTENSIONS: [&str; 5] = ["mp3", "m4a", "ogg", "wav", "flac"];

/// Recopie la musique de la banque dans le dossier de l'application : elle
/// reste disponible même si l'original est déplacé ou effacé.
pub(crate) fn store_music(source: &Path) -> Result<String, String> {
    let ext = extension(source);
    if !MUSIC_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!(
            "format non pris en charge (formats acceptés : {})",
            MUSIC_EXTENSIONS.join(", ")
        ));
    }
    let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if size > 3 * MAX_AUDIO_BYTES {
        return Err("fichier trop lourd (60 Mo au maximum)".into());
    }
    let folder = media_dir();
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let target = folder.join(unique_name("musique", &ext));
    fs::copy(source, &target).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

/// Taille maximale d'un LSU joint.
/// Un livret scolaire numérisé depuis le CP peut être lourd.
const MAX_PDF_BYTES: u64 = 60 * 1024 * 1024;

/// Recopie le LSU (PDF) d'un élève dans le dossier de l'application, sous
/// `lsu/`, et renvoie le chemin de la copie.
pub(crate) fn store_lsu(source: &Path, student_id: u64) -> Result<String, String> {
    store_lsu_in(source, student_id, &lsu_dir())
}

/// Recopie un bulletin trimestriel (PDF) sous `bulletins/`.
pub(crate) fn store_bulletin(source: &Path, student_id: u64) -> Result<String, String> {
    let folder = directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/bulletins"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/bulletins"));
    store_pdf_in(source, &format!("bulletin-{student_id}"), &folder)
}

/// Recopie une fiche d'évaluations nationales (PDF) sous `evaluations/`.
pub(crate) fn store_national(source: &Path) -> Result<String, String> {
    let folder = directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/evaluations"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/evaluations"));
    store_pdf_in(source, "evaluations", &folder)
}

pub(crate) fn lsu_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join("classe-facile/lsu"))
        .unwrap_or_else(|| PathBuf::from("classe-facile/lsu"))
}

fn store_lsu_in(source: &Path, student_id: u64, folder: &Path) -> Result<String, String> {
    store_pdf_in(source, &format!("lsu-{student_id}"), folder)
}

fn store_pdf_in(source: &Path, prefix: &str, folder: &Path) -> Result<String, String> {
    let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if size > MAX_PDF_BYTES {
        return Err("fichier trop lourd (60 Mo au maximum)".into());
    }
    let mut head = [0u8; 5];
    let read = fs::File::open(source)
        .and_then(|mut file| std::io::Read::read(&mut file, &mut head))
        .map_err(|e| e.to_string())?;
    if read < 5 || &head != b"%PDF-" {
        return Err("ce n’est pas un fichier PDF".into());
    }
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let target = folder.join(unique_name(prefix, "pdf"));
    fs::copy(source, &target).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

pub(crate) fn content_type(path: &Path) -> &'static str {
    match extension(path).as_str() {
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/jpeg",
    }
}

/// Secondes à ajouter au temps de la question (arrondi au-dessus).
pub(crate) fn extra_seconds(seconds: Option<f32>) -> u32 {
    seconds.map_or(0, |s| s.max(0.0).ceil() as u32)
}

pub(crate) fn audio_seconds(path: &Path) -> Option<f32> {
    let bytes = fs::read(path).ok()?;
    let seconds = match extension(path).as_str() {
        "wav" => wav_seconds(&bytes),
        "m4a" => mp4_seconds(&bytes),
        "mp3" => mp3_seconds(&bytes),
        "ogg" | "opus" => ogg_seconds(&bytes),
        _ => None,
    }?;
    (seconds.is_finite() && seconds > 0.0 && seconds < 3600.0).then_some(seconds)
}

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn u32be(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn u64be(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn wav_seconds(b: &[u8]) -> Option<f32> {
    if b.get(0..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12;
    let mut byte_rate = None;
    while at + 8 <= b.len() {
        let id = &b[at..at + 4];
        let size = u32le(b, at + 4)? as usize;
        if id == b"fmt " {
            byte_rate = u32le(b, at + 16);
        } else if id == b"data" {
            let rate = byte_rate.filter(|r| *r > 0)? as f32;
            // Enregistrement interrompu : taille absente ou fausse, on prend la fin du fichier.
            let available = b.len() - (at + 8);
            let size = if size == 0 || size > available {
                available
            } else {
                size
            };
            return Some(size as f32 / rate);
        }
        at += 8 + size + (size & 1);
    }
    None
}

fn mp4_seconds(b: &[u8]) -> Option<f32> {
    let at = find(b, b"mvhd", 0)? + 4;
    let version = *b.get(at)?;
    let (timescale, duration) = if version == 1 {
        (u32be(b, at + 20)?, u64be(b, at + 24)?)
    } else {
        (u32be(b, at + 12)?, u64::from(u32be(b, at + 16)?))
    };
    (timescale > 0).then_some(duration as f32 / timescale as f32)
}

fn mp3_seconds(b: &[u8]) -> Option<f32> {
    let mut start = 0;
    if b.get(0..3)? == b"ID3" {
        let size = b
            .get(6..10)?
            .iter()
            .fold(0usize, |acc, x| (acc << 7) | (*x as usize & 0x7f));
        start = 10 + size;
    }
    // Premier en-tête de trame valide.
    let header = (start..b.len().saturating_sub(4)).find(|&i| {
        b[i] == 0xFF && b[i + 1] & 0xE0 == 0xE0 && (b[i + 1] >> 1) & 3 == 1 // couche III
    })?;
    let version_bits = (b[header + 1] >> 3) & 3; // 3 = MPEG1, 2 = MPEG2, 0 = MPEG2.5
    let mpeg1 = version_bits == 3;
    let bitrate_index = (b[header + 2] >> 4) as usize;
    let rate_index = ((b[header + 2] >> 2) & 3) as usize;
    let mono = (b[header + 3] >> 6) == 3;
    const BITRATES_V1: [u32; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const BITRATES_V2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let rates: [u32; 3] = match version_bits {
        3 => [44100, 48000, 32000],
        2 => [22050, 24000, 16000],
        0 => [11025, 12000, 8000],
        _ => return None,
    };
    let sample_rate = *rates.get(rate_index)? as f32;
    let samples_per_frame = if mpeg1 { 1152.0 } else { 576.0 };
    // En-tête Xing/Info (débit variable) : nombre exact de trames.
    let side_info = match (mpeg1, mono) {
        (true, false) => 32,
        (true, true) => 17,
        (false, false) => 17,
        (false, true) => 9,
    };
    let tag = header + 4 + side_info;
    if matches!(b.get(tag..tag + 4), Some(t) if t == b"Xing" || t == b"Info")
        && u32be(b, tag + 4)? & 1 == 1
    {
        let frames = u32be(b, tag + 8)? as f32;
        return Some(frames * samples_per_frame / sample_rate);
    }
    let kbps = *if mpeg1 { &BITRATES_V1 } else { &BITRATES_V2 }.get(bitrate_index)?;
    (kbps > 0).then(|| (b.len() - header) as f32 * 8.0 / (kbps as f32 * 1000.0))
}

fn ogg_seconds(b: &[u8]) -> Option<f32> {
    let (rate, pre_skip) = if let Some(at) = find(b, b"OpusHead", 0) {
        (48000.0, f32::from(u16le(b, at + 10)?))
    } else {
        let at = find(b, b"\x01vorbis", 0)?;
        (u32le(b, at + 12)? as f32, 0.0)
    };
    let tail = b.len().saturating_sub(65536);
    let mut last = None;
    let mut from = tail;
    while let Some(at) = find(b, b"OggS", from) {
        last = Some(at);
        from = at + 4;
    }
    let granule = i64::from_le_bytes(b.get(last? + 6..last? + 14)?.try_into().ok()?);
    (rate > 0.0 && granule > 0).then_some((granule as f32 - pre_skip) / rate)
}

/// Lit un fichier son pour que l'enseignant vérifie son enregistrement.
pub(crate) fn play(path: &str) {
    let path = path.to_owned();
    std::thread::spawn(move || {
        for player in ["afplay", "pw-play", "paplay", "aplay"] {
            let ok = Command::new(player)
                .arg(&path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                return;
            }
        }
        // MP3, M4A : le lecteur par défaut du bureau.
        crate::desktop::open_with_system(&path);
    });
}

/// Enregistrement au micro en cours (PipeWire, PulseAudio ou ALSA).
pub(crate) struct Recording {
    child: Child,
    pub(crate) path: PathBuf,
}

/// Le micro est utilisable directement dans l'application (Linux).
pub(crate) const CAN_RECORD: bool = cfg!(target_os = "linux");

pub(crate) fn start_recording() -> Result<Recording, String> {
    if !CAN_RECORD {
        return Err("sur Mac, enregistrez la question avec Dictaphone ou QuickTime, puis importez le fichier".into());
    }
    let folder = media_dir();
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join(unique_name("question", "wav"));
    let attempts: [(&str, Vec<&str>); 3] = [
        (
            "pw-record",
            vec!["--rate", "22050", "--channels", "1", "--format", "s16"],
        ),
        (
            "parecord",
            vec!["--rate=22050", "--channels=1", "--file-format=wav"],
        ),
        (
            "arecord",
            vec!["-q", "-f", "S16_LE", "-r", "22050", "-c", "1"],
        ),
    ];
    for (program, args) in attempts {
        if let Ok(mut child) = Command::new(program)
            .args(&args)
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            // Un programme présent mais sans micro s'arrête tout de suite.
            std::thread::sleep(std::time::Duration::from_millis(150));
            if let Ok(None) = child.try_wait() {
                return Ok(Recording { child, path });
            }
        }
    }
    Err("aucun micro ou outil d’enregistrement disponible (pw-record, parecord ou arecord)".into())
}

impl Recording {
    /// Arrête proprement (SIGTERM, que pw-record, parecord et arecord traitent
    /// comme Ctrl+C) pour que l'en-tête du fichier soit complet.
    pub(crate) fn stop(mut self) -> Result<(String, Option<f32>), String> {
        let _ = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                _ if std::time::Instant::now() > deadline => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
                _ => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        let seconds = audio_seconds(&self.path);
        if seconds.is_none_or(|s| s < 0.3) {
            let _ = fs::remove_file(&self.path);
            return Err("enregistrement vide : vérifiez le micro".into());
        }
        Ok((self.path.to_string_lossy().into_owned(), seconds))
    }
}

/// Lit un média pour le portail, avec une taille maximale.
pub(crate) fn read_for_portal(path: &str) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_AUDIO_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_AUDIO_BYTES).then_some(bytes)
}

#[cfg(test)]
mod lsu_tests {
    use super::*;

    #[test]
    fn only_real_pdfs_are_stored_as_lsu() {
        let dir = std::env::temp_dir().join(format!("cf-lsu-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let pdf = dir.join("bilan.pdf");
        fs::write(&pdf, b"%PDF-1.7\n...").unwrap();
        let fake = dir.join("faux.pdf");
        fs::write(&fake, b"<html>").unwrap();
        let store = dir.join("lsu");
        let kept = store_lsu_in(&pdf, 7, &store).unwrap();
        assert!(kept.contains("lsu-7-") && kept.ends_with(".pdf"));
        assert_eq!(fs::read(&kept).unwrap(), b"%PDF-1.7\n...");
        assert!(store_lsu_in(&fake, 7, &store).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(seconds: f32, rate: u32, broken_size: bool) -> Vec<u8> {
        let samples = (seconds * rate as f32) as u32;
        let data = samples * 2;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(if broken_size { 0xFFFF_FFFF } else { data }).to_le_bytes());
        b.resize(b.len() + data as usize, 0);
        b
    }

    #[test]
    fn wav_duration_even_when_the_header_was_not_finished() {
        assert!((wav_seconds(&wav(2.5, 22050, false)).unwrap() - 2.5).abs() < 0.01);
        assert!((wav_seconds(&wav(2.5, 22050, true)).unwrap() - 2.5).abs() < 0.01);
    }

    #[test]
    fn mp4_duration_from_movie_header() {
        let mut b = vec![0u8; 8];
        b.extend_from_slice(b"mvhd");
        b.extend_from_slice(&[0, 0, 0, 0]); // version 0, drapeaux
        b.extend_from_slice(&[0; 8]); // dates
        b.extend_from_slice(&1000u32.to_be_bytes());
        b.extend_from_slice(&7250u32.to_be_bytes());
        assert!((mp4_seconds(&b).unwrap() - 7.25).abs() < 0.001);
    }

    #[test]
    fn mp3_constant_bitrate_estimate() {
        // MPEG1 couche III, 128 kb/s, 44,1 kHz, stéréo ; 3 s ≈ 48 000 octets.
        let mut b = vec![0xFF, 0xFB, 0x90, 0x00];
        b.resize(48_000, 0);
        assert!((mp3_seconds(&b).unwrap() - 3.0).abs() < 0.01);
    }

    #[test]
    fn ogg_opus_duration_from_last_granule() {
        let mut b = b"OggS".to_vec();
        b.resize(28, 0);
        b.extend_from_slice(b"OpusHead");
        b.extend_from_slice(&[1, 1]);
        b.extend_from_slice(&312u16.to_le_bytes());
        b.resize(200, 0);
        b.extend_from_slice(b"OggS");
        b.extend_from_slice(&[0, 4]);
        b.extend_from_slice(&(48000i64 * 4 + 312).to_le_bytes());
        b.resize(260, 0);
        assert!((ogg_seconds(&b).unwrap() - 4.0).abs() < 0.001);
    }

    #[test]
    fn extra_time_is_rounded_up() {
        assert_eq!(extra_seconds(Some(7.2)), 8);
        assert_eq!(extra_seconds(None), 0);
    }

    #[test]
    fn backdrop_keeps_its_size_and_loses_transparency() {
        let dir = std::env::temp_dir().join(format!("cf-fond-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Petite et transparente : ni agrandie, ni noircie.
        let small = dir.join("petite.png");
        image::RgbaImage::new(80, 50).save(&small).unwrap();
        let stored = read_image(Path::new(&store_backdrop_in(&small, &dir).unwrap())).unwrap();
        assert_eq!((stored.width(), stored.height()), (80, 50));
        assert!(
            stored
                .to_rgb8()
                .get_pixel(40, 25)
                .0
                .iter()
                .all(|v| *v > 250)
        );
        // Très grande : réduite, mêmes proportions.
        let large = dir.join("grande.png");
        image::RgbImage::new(4000, 1000).save(&large).unwrap();
        let stored = read_image(Path::new(&store_backdrop_in(&large, &dir).unwrap())).unwrap();
        assert_eq!((stored.width(), stored.height()), (2560, 640));
        // Autre chose qu'une image : une explication, et rien d'écrit.
        let text = dir.join("cours.odt");
        std::fs::write(&text, b"bonjour").unwrap();
        assert!(store_backdrop_in(&text, &dir).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 5);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn images_are_read_by_content_not_by_name() {
        let mut png = Vec::new();
        image::DynamicImage::new_rgb8(30, 40)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut webp = Vec::new();
        image::DynamicImage::new_rgba8(30, 40)
            .write_to(
                &mut std::io::Cursor::new(&mut webp),
                image::ImageFormat::WebP,
            )
            .unwrap();
        // Un PNG ou un WebP nommé « .jpg » : lu quand même.
        let dir = std::env::temp_dir().join(format!("cf-images-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, bytes) in [("png.jpg", &png), ("webp.jpg", &webp)] {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            let image = read_image(&path).unwrap();
            assert_eq!((image.width(), image.height()), (30, 40));
        }
        std::fs::remove_dir_all(&dir).ok();
        // Des formats reconnus mais non lus : une explication, pas « illisible ».
        let heic = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
        assert!(decode_image(heic).unwrap_err().contains("HEIC"));
        let avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1";
        assert!(decode_image(avif).unwrap_err().contains("AVIF"));
        let html = b"<!DOCTYPE html><html><body><img src=x></body></html>";
        assert!(decode_image(html).unwrap_err().contains("page web"));
        assert!(decode_image(b"%PDF-1.7").unwrap_err().contains("PDF"));
        assert!(
            decode_image(b"pas une image")
                .unwrap_err()
                .contains("endommagée")
        );
    }
}

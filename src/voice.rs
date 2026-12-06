//! Voix de synthèse hors ligne (Piper, voix française « siwis », féminine et posée).
//!
//! Sous Linux, le moteur et la voix sont livrés dans l'AppImage (`usr/lib/piper`).
//! Sous macOS, on utilise la synthèse vocale du système (`say`), avec la meilleure
//! voix féminine française installée. Aucun texte ne
//! quitte l'ordinateur. La synthèse se fait dans un fil séparé pour ne jamais figer
//! l'interface, et chaque phrase est gardée en cache : la deuxième fois, elle part
//! instantanément.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;

const VOICE_FILE: &str = "fr_FR-siwis-medium.onnx";
/// Réglages retenus à l'écoute (version « B ») : débit un peu plus lent que la
/// normale, et un peu plus de variation de timbre et de rythme pour une voix moins
/// mécanique.
const LENGTH_SCALE: &str = "1.12";
const NOISE_SCALE: &str = "0.75";
const NOISE_W: &str = "0.9";
/// Silence entre deux phrases : c'est la petite pause après « Bienvenue ».
const SENTENCE_SILENCE: &str = "0.35";

enum Job {
    /// Prépare le fichier son sans le jouer (ex. dès que la roue se met à tourner).
    Prepare(String),
    Say(String),
}

pub(crate) struct Voice {
    jobs: Option<mpsc::Sender<Job>>,
}

enum Engine {
    Piper {
        piper: PathBuf,
        model: PathBuf,
        espeak_data: PathBuf,
        cache: PathBuf,
    },
    /// Synthèse vocale de macOS.
    Say {
        voice: Option<String>,
        cache: PathBuf,
    },
}

fn cache_dir() -> Option<PathBuf> {
    let cache = directories::ProjectDirs::from("fr", "ClasseFacile", "classe-facile")
        .map(|dirs| dirs.cache_dir().join("voix"))
        .unwrap_or_else(|| std::env::temp_dir().join("classe-facile-voix"));
    std::fs::create_dir_all(&cache).ok()?;
    Some(cache)
}

/// Voix macOS préférées, féminines et naturelles. Audrey et Aurélie (France) se
/// téléchargent dans Réglages Système ; Amélie (Québec) est installée d'office.
/// Les voix « Flo », « Sandy »… (France) sont présentes mais très robotiques.
const MAC_VOICES: [&str; 3] = ["Audrey", "Aurélie", "Amélie"];

/// Qualité d'une variante : « Premium » > « Enhanced » (améliorée) > compacte.
fn mac_quality(name: &str) -> u8 {
    if name.contains("Premium") {
        2
    } else if name.contains("Enhanced") || name.contains("améliorée") {
        1
    } else {
        0
    }
}

/// Choisit une voix dans la liste de `say -v '?'` (« Nom   fr_FR   # exemple »).
fn pick_mac_voice(listing: &str) -> Option<String> {
    let voices: Vec<(String, String)> = listing
        .lines()
        .filter_map(|line| {
            let at = line.find(" fr_")?;
            let locale = line[at + 1..].split_whitespace().next()?.to_owned();
            Some((line[..at].trim().to_owned(), locale))
        })
        .collect();
    let base = |name: &str| name.split(" (").next().unwrap_or(name).trim().to_owned();
    MAC_VOICES
        .iter()
        .find_map(|wanted| {
            voices
                .iter()
                .filter(|(name, _)| base(name) == *wanted)
                .max_by_key(|(name, _)| mac_quality(name))
        })
        .or_else(|| voices.iter().find(|(_, locale)| locale == "fr_FR"))
        .or_else(|| voices.first())
        .map(|(name, _)| name.clone())
}

/// Dossiers où chercher le moteur : variable d'environnement (développement),
/// AppImage, puis à côté de l'exécutable.
fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("CLASSE_FACILE_PIPER_DIR") {
        dirs.push(PathBuf::from(dir));
    }
    if let Some(appdir) = std::env::var_os("APPDIR") {
        dirs.push(PathBuf::from(appdir).join("usr/lib/piper"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin) = exe.parent()
    {
        dirs.push(bin.join("../lib/piper"));
        dirs.push(bin.join("piper"));
    }
    dirs
}

fn find_engine() -> Option<Engine> {
    if cfg!(target_os = "macos") {
        let listing = Command::new("say").args(["-v", "?"]).output().ok()?;
        let voice = pick_mac_voice(&String::from_utf8_lossy(&listing.stdout));
        return Some(Engine::Say {
            voice,
            cache: cache_dir()?,
        });
    }
    let dir = candidate_dirs()
        .into_iter()
        .find(|dir| dir.join("piper").is_file() && dir.join("voices").join(VOICE_FILE).is_file())?;
    Some(Engine::Piper {
        piper: dir.join("piper"),
        model: dir.join("voices").join(VOICE_FILE),
        espeak_data: dir.join("espeak-ng-data"),
        cache: cache_dir()?,
    })
}

/// Nom du fichier en cache pour une phrase (même phrase et même voix → même fichier).
fn cache_name(text: &str) -> String {
    let mut hasher = DefaultHasher::new();
    (
        VOICE_FILE,
        LENGTH_SCALE,
        NOISE_SCALE,
        NOISE_W,
        SENTENCE_SILENCE,
        text,
    )
        .hash(&mut hasher);
    format!("{:016x}.wav", hasher.finish())
}

/// Débit de la voix macOS (mots par minute) : posé, un peu sous la normale.
const MAC_RATE: &str = "165";

impl Engine {
    fn synthesize(&self, text: &str) -> Option<PathBuf> {
        match self {
            Engine::Piper {
                piper,
                model,
                espeak_data,
                cache,
            } => synthesize_piper(piper, model, espeak_data, cache, text),
            Engine::Say { voice, cache } => synthesize_say(voice.as_deref(), cache, text),
        }
    }
}

fn synthesize_say(voice: Option<&str>, cache: &Path, text: &str) -> Option<PathBuf> {
    let mut hasher = DefaultHasher::new();
    (voice, MAC_RATE, text).hash(&mut hasher);
    let target = cache.join(format!("mac-{:016x}.aiff", hasher.finish()));
    if target.is_file() {
        return Some(target);
    }
    let partial = target.with_extension("part.aiff");
    let mut command = Command::new("say");
    if let Some(voice) = voice {
        command.args(["-v", voice]);
    }
    let mut child = command
        .args(["-r", MAC_RATE, "-o"])
        .arg(&partial)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child
        .stdin
        .take()?
        .write_all(text.replace('\n', " ").as_bytes())
        .ok()?;
    if !child.wait().ok()?.success() {
        let _ = std::fs::remove_file(&partial);
        return None;
    }
    std::fs::rename(&partial, &target).ok()?;
    Some(target)
}

fn synthesize_piper(
    piper: &Path,
    model: &Path,
    espeak_data: &Path,
    cache: &Path,
    text: &str,
) -> Option<PathBuf> {
    {
        let target = cache.join(cache_name(text));
        if target.is_file() {
            return Some(target);
        }
        let partial = target.with_extension("part.wav");
        let mut child = Command::new(piper)
            .arg("--model")
            .arg(model)
            .arg("--espeak_data")
            .arg(espeak_data)
            .args([
                "--length_scale",
                LENGTH_SCALE,
                "--noise_scale",
                NOISE_SCALE,
                "--noise_w",
                NOISE_W,
                "--sentence_silence",
                SENTENCE_SILENCE,
            ])
            .arg("--output_file")
            .arg(&partial)
            .env("LD_LIBRARY_PATH", piper.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        child
            .stdin
            .take()?
            .write_all(text.replace('\n', " ").as_bytes())
            .ok()?;
        if !child.wait().ok()?.success() {
            let _ = std::fs::remove_file(&partial);
            return None;
        }
        std::fs::rename(&partial, &target).ok()?;
        Some(target)
    }
}

/// Joue un fichier son avec le lecteur du système (macOS, PipeWire, PulseAudio, ALSA).
fn play(file: &Path) {
    for player in ["afplay", "pw-play", "paplay", "aplay"] {
        let status = Command::new(player)
            .arg(file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if status.is_ok_and(|s| s.success()) {
            return;
        }
    }
}

impl Voice {
    pub(crate) fn start() -> Self {
        let Some(engine) = find_engine() else {
            return Self { jobs: None };
        };
        let (sender, receiver) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("voix".into())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {
                    match job {
                        Job::Prepare(text) => {
                            engine.synthesize(&text);
                        }
                        Job::Say(text) => {
                            if let Some(file) = engine.synthesize(&text) {
                                play(&file);
                            }
                        }
                    }
                }
            });
        Self {
            jobs: spawned.ok().map(|_| sender),
        }
    }

    pub(crate) fn available(&self) -> bool {
        self.jobs.is_some()
    }

    pub(crate) fn prepare(&self, text: &str) {
        if let Some(jobs) = &self.jobs
            && !text.trim().is_empty()
        {
            let _ = jobs.send(Job::Prepare(text.trim().to_owned()));
        }
    }

    pub(crate) fn say(&self, text: &str) {
        if let Some(jobs) = &self.jobs
            && !text.trim().is_empty()
        {
            let _ = jobs.send(Job::Say(text.trim().to_owned()));
        }
    }
}

/// Message d'accueil avec une petite pause après la formule de salutation :
/// « Bienvenue, Monsieur Martin. » est dit « Bienvenue. Monsieur Martin. »
pub(crate) fn welcome_with_pause(text: &str) -> String {
    let text = text.trim();
    match text.split_once(',') {
        Some((greeting, rest)) if !greeting.trim().is_empty() && !rest.trim().is_empty() => {
            format!("{}. {}", greeting.trim(), rest.trim())
        }
        _ => text.to_owned(),
    }
}

/// Ce que la voix prononce pour un élève : la prononciation saisie dans sa fiche
/// si elle existe, sinon son prénom.
pub(crate) fn spoken_name(first: &str, spoken: &str) -> String {
    if spoken.trim().is_empty() {
        first.trim().to_owned()
    } else {
        spoken.trim().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pronunciation_overrides_first_name() {
        assert_eq!(spoken_name("Soukaina", ""), "Soukaina");
        assert_eq!(spoken_name("Soukaina", " Soukaïna "), "Soukaïna");
    }

    #[test]
    fn welcome_pauses_after_the_greeting() {
        assert_eq!(
            welcome_with_pause("Bienvenue, Monsieur Martin."),
            "Bienvenue. Monsieur Martin."
        );
        assert_eq!(welcome_with_pause("Bienvenue."), "Bienvenue.");
        assert_eq!(welcome_with_pause("Bonjour,"), "Bonjour,");
    }

    #[test]
    fn best_french_female_voice_is_chosen_on_mac() {
        let listing = "Thomas              fr_FR    # Bonjour, je m’appelle Thomas.\n\
                       Amélie              fr_CA    # Bonjour, je m’appelle Amélie.\n\
                       Audrey (Enhanced)   fr_FR    # Bonjour, je m’appelle Audrey.\n\
                       Samantha            en_US    # Hello, my name is Samantha.\n";
        assert_eq!(
            pick_mac_voice(listing).as_deref(),
            Some("Audrey (Enhanced)")
        );
        // Liste réelle d'un Mac neuf (macOS 14) : Amélie, pas les voix robotiques.
        let basic = "Amélie              fr_CA    # Bonjour! Je m’appelle Amélie.\n\
                     Eddy (French (France)) fr_FR    # Bonjour, je m’appelle Eddy.\n\
                     Flo (French (France)) fr_FR    # Bonjour, je m’appelle Flo.\n\
                     Thomas              fr_FR    # Bonjour, je m’appelle Thomas.\n";
        assert_eq!(pick_mac_voice(basic).as_deref(), Some("Amélie"));
        let premium = "Audrey              fr_FR    # Bonjour\n\
                       Audrey (Premium)    fr_FR    # Bonjour\n\
                       Amélie              fr_CA    # Bonjour\n";
        assert_eq!(pick_mac_voice(premium).as_deref(), Some("Audrey (Premium)"));
        assert_eq!(pick_mac_voice("Samantha en_US # Hello\n"), None);
    }

    /// Sur Mac (CI) : la voix du système produit vraiment un fichier son.
    #[cfg(target_os = "macos")]
    #[test]
    fn mac_voice_synthesizes_a_file() {
        let Some(Engine::Say { voice, .. }) = find_engine() else {
            panic!("say introuvable");
        };
        let dir = std::env::temp_dir().join(format!("cf-say-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = synthesize_say(voice.as_deref(), &dir, "Bienvenue. Monsieur Berbra.")
            .expect("synthèse");
        assert!(std::fs::metadata(&file).unwrap().len() > 10_000);
        if let Ok(out) = std::env::var("CLASSE_FACILE_VOICE_SAMPLE") {
            std::fs::copy(&file, out).unwrap();
        }
        eprintln!("voix Mac choisie : {voice:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cache_name_depends_on_the_text_only() {
        assert_eq!(cache_name("Léa"), cache_name("Léa"));
        assert_ne!(cache_name("Léa"), cache_name("Lina"));
    }
}

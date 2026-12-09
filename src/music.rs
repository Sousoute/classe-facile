//! Musique d'ambiance jouée en boucle (onglet Banque).
//!
//! La sortie son n'est ouverte qu'au premier morceau joué : sans musique
//! choisie, l'application ne touche jamais à la carte son.
use rodio::source::{SineWave, Source};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Music {
    stream: Option<OutputStream>,
    sink: Option<Sink>,
    playing: Option<PathBuf>,
    /// Morceau qui n'a pas pu être lu : on ne réessaie pas à chaque image.
    failed: Option<PathBuf>,
}

impl Music {
    /// Joue `path` en boucle ; ne fait rien s'il est déjà en cours.
    /// Renvoie un message la première fois qu'un morceau ne peut pas être lu.
    pub(crate) fn play_loop(&mut self, path: &Path, volume: f32) -> Option<String> {
        if self.playing.as_deref() == Some(path) {
            if let Some(sink) = &self.sink {
                sink.set_volume(volume);
            }
            return None;
        }
        if self.failed.as_deref() == Some(path) {
            return None;
        }
        self.stop();
        match self.start(path, volume) {
            Ok(()) => {
                self.playing = Some(path.to_owned());
                None
            }
            Err(error) => {
                self.failed = Some(path.to_owned());
                Some(error)
            }
        }
    }

    fn start(&mut self, path: &Path, volume: f32) -> Result<(), String> {
        if self.stream.is_none() {
            let mut stream = OutputStreamBuilder::open_default_stream()
                .map_err(|_| "aucune sortie son n’est disponible".to_owned())?;
            stream.log_on_drop(false);
            self.stream = Some(stream);
        }
        let stream = self.stream.as_ref().ok_or("sortie son indisponible")?;
        let source = open_looped(path)?;
        let sink = Sink::connect_new(stream.mixer());
        sink.set_volume(volume);
        sink.append(source);
        self.sink = Some(sink);
        Ok(())
    }

    pub(crate) fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.playing = None;
    }

    /// Petit carillon de fin (trois notes douces), joué par-dessus le reste.
    pub(crate) fn chime(&mut self) {
        if self.stream.is_none() {
            let Ok(mut stream) = OutputStreamBuilder::open_default_stream() else {
                return;
            };
            stream.log_on_drop(false);
            self.stream = Some(stream);
        }
        let Some(stream) = &self.stream else {
            return;
        };
        let sink = Sink::connect_new(stream.mixer());
        for (freq, ms) in [(784.0, 260), (988.0, 260), (1319.0, 700)] {
            let note = SineWave::new(freq)
                .take_duration(Duration::from_millis(ms))
                .fade_in(Duration::from_millis(15))
                .amplify(0.18);
            sink.append(note);
        }
        sink.detach();
    }

    /// Oublie un échec (nouveau fichier choisi) pour pouvoir réessayer.
    pub(crate) fn reset_failure(&mut self) {
        self.failed = None;
    }
}

/// Ouvre le morceau pour une lecture sans fin.
fn open_looped(path: &Path) -> Result<rodio::decoder::LoopedDecoder<BufReader<File>>, String> {
    let file = File::open(path).map_err(|_| "le fichier de musique est introuvable".to_owned())?;
    let len = file.metadata().map(|m| m.len()).unwrap_or_default();
    let mut builder = Decoder::builder()
        .with_data(BufReader::new(file))
        .with_byte_len(len)
        .with_seekable(true);
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        builder = builder.with_hint(&ext.to_lowercase());
    }
    builder
        .build_looped()
        .map_err(|_| "ce fichier de musique ne peut pas être lu".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;

    /// Fichier WAV d'un dixième de seconde, en silence.
    fn tiny_wav(path: &Path) {
        let samples: u32 = 4410;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&44_100u32.to_le_bytes());
        bytes.extend_from_slice(&88_200u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(samples * 2).to_le_bytes());
        bytes.resize(bytes.len() + samples as usize * 2, 0);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn music_loops_forever() {
        let path = std::env::temp_dir().join(format!("cf-musique-{}.wav", std::process::id()));
        tiny_wav(&path);
        let source = open_looped(&path).unwrap();
        assert_eq!(source.sample_rate(), 44_100);
        // Bien plus d'échantillons que le fichier n'en contient : la boucle repart.
        assert_eq!(source.take(20_000).count(), 20_000);
        let _ = std::fs::remove_file(&path);
        assert!(open_looped(Path::new("/nexiste/pas.mp3")).is_err());
    }

    /// Essai manuel : CF_MUSIC=/chemin/morceau.mp3 cargo test real_file -- --ignored
    #[test]
    #[ignore]
    fn real_file() {
        let path = std::env::var("CF_MUSIC").unwrap();
        let source = open_looped(Path::new(&path)).unwrap();
        let rate = source.sample_rate() as usize * source.channels() as usize;
        assert_eq!(source.take(rate * 5).count(), rate * 5);
    }
}

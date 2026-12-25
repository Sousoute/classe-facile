//! Musique du podium, composée pour l'application et calculée note par note :
//! aucun fichier à fournir, aucun droit à demander. Une marche pour cuivres,
//! timbales et caisse claire, qui se répète, et un roulement de tambour.

use std::f32::consts::TAU;
use std::sync::OnceLock;

pub(crate) const RATE: u32 = 44_100;
/// Durée d'une noire.
const BEAT: f32 = 0.5;

/// Mélodie, mesure par mesure : (note MIDI, durée en temps).
const MELODY: [&[(u8, f32)]; 16] = [
    &[(72, 0.75), (72, 0.25), (72, 0.5), (76, 0.5), (79, 2.0)],
    &[(77, 0.75), (76, 0.25), (74, 1.0), (71, 1.0), (74, 1.0)],
    &[(72, 0.75), (72, 0.25), (72, 0.5), (76, 0.5), (81, 2.0)],
    &[(79, 0.75), (77, 0.25), (76, 0.5), (77, 0.5), (72, 2.0)],
    &[(79, 1.0), (76, 0.5), (79, 0.5), (84, 2.0)],
    &[(83, 0.75), (81, 0.25), (79, 1.0), (74, 1.0), (79, 1.0)],
    &[
        (81, 1.0),
        (79, 0.5),
        (77, 0.5),
        (79, 1.0),
        (77, 0.5),
        (74, 0.5),
    ],
    &[(76, 0.75), (74, 0.25), (72, 3.0)],
    &[(81, 1.5), (79, 0.5), (77, 1.0), (81, 1.0)],
    &[(79, 1.5), (77, 0.5), (74, 1.0), (79, 1.0)],
    &[(76, 1.5), (77, 0.5), (79, 1.0), (83, 1.0)],
    &[(84, 3.0), (83, 0.5), (81, 0.5)],
    &[(81, 1.5), (79, 0.5), (77, 1.0), (74, 1.0)],
    &[(83, 1.5), (81, 0.5), (79, 1.0), (83, 1.0)],
    &[(84, 1.0), (79, 1.0), (83, 1.0), (86, 1.0)],
    &[(84, 4.0)],
];

const C: [u8; 3] = [0, 4, 7];
const DM: [u8; 3] = [2, 5, 9];
const EM: [u8; 3] = [4, 7, 11];
const F: [u8; 3] = [5, 9, 0];
const G: [u8; 3] = [7, 11, 2];
const AM: [u8; 3] = [9, 0, 4];

/// Accord de chaque moitié de mesure, fondamentale en tête.
const CHORDS: [[[u8; 3]; 2]; 16] = [
    [C, C],
    [G, G],
    [AM, AM],
    [F, F],
    [C, C],
    [G, G],
    [F, G],
    [C, C],
    [F, F],
    [G, G],
    [EM, EM],
    [AM, AM],
    [DM, DM],
    [G, G],
    [C, G],
    [C, C],
];

fn frequency(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

/// Bruit blanc reproductible.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

struct Track {
    samples: Vec<f32>,
    /// La fin d'un son retombe au début : la boucle n'a pas de couture.
    wrap: bool,
}

impl Track {
    fn new(seconds: f32, wrap: bool) -> Self {
        Self {
            samples: vec![0.0; (seconds * RATE as f32) as usize],
            wrap,
        }
    }

    fn add(&mut self, start: f32, seconds: f32, mut sound: impl FnMut(f32) -> f32) {
        let from = (start * RATE as f32) as usize;
        let len = self.samples.len();
        for i in 0..(seconds * RATE as f32) as usize {
            let at = from + i;
            if at >= len && !self.wrap {
                break;
            }
            self.samples[at % len] += sound(i as f32 / RATE as f32);
        }
    }

    /// Un cuivre : l'attaque ouvre les harmoniques, la note tenue vibre un peu.
    fn brass(&mut self, start: f32, seconds: f32, note: u8, gain: f32, bright: f32) {
        const RELEASE: f32 = 0.09;
        for detune in [-0.04, 0.04] {
            let base = frequency(note as f32 + detune);
            let count = ((9000.0 / base) as usize).min(12);
            self.add(start, seconds + RELEASE, |t| {
                let attack = (t / 0.03).min(1.0);
                let release = ((seconds + RELEASE - t) / RELEASE).clamp(0.0, 1.0);
                let held = 0.72 + 0.28 * (-t * 5.0).exp();
                let vibrato = 0.012 * (t * 2.0).min(1.0) * (TAU * 5.2 * t).sin();
                let phase = TAU * base * t + vibrato * base / 100.0;
                let open = bright * attack * (0.6 + 0.4 * (-t * 6.0).exp());
                // sin(kx) de proche en proche : un seul sinus par échantillon.
                let (sin, cos) = phase.sin_cos();
                let (mut before, mut now) = (0.0, sin);
                let mut value = 0.0;
                let mut level = 1.0;
                for _ in 0..count {
                    value += now * level;
                    level *= open;
                    (before, now) = (now, 2.0 * cos * now - before);
                }
                value * gain * attack * release * held
            });
        }
    }

    fn timpani(&mut self, start: f32, note: u8, gain: f32) {
        let base = frequency(note as f32);
        self.add(start, 1.1, |t| {
            let pitch = TAU * base * (t + 0.01 * (1.0 - (-t * 30.0).exp()));
            ((pitch).sin() + 0.45 * (pitch * 1.5).sin() + 0.2 * (pitch * 1.99).sin())
                * (-t * 4.5).exp()
                * (t / 0.004).min(1.0)
                * ((1.1 - t) / 0.1).min(1.0)
                * gain
        });
    }

    fn snare(&mut self, start: f32, gain: f32, seed: u32) {
        let mut noise = Noise(seed | 1);
        let mut last = 0.0;
        self.add(start, 0.16, |t| {
            let n = noise.next();
            let high = n - last;
            last = n;
            (high * 0.45 * (-t * 32.0).exp() + (TAU * 190.0 * t).sin() * 0.6 * (-t * 45.0).exp())
                * gain
        });
    }

    fn cymbal(&mut self, start: f32, gain: f32) {
        let mut noise = Noise(0x1234_5678);
        let (mut a, mut b) = (0.0, 0.0);
        self.add(start, 2.4, |t| {
            let n = noise.next();
            let high = n - 2.0 * a + b;
            b = a;
            a = n;
            high * 0.25
                * (-t * 2.2).exp()
                * (t / 0.002).min(1.0)
                * ((2.4 - t) / 0.3).min(1.0)
                * gain
        });
    }

    /// Une salle : quatre échos qui se prolongent, sous le son direct.
    fn hall(&mut self, wet: f32) {
        let len = self.samples.len();
        let mut echo = vec![0.0; len];
        for (delay, back) in [(1557, 0.78), (1801, 0.76), (2113, 0.74), (2399, 0.72)] {
            let mut line = vec![0.0f32; delay];
            let mut soft = 0.0;
            // Deux tours en boucle : la queue de la fin résonne sur le début.
            let turns = if self.wrap { 2 } else { 1 };
            for i in 0..len * turns {
                let out = line[i % delay];
                soft = soft * 0.35 + out * 0.65;
                line[i % delay] = self.samples[i % len] + soft * back;
                if i >= len * (turns - 1) {
                    echo[i % len] += out * 0.25;
                }
            }
        }
        for (sample, echo) in self.samples.iter_mut().zip(echo) {
            *sample += echo * wet;
        }
    }

    /// Ramène le plus fort à `peak`, sans saturer.
    fn finish(mut self, peak: f32) -> Vec<f32> {
        let loudest = self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        if loudest > 0.0 {
            for sample in &mut self.samples {
                *sample *= peak / loudest;
            }
        }
        self.samples
    }
}

/// Note de l'accord juste sous la mélodie, pour la deuxième trompette.
fn below(note: u8, chord: [u8; 3]) -> u8 {
    (note - 9..=note - 3)
        .rev()
        .find(|n| chord.contains(&(n % 12)))
        .unwrap_or(note - 12)
}

/// La marche : seize mesures, à jouer en boucle.
pub(crate) fn march() -> Vec<f32> {
    let bar = 4.0 * BEAT;
    let mut track = Track::new(bar * MELODY.len() as f32, true);
    for (m, (notes, chords)) in MELODY.iter().zip(CHORDS).enumerate() {
        let start = m as f32 * bar;
        let mut beat = 0.0;
        for (note, length) in *notes {
            let at = start + beat * BEAT;
            let held = length * BEAT * 0.88;
            let chord = chords[usize::from(beat >= 2.0)];
            track.brass(at, held, *note, 0.20, 0.72);
            track.brass(at, held, below(*note, chord), 0.13, 0.66);
            beat += length;
        }
        for (half, chord) in chords.into_iter().enumerate() {
            let at = start + half as f32 * 2.0 * BEAT;
            for tone in chord {
                let note = 48 + (tone + 12 - 4) % 12 + 4;
                track.brass(at, 1.85 * BEAT, note, 0.075, 0.5);
            }
            // Le trombone et la timbale : fondamentale, puis quinte.
            let root = 36 + (chord[0] + 12 - 4) % 12 + 4;
            track.brass(at, 0.85 * BEAT, root, 0.17, 0.6);
            track.brass(at + BEAT, 0.8 * BEAT, root, 0.12, 0.55);
            track.timpani(at, root, 0.30);
        }
        for (k, (beat, gain)) in [
            (0.0, 0.22),
            (1.0, 0.30),
            (1.5, 0.16),
            (1.75, 0.18),
            (2.0, 0.22),
            (3.0, 0.32),
            (3.25, 0.14),
            (3.5, 0.18),
            (3.75, 0.22),
        ]
        .into_iter()
        .enumerate()
        {
            track.snare(start + beat * BEAT, gain, (m * 16 + k + 7) as u32 * 7919);
        }
    }
    for m in [0, 4, 8, 12] {
        track.cymbal(m as f32 * bar, 0.30);
    }
    track.hall(0.30);
    track.finish(0.85)
}

/// Roulement de tambour de `seconds`, qui enfle, puis un coup de cymbale.
pub(crate) fn drum_roll(seconds: f32) -> Vec<f32> {
    let mut track = Track::new(seconds + 2.6, false);
    let hits = (seconds * 24.0) as usize;
    for k in 0..hits {
        let at = k as f32 / hits as f32;
        let accent = if k % 2 == 0 { 1.0 } else { 0.8 };
        track.snare(
            at * seconds,
            (0.10 + 0.32 * at * at) * accent,
            (k as u32 + 3) * 104_729,
        );
    }
    track.cymbal(seconds, 0.9);
    track.timpani(seconds, 36, 0.9);
    track.hall(0.22);
    track.finish(0.8)
}

/// Durée des roulements : deux places, puis la première, qui se fait attendre.
pub(crate) const SHORT_ROLL: f32 = 2.0;
pub(crate) const LONG_ROLL: f32 = 3.2;

static MARCH: OnceLock<Vec<f32>> = OnceLock::new();
static ROLLS: [OnceLock<Vec<f32>>; 2] = [OnceLock::new(), OnceLock::new()];

/// Calcule les sons à l'avance, sans bloquer l'écran.
pub(crate) fn prepare() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        std::thread::spawn(|| {
            ROLLS[0].get_or_init(|| drum_roll(SHORT_ROLL));
            ROLLS[1].get_or_init(|| drum_roll(LONG_ROLL));
            MARCH.get_or_init(march);
        });
    });
}

/// `None` tant que le calcul n'est pas fini.
pub(crate) fn ready_march() -> Option<&'static [f32]> {
    MARCH.get().map(Vec::as_slice)
}

pub(crate) fn ready_roll(long: bool) -> Option<&'static [f32]> {
    ROLLS[usize::from(long)].get().map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_mesure_a_quatre_temps() {
        for (m, notes) in MELODY.iter().enumerate() {
            let beats: f32 = notes.iter().map(|(_, b)| b).sum();
            assert_eq!(beats, 4.0, "mesure {}", m + 1);
        }
    }

    #[test]
    fn la_marche_ne_sature_pas_et_boucle_sans_couture() {
        let samples = march();
        assert_eq!(samples.len(), 32 * RATE as usize);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 0.851));
        // Du son du début à la fin, seconde par seconde.
        for (i, second) in samples.chunks(RATE as usize).enumerate() {
            let rms = (second.iter().map(|s| s * s).sum::<f32>() / second.len() as f32).sqrt();
            assert!(rms > 0.03, "seconde {i} : {rms}");
        }
        let seam = (samples[0] - samples[samples.len() - 1]).abs();
        assert!(seam < 0.15, "claquement au retour : {seam}");
    }

    #[test]
    fn le_roulement_enfle() {
        let roll = drum_roll(2.0);
        let rms = |from: f32, to: f32| {
            let part = &roll[(from * RATE as f32) as usize..(to * RATE as f32) as usize];
            (part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32).sqrt()
        };
        assert!(rms(1.5, 2.0) > 1.5 * rms(0.0, 0.5));
        assert!(rms(2.0, 2.2) > rms(1.5, 2.0));
    }

    /// Essai manuel : CF_WAV=/dossier cargo test ecrire_les_sons -- --ignored
    #[test]
    #[ignore]
    fn ecrire_les_sons() {
        let folder = std::path::PathBuf::from(std::env::var("CF_WAV").unwrap());
        for (name, samples) in [
            ("marche", march()),
            ("roulement", drum_roll(SHORT_ROLL)),
            ("roulement-long", drum_roll(LONG_ROLL)),
        ] {
            let bytes: Vec<u8> = samples
                .iter()
                .flat_map(|s| ((s * 32767.0) as i16).to_le_bytes())
                .collect();
            std::fs::write(folder.join(format!("{name}.raw")), bytes).unwrap();
        }
    }
}

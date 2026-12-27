//! L'affiche du podium : une page A3 en largeur, à imprimer, dans le décor
//! de la cérémonie : la nuit, les étoiles, les feux d'artifice.

use super::writer::{self, Font, Fonts, PAGE_H, Page, Rgb};
use crate::podium::{self, METALS, STEP_INK, STEP_W, Winner};
use std::f32::consts::TAU;

/// A3 en largeur ; sa hauteur est celle d'un A4 debout.
const WIDTH: f32 = 1190.55;
/// Aucune imprimante ne va jusqu'au bord.
const MARGIN: f32 = 42.0;

const WHITE: Rgb = (1.0, 1.0, 1.0);

pub(crate) struct Poster<'a> {
    /// « Podium de français ».
    pub(crate) title: &'a str,
    pub(crate) class_name: &'a str,
    /// « Trimestre 1, 2026-2027 ».
    pub(crate) period: &'a str,
    pub(crate) school: &'a str,
    pub(crate) winners: &'a [Winner],
    /// Moyennes ou points gagnés écrits sur les marches.
    pub(crate) figures: bool,
}

fn rgb((r, g, b): (u8, u8, u8)) -> Rgb {
    (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// Le ciel de l'écran, jusqu'au bord de la feuille.
fn sky(page: &mut Page) {
    const BANDS: usize = 160;
    let (night, dusk) = (rgb(podium::NIGHT), rgb(podium::DUSK));
    for i in 0..BANDS {
        // Chaque bande descend jusqu'en bas, sous les suivantes : aucun filet
        // blanc entre deux.
        let top = PAGE_H * i as f32 / BANDS as f32;
        let t = (i as f32 / (BANDS - 1) as f32).powi(2);
        page.rect(0.0, top, WIDTH, PAGE_H - top, super::mix(night, dusk, t));
    }
    let star = super::mix(night, rgb(podium::SOFT), 0.6);
    for (x, y, size) in podium::stars() {
        page.disc(WIDTH * x, PAGE_H * y, PAGE_H * size, star);
    }
}

/// Un feu d'artifice au trait : des rayons, une étincelle au bout de chacun.
fn firework(page: &mut Page, cx: f32, cy: f32, r: f32, color: Rgb, seed: u32) {
    let rays = 18;
    for i in 0..rays {
        let a = TAU * (i as f32 + podium::chance(seed) * 0.9) / rays as f32;
        let long = r * if i % 2 == 0 { 1.0 } else { 0.68 };
        let at = |d: f32| (cx + a.cos() * d, cy + a.sin() * d);
        page.line(at(long * 0.34), at(long * 0.86), color, r * 0.022, None);
        let end = at(long);
        page.disc(end.0, end.1, r * 0.028, color);
    }
}

pub(crate) fn poster_pdf(poster: &Poster) -> Vec<u8> {
    let fonts = Fonts::new();
    let mut page = Page::wide(WIDTH);
    let center = WIDTH / 2.0;
    let ink = rgb(STEP_INK);

    let soft = rgb(podium::SOFT);
    sky(&mut page);
    for (x, y, r, spark, seed) in [
        (128.0, 150.0, 92.0, 0, 3),
        (278.0, 190.0, 46.0, 1, 11),
        (WIDTH - 128.0, 158.0, 92.0, 2, 5),
        (WIDTH - 278.0, 214.0, 46.0, 5, 17),
    ] {
        firework(&mut page, x, y, r, rgb(podium::SPARKS[spark]), seed);
    }

    let room = WIDTH - 2.0 * 250.0;
    let size = fonts.fit(poster.title, Font::Display, 54.0, room, 20.0);
    page.text_center(
        &fonts,
        center,
        88.0,
        poster.title,
        Font::Display,
        size,
        WHITE,
    );
    let line = format!("{}, {}", poster.class_name.trim(), poster.period);
    let size = fonts.fit(&line, Font::Regular, 26.0, room, 12.0);
    page.text_center(&fonts, center, 124.0, &line, Font::Regular, size, soft);

    let floor = PAGE_H - MARGIN - 34.0;
    let unit = ((floor - 146.0) / podium::HEIGHT).min((WIDTH - 2.0 * MARGIN) / (3.0 * STEP_W));
    for step in podium::steps(poster.winners) {
        let [face, top, number] = METALS[step.rank as usize - 1];
        let (w, h) = (STEP_W * unit, step.height * unit);
        let left = center + step.x * unit - w / 2.0;
        page.rect(left, floor - h, w, h, rgb(face));
        page.rect(left, floor - h, w, 0.13 * unit, rgb(top));
        page.text_center(
            &fonts,
            left + w / 2.0,
            floor - h + 1.08 * unit,
            &step.rank.to_string(),
            Font::Display,
            1.0 * unit,
            rgb(number),
        );
        // Sur une même marche, le même corps pour tous : le nom le plus long
        // décide.
        let fit = |text: &dyn Fn(&Winner) -> &str, font, size: f32| {
            step.people
                .iter()
                .map(|s| {
                    let name = text(&poster.winners[s.winner]);
                    fonts.fit(name, font, size * unit, s.width * unit, 6.0)
                })
                .fold(f32::MAX, f32::min)
        };
        let first_size = fit(&|w| &w.first, Font::Display, 0.52);
        let last_size = fit(&|w| &w.last, Font::Semi, 0.3);
        for spot in &step.people {
            let winner = &poster.winners[spot.winner];
            let (cx, cy, r) = (
                center + spot.x * unit,
                floor - spot.up * unit,
                spot.radius * unit,
            );
            page.disc(cx, cy, r, rgb(face));
            let inner = r * 0.93;
            let photo = winner
                .photo
                .as_deref()
                .and_then(|path| crate::cards_pdf::photo_jpeg(path, 1200));
            match photo {
                Some((jpeg, side)) => page.round_photo(cx, cy, inner, jpeg, side),
                None => {
                    page.disc(cx, cy, inner, rgb(top));
                    let size = r * 0.8;
                    let text = winner.initials();
                    page.text_center(
                        &fonts,
                        cx,
                        cy + size * 0.36,
                        &text,
                        Font::Display,
                        size,
                        ink,
                    );
                }
            }
            let width = spot.width * unit;
            let base = floor - h;
            let first = &winner.first;
            page.text_center(
                &fonts,
                cx,
                base + 1.66 * unit,
                first,
                Font::Display,
                first_size,
                ink,
            );
            let last = &winner.last;
            page.text_center(
                &fonts,
                cx,
                base + 2.02 * unit,
                last,
                Font::Semi,
                last_size,
                ink,
            );
            if poster.figures {
                let text = winner.figure();
                let size = fonts.fit(&text, Font::Regular, 0.28 * unit, width, 6.0);
                page.text_center(
                    &fonts,
                    cx,
                    base + 2.38 * unit,
                    &text,
                    Font::Regular,
                    size,
                    ink,
                );
            }
        }
    }
    // Le sol, un peu plus large que les marches.
    let half = (1.5 * STEP_W + 0.3) * unit;
    page.rect(center - half, floor, 2.0 * half, 11.0, rgb(podium::FLOOR));
    if !poster.school.trim().is_empty() {
        let school = poster.school.trim();
        page.text_center(
            &fonts,
            center,
            floor + 32.0,
            school,
            Font::Regular,
            14.0,
            soft,
        );
    }
    let title = format!("{} — {line}", poster.title);
    writer::assemble(vec![page], &fonts, &title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn winner(rank: u8, first: &str, last: &str, photo: Option<String>) -> Winner {
        Winner {
            id: rank as u64,
            rank,
            first: first.into(),
            last: last.into(),
            photo,
            photo_hidden: false,
            average: 18.25 - rank as f32,
            before: None,
            marks: 4,
            of: 4,
        }
    }

    fn poster(winners: &[Winner]) -> Vec<u8> {
        poster_pdf(&Poster {
            title: "Podium de français",
            class_name: "6e A",
            period: "Trimestre 1, 2026-2027",
            school: "Collège Jean-Moulin",
            winners,
            figures: true,
        })
    }

    #[test]
    fn une_page_a3_avec_la_photo() {
        let path = std::env::temp_dir().join(format!("cf-podium-{}.jpg", std::process::id()));
        image::RgbImage::from_pixel(40, 60, image::Rgb([200, 120, 90]))
            .save(&path)
            .unwrap();
        let photo = Some(path.to_string_lossy().into_owned());
        let pdf = poster(&[
            winner(1, "Léa", "Martin", photo),
            // Photo disparue du disque : ses initiales, pas d'erreur.
            winner(2, "Tom", "Petit", Some("/nulle/part.jpg".into())),
        ]);
        let _ = std::fs::remove_file(&path);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/MediaBox [0 0 1190.55 841.89]"));
        assert_eq!(
            text.matches("/Subtype /Image /Width 40 /Height 40").count(),
            1
        );
        assert_eq!(text.matches("/Type /Page ").count(), 1);
    }

    /// Essai manuel : CF_PDF=/dossier (avec 1.jpg, 2.jpg, 3.jpg)
    /// cargo test ecrire_affiche -- --ignored
    #[test]
    #[ignore]
    fn ecrire_affiche() {
        let folder = std::path::PathBuf::from(std::env::var("CF_PDF").unwrap());
        let photo = |n: u8| {
            Some(
                folder
                    .join(format!("{n}.jpg"))
                    .to_string_lossy()
                    .into_owned(),
            )
        };
        let three = [
            winner(1, "Inès", "Garnier", photo(1)),
            winner(2, "Marie-Charlotte", "de La Rochefoucauld", photo(2)),
            winner(3, "Noé", "Faure", photo(3)),
        ];
        std::fs::write(folder.join("affiche.pdf"), poster(&three)).unwrap();
        let ties = [
            winner(1, "Inès", "Garnier", photo(1)),
            winner(1, "Marie-Charlotte", "de La Rochefoucauld", photo(2)),
            winner(3, "Noé", "Faure", None),
            winner(3, "Jade", "Durand", photo(3)),
            winner(3, "Sacha", "Blanc", None),
        ];
        let gains = three.clone().map(|w| Winner {
            before: Some(w.average - 4.0 + w.rank as f32),
            ..w
        });
        let progress = poster_pdf(&Poster {
            title: "Podium des progrès",
            class_name: "6e A",
            period: "de Trimestre 1 à Trimestre 2, 2026-2027",
            school: "Collège Jean-Moulin",
            winners: &gains,
            figures: true,
        });
        std::fs::write(folder.join("progres.pdf"), progress).unwrap();
        std::fs::write(folder.join("exaequo.pdf"), poster(&ties)).unwrap();
    }
}

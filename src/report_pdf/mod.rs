//! Bulletin souvenir en PDF (modèle « moderne ») : bandeau de couleur,
//! chiffres clés, matières avec barres et appréciations, graphique araignée,
//! fluence sur l'année et synthèse du conseil de classe.
//!
//! La mise en page coule : un bulletin court tient sur une page ; de longues
//! appréciations font passer la suite sur une deuxième, sans jamais couper
//! une matière ni un bloc.

mod podium;
mod term;
mod writer;

pub(crate) use podium::{Poster, poster_pdf};
pub(crate) use term::{Sheet, terms_pdf};

use crate::bulletin::Bulletin;
use crate::fluency::{END_OF_CM2, END_OF_SIXTH};
use crate::model::format_score;
use writer::{Font, Fonts, PAGE_H, PAGE_W, Page, Rgb};

/// Ce que montre le bulletin souvenir d'un élève.
pub(crate) struct Report {
    /// « Léa Martin ».
    pub(crate) name: String,
    pub(crate) class_name: String,
    /// Nom du collège (Paramètres) ; vide : non affiché.
    pub(crate) school: String,
    /// « 2026-2027 ».
    pub(crate) year: String,
    /// « Trimestre 1 ».
    pub(crate) period: String,
    pub(crate) bulletin: Bulletin,
    /// Fluence de T1 à T3 : mots correctement lus par minute et précision (%).
    /// `None` : module Français éteint, le bulletin n'en parle pas.
    pub(crate) fluency: Option<[Option<(u32, u32)>; 3]>,
    /// 6 pour une 6e, 5 pour une 5e…
    pub(crate) school_year: Option<u8>,
}

/// Bleu du modèle choisi.
pub(crate) const NAVY: Rgb = (31.0 / 255.0, 78.0 / 255.0, 121.0 / 255.0);
const INK: Rgb = (22.0 / 255.0, 32.0 / 255.0, 44.0 / 255.0);
const MUTED: Rgb = (84.0 / 255.0, 95.0 / 255.0, 109.0 / 255.0);
const TRACK: Rgb = (228.0 / 255.0, 233.0 / 255.0, 240.0 / 255.0);
const CARD: Rgb = (244.0 / 255.0, 246.0 / 255.0, 249.0 / 255.0);
const BORDER: Rgb = (214.0 / 255.0, 221.0 / 255.0, 229.0 / 255.0);
const WHITE: Rgb = (1.0, 1.0, 1.0);
const GOAL: Rgb = (180.0 / 255.0, 83.0 / 255.0, 9.0 / 255.0);

const MARGIN: f32 = 40.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;
/// Bas utile d'une page : au-delà, le pied de page.
const BOTTOM: f32 = PAGE_H - 44.0;
const PAD: f32 = 14.0;
const GAP: f32 = 14.0;
const COMMENT_SIZE: f32 = 8.6;
const COMMENT_LINE: f32 = 11.0;
const SUBJECTS_TITLE: f32 = 30.0;
/// Colonne du nom de la matière, de sa moyenne et de sa barre.
const NAME_W: f32 = 132.0;
/// Hauteur minimale d'une matière : nom, barre et moyenne.
const ROW_MIN: f32 = 28.0;
/// Graphique araignée et fluence.
const PROFILE_H: f32 = 200.0;
/// Fin des chiffres clés, sur la première page.
const HEADER_END: f32 = 108.0 + 62.0 + 18.0;

/// Mélange de deux couleurs (`t` = part de `b`).
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

fn score(value: Option<f32>) -> String {
    value.map_or("—".to_owned(), format_score)
}

/// Une phrase pour l'élève et sa famille, qui situe le score et donne un cap.
pub(crate) fn fluency_sentence(runs: &[Option<(u32, u32)>; 3], school_year: Option<u8>) -> String {
    let known: Vec<(usize, u32)> = runs
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.map(|(w, _)| (i, w)))
        .collect();
    let Some(&(last_period, last)) = known.last() else {
        return String::new();
    };
    let mut sentence = if last >= END_OF_SIXTH {
        format!("Objectif de fin de 6e atteint ({END_OF_SIXTH} mots/min) : bravo !")
    } else if school_year == Some(6) && last >= END_OF_CM2 {
        format!("Au niveau de fin de CM2 ; prochain cap : {END_OF_SIXTH} mots/min en fin de 6e.")
    } else {
        format!(
            "Lire à voix haute chaque jour, même quelques minutes, donne de l'aisance. \
             Objectif : {END_OF_SIXTH} mots/min."
        )
    };
    if let Some(&(first_period, first)) = known.first()
        && first_period != last_period
        && last > first
    {
        sentence.push_str(&format!(
            " +{} mots/min depuis le T{}.",
            last - first,
            first_period + 1
        ));
    }
    sentence
}

/// Un chiffre clé : étiquette, valeur, précision, en couleur ou non.
type Tile = (&'static str, String, String, bool);

/// Bandeau de tête : la période, le nom de l'élève, sa classe et son collège.
fn banner(
    page: &mut Page,
    fonts: &Fonts,
    accent: Rgb,
    over: &str,
    name: &str,
    class_name: &str,
    school: &str,
) {
    let soft = mix(accent, WHITE, 0.82);
    page.rect(0.0, 0.0, PAGE_W, 136.0, accent);
    page.text(
        fonts,
        MARGIN,
        38.0,
        &over.to_uppercase(),
        Font::Semi,
        8.5,
        soft,
    );
    let size = fonts.fit(name, Font::Display, 30.0, CONTENT_W, 18.0);
    page.text(fonts, MARGIN, 72.0, name, Font::Display, size, WHITE);
    let mut place = class_name.to_owned();
    if !school.trim().is_empty() {
        place.push_str(" · ");
        place.push_str(school.trim());
    }
    page.text(fonts, MARGIN, 91.0, &place, Font::Regular, 11.0, soft);
}

/// Les chiffres clés, à cheval sur le bandeau.
fn tiles(page: &mut Page, fonts: &Fonts, accent: Rgb, list: &[Tile]) {
    let n = list.len() as f32;
    let tile_w = (CONTENT_W - (n - 1.0) * 9.0) / n;
    let top = 108.0;
    for (i, (label, value, sub, accented)) in list.iter().enumerate() {
        let x = MARGIN + i as f32 * (tile_w + 9.0);
        page.rounded(x, top, tile_w, 62.0, 8.0, WHITE);
        page.rounded_outline(x, top, tile_w, 62.0, 8.0, BORDER, None);
        page.text(
            fonts,
            x + 12.0,
            top + 17.0,
            label,
            Font::Regular,
            8.2,
            MUTED,
        );
        let size = fonts.fit(value, Font::Display, 19.0, tile_w - 24.0, 10.0);
        let color = if *accented { accent } else { INK };
        page.text(
            fonts,
            x + 12.0,
            top + 39.0,
            value,
            Font::Display,
            size,
            color,
        );
        let sub_size = fonts.fit(sub, Font::Regular, 8.2, tile_w - 24.0, 6.5);
        page.text(
            fonts,
            x + 12.0,
            top + 53.0,
            sub,
            Font::Regular,
            sub_size,
            MUTED,
        );
    }
}

/// Numéro de page et signature de l'application, au bas de chaque page.
fn footers(fonts: &Fonts, pages: &mut [Page]) {
    let count = pages.len();
    for (i, page) in pages.iter_mut().enumerate() {
        let baseline = PAGE_H - 24.0;
        if count > 1 {
            let n = format!("{}/{count}", i + 1);
            page.text(fonts, MARGIN, baseline, &n, Font::Regular, 7.5, MUTED);
        }
        let mark = "Édité avec Classe Facile";
        page.text_right(
            fonts,
            PAGE_W - MARGIN,
            baseline,
            mark,
            Font::Regular,
            7.5,
            MUTED,
        );
    }
}

/// Mise en page d'un élève : les pages qu'il occupe.
struct Layout<'a> {
    fonts: &'a Fonts,
    report: &'a Report,
    accent: Rgb,
    pages: Vec<Page>,
    /// Haut de la place libre sur la page courante.
    cursor: f32,
}

impl<'a> Layout<'a> {
    fn page(&mut self) -> &mut Page {
        self.pages.last_mut().expect("au moins une page")
    }

    /// Page suivante, avec un rappel de l'élève en tête.
    fn next_page(&mut self) {
        let mut page = Page::default();
        let r = self.report;
        let line = format!("{} · {} · {}", r.name, r.class_name, r.period);
        page.text(
            self.fonts,
            MARGIN,
            46.0,
            &line,
            Font::Semi,
            10.0,
            self.accent,
        );
        page.line((MARGIN, 56.0), (PAGE_W - MARGIN, 56.0), BORDER, 0.75, None);
        self.pages.push(page);
        self.cursor = 72.0;
    }

    /// Fait de la place pour un bloc de hauteur `h` (page suivante sinon).
    fn room(&mut self, h: f32) {
        if self.cursor + h > BOTTOM {
            self.next_page();
        }
    }

    fn header(&mut self) {
        let (fonts, r, accent) = (self.fonts, self.report, self.accent);
        let mut page = Page::default();
        let over = format!("{} · {}", r.period, r.year);
        banner(
            &mut page,
            fonts,
            accent,
            &over,
            &r.name,
            &r.class_name,
            &r.school,
        );

        // Chiffres clés, à cheval sur le bandeau.
        let b = &r.bulletin;
        let latest = r.fluency.iter().flatten().rev().flatten().next();
        let (absences, lateness) = match b.attendance.split_once(" - ") {
            Some((a, l)) => (a.trim().to_owned(), l.trim().to_owned()),
            None => (b.attendance.trim().to_owned(), String::new()),
        };
        let mut list: Vec<Tile> = vec![
            (
                "Moyenne générale",
                score(b.general),
                b.class_general
                    .map(|c| format!("classe : {}", format_score(c)))
                    .unwrap_or_default(),
                true,
            ),
            (
                "Fluence de lecture",
                latest.map_or("—".to_owned(), |(w, _)| w.to_string()),
                if latest.is_some() {
                    format!("mots/min · objectif {END_OF_SIXTH}")
                } else {
                    "pas de passation".to_owned()
                },
                false,
            ),
            (
                "Mention",
                if b.mention.is_empty() {
                    "—".to_owned()
                } else {
                    b.mention.clone()
                },
                "conseil de classe".to_owned(),
                false,
            ),
            (
                "Assiduité",
                if absences.is_empty() {
                    "—".to_owned()
                } else {
                    absences
                },
                lateness,
                false,
            ),
        ];
        if r.fluency.is_none() {
            list.remove(1);
        }
        tiles(&mut page, fonts, accent, &list);
        self.pages.push(page);
        self.cursor = HEADER_END;
    }

    /// Lignes d'appréciation et hauteur de chaque matière.
    fn subject_rows(&self) -> Vec<(f32, Vec<String>)> {
        let comment_w = CONTENT_W - 2.0 * PAD - NAME_W - 12.0;
        self.report
            .bulletin
            .subjects
            .iter()
            .map(|s| {
                let lines = self
                    .fonts
                    .wrap(&s.comment, Font::Regular, COMMENT_SIZE, comment_w);
                let h = (lines.len() as f32 * COMMENT_LINE + 8.0).max(ROW_MIN);
                (h, lines)
            })
            .collect()
    }

    /// Les matières : à gauche le nom, la moyenne et sa barre (le trait,
    /// la moyenne de la classe) ; à droite l'appréciation. Une matière n'est
    /// jamais coupée ; la carte continue sur la page suivante si besoin.
    fn subjects(&mut self) {
        let (fonts, accent) = (self.fonts, self.accent);
        let subjects = &self.report.bulletin.subjects;
        let rows = self.subject_rows();
        let x = MARGIN + PAD;
        let right = MARGIN + CONTENT_W - PAD;
        let bar_w = NAME_W - 34.0;
        let comment_x = x + NAME_W + 12.0;
        let mut index = 0;
        let mut first = true;
        while index < subjects.len() {
            // Le titre et au moins une matière ensemble.
            self.room(SUBJECTS_TITLE + rows[index].0 + 8.0);
            let top = self.cursor;
            let mut block = Page::default();
            let title = if first {
                "Matières"
            } else {
                "Matières (suite)"
            };
            block.text(fonts, x, top + 21.0, title, Font::Semi, 11.0, INK);
            let legend = "moyenne de la classe";
            block.text_right(fonts, right, top + 20.0, legend, Font::Regular, 8.0, MUTED);
            let tick_x = right - fonts.width(legend, Font::Regular, 8.0) - 7.0;
            block.rect(tick_x, top + 12.0, 1.5, 10.0, INK);
            let mut y = top + SUBJECTS_TITLE;
            // Au moins une matière par carte : une matière plus haute qu'une
            // page déborderait plutôt que de bloquer la mise en page.
            while index < subjects.len()
                && (y == top + SUBJECTS_TITLE || y + rows[index].0 + 8.0 <= BOTTOM)
            {
                let s = &subjects[index];
                let (h, lines) = &rows[index];
                if y > top + SUBJECTS_TITLE {
                    block.line((x, y), (right, y), BORDER, 0.6, None);
                }
                let size = fonts.fit(&s.name, Font::Semi, 9.2, NAME_W, 6.8);
                block.text(fonts, x, y + 12.0, &s.name, Font::Semi, size, INK);
                block.rounded(x, y + 16.5, bar_w, 4.5, 2.25, TRACK);
                if let Some(v) = s.student {
                    let bar = (bar_w * v / 20.0).max(4.5);
                    block.rounded(x, y + 16.5, bar, 4.5, 2.25, accent);
                }
                if let Some(c) = s.class {
                    block.rect(x + bar_w * c / 20.0 - 0.75, y + 14.0, 1.5, 9.5, INK);
                }
                let value = score(s.student);
                block.text_right(fonts, x + NAME_W, y + 22.0, &value, Font::Semi, 9.2, INK);
                for (l, line) in lines.iter().enumerate() {
                    let baseline = y + 12.0 + l as f32 * COMMENT_LINE;
                    block.text(
                        fonts,
                        comment_x,
                        baseline,
                        line,
                        Font::Regular,
                        COMMENT_SIZE,
                        MUTED,
                    );
                }
                y += h;
                index += 1;
            }
            let bottom = y + 8.0;
            self.page()
                .rounded(MARGIN, top, CONTENT_W, bottom - top, 10.0, CARD);
            self.page().append(block);
            self.cursor = bottom + GAP;
            first = false;
        }
    }

    /// Graphique araignée et fluence, côte à côte.
    fn profile_and_fluency(&mut self) {
        let h = PROFILE_H;
        self.room(h);
        let (fonts, r, accent) = (self.fonts, self.report, self.accent);
        let top = self.cursor;
        // Sans fluence, le profil prend toute la largeur.
        let left_w = if r.fluency.is_some() {
            (CONTENT_W - GAP) * 0.54
        } else {
            CONTENT_W
        };
        let right_w = CONTENT_W - GAP - left_w;
        let mut page = Page::default();

        // Profil.
        page.rounded(MARGIN, top, left_w, h, 10.0, CARD);
        page.text(
            fonts,
            MARGIN + PAD,
            top + 22.0,
            "Profil",
            Font::Semi,
            11.0,
            INK,
        );
        let axes: Vec<&crate::bulletin::SubjectAverage> = r
            .bulletin
            .subjects
            .iter()
            .filter(|s| s.student.is_some())
            .collect();
        if axes.len() >= 3 {
            let (cx, cy, radius) = (MARGIN + left_w / 2.0, top + 108.0, 60.0);
            let n = axes.len();
            let point = |i: usize, v: f32| {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * i as f32 / n as f32;
                (
                    cx + radius * v / 20.0 * a.cos(),
                    cy + radius * v / 20.0 * a.sin(),
                )
            };
            for ring in [10.0, 20.0] {
                let ring: Vec<_> = (0..n).map(|i| point(i, ring)).collect();
                page.polygon_outline(&ring, BORDER, 0.75, None);
            }
            for i in 0..n {
                page.line((cx, cy), point(i, 20.0), BORDER, 0.75, None);
            }
            if axes.iter().all(|s| s.class.is_some()) {
                let class: Vec<_> = axes
                    .iter()
                    .enumerate()
                    .map(|(i, s)| point(i, s.class.unwrap_or(0.0)))
                    .collect();
                page.polygon_outline(&class, INK, 0.9, Some((3.0, 2.0)));
            }
            let own: Vec<_> = axes
                .iter()
                .enumerate()
                .map(|(i, s)| point(i, s.student.unwrap_or(0.0)))
                .collect();
            page.polygon_tint(&own, accent);
            page.polygon_outline(&own, accent, 1.6, None);
            for (i, s) in axes.iter().enumerate() {
                let (lx, ly) = point(i, 20.0 + 20.0 * 13.0 / radius);
                let label = crate::meeting::short_name(&s.name);
                let size = 7.4;
                let w = fonts.width(label, Font::Regular, size);
                // À gauche du centre, le texte finit sur le point ; à droite,
                // il y commence ; au milieu, il est centré.
                let x = if lx < cx - 8.0 {
                    lx - w
                } else if lx > cx + 8.0 {
                    lx
                } else {
                    lx - w / 2.0
                };
                page.text(fonts, x, ly + 2.6, label, Font::Regular, size, MUTED);
            }
            // Légende, en haut à droite.
            let ly = top + 21.0;
            let lx = MARGIN + left_w - PAD - 98.0;
            page.rect(lx, ly - 4.0, 12.0, 2.5, accent);
            page.text(fonts, lx + 16.0, ly, "élève", Font::Regular, 8.0, MUTED);
            page.line(
                (lx + 56.0, ly - 2.75),
                (lx + 68.0, ly - 2.75),
                INK,
                0.9,
                Some((3.0, 2.0)),
            );
            page.text(fonts, lx + 72.0, ly, "classe", Font::Regular, 8.0, MUTED);
        } else {
            page.text(
                fonts,
                MARGIN + PAD,
                top + 48.0,
                "Trop peu de moyennes pour le graphique.",
                Font::Regular,
                9.0,
                MUTED,
            );
        }

        // Fluence.
        let Some(runs) = r.fluency else {
            self.page().append(page);
            self.cursor = top + h + GAP;
            return;
        };
        let x = MARGIN + left_w + GAP;
        page.rounded(x, top, right_w, h, 10.0, CARD);
        page.text(
            fonts,
            x + PAD,
            top + 22.0,
            "Fluence de lecture",
            Font::Semi,
            11.0,
            INK,
        );
        let known: Vec<(usize, u32, u32)> = runs
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.map(|(w, a)| (i, w, a)))
            .collect();
        if let Some(&(_, wcpm, accuracy)) = known.last() {
            page.text(
                fonts,
                x + PAD,
                top + 50.0,
                &wcpm.to_string(),
                Font::Display,
                22.0,
                accent,
            );
            let w = fonts.width(&wcpm.to_string(), Font::Display, 22.0);
            page.text(
                fonts,
                x + PAD + w + 6.0,
                top + 50.0,
                &format!("mots/min · précision {accuracy} %"),
                Font::Regular,
                8.5,
                MUTED,
            );
            // Courbe sur l'année, avec les repères du programme.
            let (cx0, cx1) = (x + PAD + 14.0, x + right_w - PAD - 14.0);
            let (chart_top, chart_bottom) = (top + 68.0, top + 128.0);
            let lo = known.iter().map(|k| k.1).min().unwrap_or(100).min(100) as f32 - 10.0;
            let hi = known.iter().map(|k| k.1).max().unwrap_or(140).max(140) as f32 + 6.0;
            let at = |v: f32| chart_bottom - (v - lo) / (hi - lo) * (chart_bottom - chart_top);
            let goal_y = at(END_OF_SIXTH as f32);
            page.line(
                (x + PAD, goal_y),
                (x + right_w - PAD, goal_y),
                GOAL,
                1.0,
                Some((3.0, 2.0)),
            );
            page.text_right(
                fonts,
                x + right_w - PAD,
                goal_y - 3.0,
                &format!("objectif fin de 6e · {END_OF_SIXTH}"),
                Font::Regular,
                7.2,
                GOAL,
            );
            let cm2_y = at(END_OF_CM2 as f32);
            page.line(
                (x + PAD, cm2_y),
                (x + right_w - PAD, cm2_y),
                BORDER,
                0.9,
                None,
            );
            page.text_right(
                fonts,
                x + right_w - PAD,
                cm2_y - 3.0,
                &format!("fin de CM2 · {END_OF_CM2}"),
                Font::Regular,
                7.2,
                MUTED,
            );
            let column = |i: usize| cx0 + (cx1 - cx0) * i as f32 / 2.0;
            let points: Vec<(f32, f32)> = known
                .iter()
                .map(|&(i, w, _)| (column(i), at(w as f32)))
                .collect();
            for pair in points.windows(2) {
                page.line(pair[0], pair[1], accent, 1.4, None);
            }
            for (&(_, w, _), &(px, py)) in known.iter().zip(&points) {
                page.disc(px, py, 3.6, accent);
                page.text_center(fonts, px, py + 13.0, &w.to_string(), Font::Semi, 8.0, INK);
            }
            for i in 0..3 {
                let label = format!("T{}", i + 1);
                page.text_center(
                    fonts,
                    column(i),
                    chart_bottom + 22.0,
                    &label,
                    Font::Regular,
                    8.0,
                    MUTED,
                );
                if !known.iter().any(|k| k.0 == i) {
                    page.ring(column(i), chart_bottom + 8.0, 3.0, BORDER, 1.2);
                }
            }
            let sentence = fluency_sentence(&runs, r.school_year);
            for (l, line) in fonts
                .wrap(&sentence, Font::Regular, 8.2, right_w - 2.0 * PAD)
                .iter()
                .take(3)
                .enumerate()
            {
                let baseline = chart_bottom + 40.0 + l as f32 * 10.8;
                page.text(fonts, x + PAD, baseline, line, Font::Regular, 8.2, INK);
            }
        } else {
            page.text(
                fonts,
                x + PAD,
                top + 48.0,
                "Pas de passation enregistrée.",
                Font::Regular,
                9.0,
                MUTED,
            );
        }
        self.page().append(page);
        self.cursor = top + h + GAP;
    }

    fn synthesis(&mut self) {
        let (fonts, accent) = (self.fonts, self.accent);
        let summary = self.report.bulletin.summary.trim();
        if summary.is_empty() {
            return;
        }
        let lines = fonts.wrap(summary, Font::Regular, 10.0, CONTENT_W - 2.0 * PAD);
        let h = 34.0 + lines.len() as f32 * 14.0 + 6.0;
        self.room(h);
        let top = self.cursor;
        let page = self.page();
        page.rounded(MARGIN, top, CONTENT_W, h, 10.0, CARD);
        let title = "Synthèse du conseil de classe";
        page.text(
            fonts,
            MARGIN + PAD,
            top + 22.0,
            title,
            Font::Semi,
            11.0,
            accent,
        );
        for (l, line) in lines.iter().enumerate() {
            let baseline = top + 40.0 + l as f32 * 14.0;
            page.text(
                fonts,
                MARGIN + PAD,
                baseline,
                line,
                Font::Regular,
                10.0,
                INK,
            );
        }
        self.cursor = top + h + GAP;
    }
}

/// Les pages d'un élève.
fn pages_of(fonts: &Fonts, report: &Report, accent: Rgb) -> Vec<Page> {
    let mut layout = Layout {
        fonts,
        report,
        accent,
        pages: Vec::new(),
        cursor: 0.0,
    };
    layout.header();
    layout.subjects();
    layout.profile_and_fluency();
    layout.synthesis();
    footers(fonts, &mut layout.pages);
    layout.pages
}

/// Le PDF des bulletins souvenirs : chaque élève commence une page.
pub(crate) fn reports_pdf(reports: &[Report], accent: Rgb) -> Vec<u8> {
    let fonts = Fonts::new();
    let pages: Vec<Page> = reports
        .iter()
        .flat_map(|r| pages_of(&fonts, r, accent))
        .collect();
    let title = match reports {
        [one] => format!("Bulletin de {} — {}", one.name, one.period),
        _ => format!(
            "Bulletins — {}",
            reports.first().map_or("", |r| r.class_name.as_str())
        ),
    };
    writer::assemble(pages, &fonts, &title)
}

#[cfg(test)]
mod tests;

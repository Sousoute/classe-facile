//! Bilan d'un élève en PDF : chiffres clés, courbe de ses notes, détail des
//! évaluations et appréciation. Une page par élève, deux s'il y a beaucoup
//! d'évaluations.
use super::writer::{self, Font, Fonts, PAGE_W, Page, Rgb};
use super::{
    BORDER, BOTTOM, CARD, CONTENT_W, GAP, HEADER_END, INK, MARGIN, MUTED, PAD, Tile, banner,
    footers, tiles,
};
use crate::model::format_score;
use crate::podium::average_text;
use crate::term::{Mark, Term, every, signed};

/// Le bilan d'un élève et de quoi le titrer.
pub(crate) struct Sheet {
    pub(crate) name: String,
    pub(crate) class_name: String,
    pub(crate) school: String,
    pub(crate) year: String,
    pub(crate) term: Term,
    /// Montrer la moyenne de la classe.
    pub(crate) with_class: bool,
}

const CHART_H: f32 = 236.0;
const LINE: f32 = 19.0;
const HEAD: f32 = 46.0;

/// Coupe un titre trop long pour sa case : « Exposé : la mythologie… ».
fn shorten(fonts: &Fonts, text: &str, max: f32) -> String {
    let wide = |t: &str| fonts.width(t, Font::Regular, 7.5) > max;
    if !wide(text) {
        return text.to_owned();
    }
    let mut kept = text.to_owned();
    while !kept.is_empty() && wide(&format!("{kept}…")) {
        kept.pop();
    }
    format!("{}…", kept.trim_end())
}

fn header(fonts: &Fonts, sheet: &Sheet, accent: Rgb) -> Page {
    let term = &sheet.term;
    let mut page = Page::default();
    let over = format!("Bilan · {} · {}", term.title(), sheet.year);
    banner(
        &mut page,
        fonts,
        accent,
        &over,
        &sheet.name,
        &sheet.class_name,
        &sheet.school,
    );
    let average = |v: Option<f32>| v.map_or("—".to_owned(), average_text);
    let mut list: Vec<Tile> = vec![(
        "Moyenne",
        average(term.average),
        match term.class_average.filter(|_| sheet.with_class) {
            Some(class) => format!("classe : {}", average_text(class)),
            None => "sur 20".into(),
        },
        true,
    )];
    if let Some((since, delta)) = &term.change {
        list.push((
            "Évolution",
            signed(*delta),
            format!("depuis le {}", since.to_lowercase()),
            false,
        ));
    }
    if let Some(best) = term.best().filter(|_| term.scored() > 1) {
        list.push((
            "Meilleure note",
            best.on_20.map_or("—".to_owned(), format_score),
            shorten(fonts, &best.title, 92.0),
            false,
        ));
    }
    list.push((
        "Évaluations",
        format!("{} sur {}", term.scored(), term.marks.len()),
        "avec une note".into(),
        false,
    ));
    tiles(&mut page, fonts, accent, &list);
    page
}

/// La courbe : ses notes en trait plein, la classe en pointillés.
fn chart(page: &mut Page, fonts: &Fonts, sheet: &Sheet, accent: Rgb, top: f32) {
    let marks = &sheet.term.marks;
    page.rounded(MARGIN, top, CONTENT_W, CHART_H, 10.0, CARD);
    let title = "Ses notes, ramenées sur 20";
    page.text(
        fonts,
        MARGIN + PAD,
        top + 22.0,
        title,
        Font::Semi,
        11.0,
        INK,
    );
    // Légende.
    let (ly, right) = (top + 21.0, MARGIN + CONTENT_W - PAD);
    let mut lx = right;
    if sheet.with_class {
        let text = "moyenne de la classe";
        page.text_right(fonts, lx, ly, text, Font::Regular, 8.0, MUTED);
        lx -= fonts.width(text, Font::Regular, 8.0) + 18.0;
        page.line(
            (lx, ly - 2.75),
            (lx + 14.0, ly - 2.75),
            MUTED,
            1.0,
            Some((3.0, 2.0)),
        );
        lx -= 14.0;
    }
    page.text_right(fonts, lx, ly, "élève", Font::Regular, 8.0, MUTED);
    lx -= fonts.width("élève", Font::Regular, 8.0) + 18.0;
    page.rect(lx, ly - 4.0, 14.0, 2.5, accent);

    let (x0, x1) = (MARGIN + PAD + 20.0, right - 6.0);
    let (y0, y1) = (top + 50.0, top + CHART_H - 42.0);
    let at = |v: f32| y1 - v.clamp(0.0, 20.0) / 20.0 * (y1 - y0);
    for tick in [0.0, 5.0, 10.0, 15.0, 20.0] {
        let width = if tick == 10.0 { 1.0 } else { 0.5 };
        page.line((x0, at(tick)), (x1, at(tick)), BORDER, width, None);
        let text = format_score(tick);
        page.text_right(
            fonts,
            x0 - 7.0,
            at(tick) + 2.7,
            &text,
            Font::Regular,
            7.5,
            MUTED,
        );
    }
    let step = (x1 - x0) / marks.len().max(1) as f32;
    let x = |i: usize| x0 + step * (i as f32 + 0.5);
    // Sur l'année, un filet sépare les trimestres.
    if sheet.term.period.is_none() {
        for (i, mark) in marks.iter().enumerate() {
            if i == 0 || marks[i - 1].period != mark.period {
                let left = x0 + step * i as f32;
                if i > 0 {
                    page.line((left, y0 - 10.0), (left, y1), MUTED, 0.5, Some((1.5, 2.0)));
                }
                let name = crate::meeting::short_period(&mark.period);
                page.text(fonts, left + 4.0, y0 - 5.0, &name, Font::Semi, 7.5, MUTED);
            }
        }
    }
    let points = |value: fn(&Mark) -> Option<f32>| -> Vec<(f32, f32)> {
        let marks = marks.iter().enumerate();
        marks
            .filter_map(|(i, m)| Some((x(i), at(value(m)?))))
            .collect()
    };
    if sheet.with_class {
        let class = points(|m| m.class);
        for pair in class.windows(2) {
            page.line(pair[0], pair[1], MUTED, 1.0, Some((3.0, 2.0)));
        }
        for (px, py) in class {
            page.disc(px, py, 1.6, MUTED);
        }
    }
    for pair in points(|m| m.on_20).windows(2) {
        page.line(pair[0], pair[1], accent, 1.8, None);
    }
    let (numbers, values) = (
        every(marks.len(), step, 13.0),
        every(marks.len(), step, 24.0),
    );
    // Serrées, les valeurs couvriraient la courbe : le tableau les donne.
    let days = every(marks.len(), step, 42.0);
    for (i, mark) in marks.iter().enumerate() {
        match mark.on_20 {
            Some(v) => {
                page.disc(x(i), at(v), 3.4, accent);
                if values == 1 {
                    // Sous le point quand la classe passe juste au-dessus.
                    let crowded = sheet.with_class
                        && mark.class.is_some_and(|c| c > v && c - v < 2.6)
                        && v > 2.5;
                    let y = at(v) + if crowded { 13.5 } else { -7.0 };
                    page.text_center(fonts, x(i), y, &format_score(v), Font::Semi, 8.5, INK);
                }
            }
            None => {
                page.ring(x(i), y1, 2.6, MUTED, 1.0);
                if values == 1 && mark.written != "—" {
                    let y = y1 - 6.0;
                    page.text_center(fonts, x(i), y, &mark.written, Font::Regular, 7.0, MUTED);
                }
            }
        }
        if i % numbers == 0 {
            let number = (i + 1).to_string();
            page.text_center(fonts, x(i), y1 + 14.0, &number, Font::Semi, 8.0, INK);
        }
        if i % days == 0 {
            page.text_center(
                fonts,
                x(i),
                y1 + 25.0,
                &mark.date,
                Font::Regular,
                7.2,
                MUTED,
            );
        }
    }
}

/// Les pages d'un élève.
fn pages_of(fonts: &Fonts, sheet: &Sheet, accent: Rgb) -> Vec<Page> {
    let mut page = header(fonts, sheet, accent);
    let mut top = HEADER_END;
    chart(&mut page, fonts, sheet, accent, top);
    top += CHART_H + GAP;
    let mut pages = vec![page];
    let next_page = |pages: &mut Vec<Page>| {
        let mut page = Page::default();
        let line = format!(
            "{} · {} · {}",
            sheet.name,
            sheet.class_name,
            sheet.term.title()
        );
        page.text(fonts, MARGIN, 46.0, &line, Font::Semi, 10.0, accent);
        page.line((MARGIN, 56.0), (PAGE_W - MARGIN, 56.0), BORDER, 0.75, None);
        pages.push(page);
        72.0
    };

    // Le détail ; les numéros renvoient à la courbe.
    let marks = &sheet.term.marks;
    let (left, right) = (MARGIN + PAD, MARGIN + CONTENT_W - PAD);
    let (score, class, weight) = (right, right - 62.0, right - 122.0);
    let (title, day) = (left + 22.0, weight - 104.0);
    let mut index = 0;
    while index < marks.len() {
        if top + HEAD + LINE + 8.0 > BOTTOM {
            top = next_page(&mut pages);
        }
        let room = ((BOTTOM - top - HEAD - 8.0) / LINE) as usize;
        let shown = &marks[index..(index + room.max(1)).min(marks.len())];
        let h = HEAD + shown.len() as f32 * LINE + 8.0;
        let Some(page) = pages.last_mut() else { break };
        page.rounded(MARGIN, top, CONTENT_W, h, 10.0, CARD);
        let heading = if index == 0 {
            "Évaluations"
        } else {
            "Évaluations (suite)"
        };
        page.text(fonts, left, top + 22.0, heading, Font::Semi, 11.0, INK);
        let y = top + 38.0;
        let small = |page: &mut Page, x: f32, text: &str| {
            page.text_right(fonts, x, y, text, Font::Regular, 7.8, MUTED);
        };
        small(page, score, "note");
        if sheet.with_class {
            small(page, class, "classe /20");
        }
        small(page, weight, "coefficient");
        page.text(fonts, day, y, "date", Font::Regular, 7.8, MUTED);
        for (k, mark) in shown.iter().enumerate() {
            let y = top + HEAD + k as f32 * LINE;
            page.line((left, y), (right, y), BORDER, 0.6, None);
            let base = y + 13.0;
            let number = (index + k + 1).to_string();
            page.text(fonts, left, base, &number, Font::Semi, 8.6, MUTED);
            let size = fonts.fit(&mark.title, Font::Regular, 9.2, day - title - 10.0, 5.5);
            page.text(fonts, title, base, &mark.title, Font::Regular, size, INK);
            page.text(fonts, day, base, &mark.date, Font::Regular, 8.6, MUTED);
            let coefficient = format_score(mark.coefficient);
            page.text_right(fonts, weight, base, &coefficient, Font::Regular, 8.6, MUTED);
            if let Some(average) = mark.class.filter(|_| sheet.with_class) {
                let text = average_text(average);
                page.text_right(fonts, class, base, &text, Font::Regular, 8.6, MUTED);
            }
            page.text_right(fonts, score, base, &mark.written, Font::Semi, 9.6, INK);
        }
        index += shown.len();
        top += h + GAP;
    }

    let lines = fonts.wrap(
        &sheet.term.appreciation,
        Font::Regular,
        10.0,
        CONTENT_W - 2.0 * PAD,
    );
    if !lines.is_empty() {
        let h = 40.0 + lines.len() as f32 * 14.0;
        if top + h > BOTTOM && top > 72.0 {
            top = next_page(&mut pages);
        }
        if let Some(page) = pages.last_mut() {
            page.rounded(MARGIN, top, CONTENT_W, h, 10.0, CARD);
            page.text(
                fonts,
                left,
                top + 22.0,
                "Appréciation",
                Font::Semi,
                11.0,
                accent,
            );
            for (l, line) in lines.iter().enumerate() {
                let y = top + 40.0 + l as f32 * 14.0;
                page.text(fonts, left, y, line, Font::Regular, 10.0, INK);
            }
        }
    }
    footers(fonts, &mut pages);
    pages
}

/// Le PDF des bilans : chaque élève commence une page.
pub(crate) fn terms_pdf(sheets: &[Sheet], accent: Rgb) -> Vec<u8> {
    let fonts = Fonts::new();
    let pages = sheets
        .iter()
        .flat_map(|s| pages_of(&fonts, s, accent))
        .collect();
    let title = match sheets {
        [one] => format!("Bilan de {} — {}", one.name, one.term.title()),
        _ => format!(
            "Bilans — {}",
            sheets.first().map_or("", |s| s.class_name.as_str())
        ),
    };
    writer::assemble(pages, &fonts, &title)
}

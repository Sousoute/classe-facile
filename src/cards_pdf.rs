//! Cartes de connexion au portail QCM, en PDF à imprimer recto verso.
//!
//! Recto : photo, nom et prénom de l'élève. Verso : son code en gros. Les
//! pages vont par deux (recto puis verso) ; au verso, les colonnes sont
//! inversées pour qu'une impression recto verso « bord long » pose chaque code
//! exactement au dos de la bonne carte.
//!
//! Le PDF est écrit à la main : polices standard du PDF (Helvetica, Courier,
//! codage WinAnsi pour les accents) et photos en JPEG.

use std::fmt::Write as _;

pub(crate) struct Card {
    pub(crate) first: String,
    pub(crate) last: String,
    pub(crate) code: String,
    /// Chemin de la photo, s'il y en a une.
    pub(crate) photo: Option<String>,
}

const MM: f32 = 72.0 / 25.4;
const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const COLUMNS: usize = 2;
const ROWS: usize = 5;
const CARD_W: f32 = 88.0 * MM;
const CARD_H: f32 = 52.0 * MM;
const GAP: f32 = 4.0 * MM;
/// Sarcelle de l'application, et son lavis.
const ACCENT: (f32, f32, f32) = (27.0 / 255.0, 107.0 / 255.0, 95.0 / 255.0);
const WASH: (f32, f32, f32) = (226.0 / 255.0, 239.0 / 255.0, 235.0 / 255.0);
const INK: (f32, f32, f32) = (24.0 / 255.0, 33.0 / 255.0, 43.0 / 255.0);
const MUTED: (f32, f32, f32) = (86.0 / 255.0, 97.0 / 255.0, 112.0 / 255.0);

#[derive(Clone, Copy)]
enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    fn name(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Mono => "F3",
        }
    }
}

/// Largeurs (millièmes de corps) des caractères ASCII 32 à 126.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Lettre de base d'une lettre accentuée, pour sa largeur.
fn base(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
        'À' | 'Â' | 'Ä' | 'Á' | 'Ã' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'Î' | 'Ï' | 'Í' | 'Ì' => 'I',
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
        'Ô' | 'Ö' | 'Ó' | 'Ò' | 'Õ' => 'O',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'Ù' | 'Û' | 'Ü' | 'Ú' => 'U',
        'ç' => 'c',
        'Ç' => 'C',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ÿ' | 'ý' => 'y',
        '’' => '\'',
        c => c,
    }
}

fn width(text: &str, font: Font, size: f32) -> f32 {
    let units: u32 = text
        .chars()
        .map(|c| {
            let c = base(c);
            match font {
                Font::Mono => 600,
                _ if !(' '..='~').contains(&c) => 556,
                Font::Regular => HELVETICA[c as usize - 32] as u32,
                Font::Bold => HELVETICA_BOLD[c as usize - 32] as u32,
            }
        })
        .sum();
    units as f32 * size / 1000.0
}

/// Chaîne PDF en codage WinAnsi (les caractères absents deviennent « ? »).
fn pdf_string(text: &str) -> String {
    let mut out = String::from("(");
    for c in text.chars() {
        let byte: u8 = match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                c as u8
            }
            ' '..='~' => c as u8,
            '\u{a0}'..='\u{ff}' => c as u32 as u8,
            '€' => 0x80,
            '’' => 0x92,
            '‘' => 0x91,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            'Œ' => 0x8c,
            'œ' => 0x9c,
            'Ÿ' => 0x9f,
            _ => b'?',
        };
        if byte < 0x80 {
            out.push(byte as char);
        } else {
            let _ = write!(out, "\\{byte:03o}");
        }
    }
    out.push(')');
    out
}

/// Coupe le texte en deux lignes au plus (aux espaces et aux tirets) au plus
/// grand corps possible, jusqu'à 10 points ; au-delà, réduit une seule ligne.
fn wrap(text: &str, font: Font, size: f32, max: f32) -> (Vec<String>, f32) {
    let mut words: Vec<String> = Vec::new();
    for part in text.split(' ').filter(|w| !w.is_empty()) {
        let pieces: Vec<&str> = part.split_inclusive('-').collect();
        words.extend(pieces.iter().map(|p| p.to_string()));
    }
    // Une seule ligne tant qu'elle reste bien lisible.
    let single = fit(text, font, size, max, 6.0);
    if single >= 12.0 {
        return (vec![text.to_string()], single);
    }
    let mut s = size;
    while s >= 10.0 {
        let mut lines: Vec<String> = Vec::new();
        for word in &words {
            match lines.last_mut() {
                Some(line) => {
                    let joined = if line.ends_with('-') {
                        format!("{line}{word}")
                    } else {
                        format!("{line} {word}")
                    };
                    if width(&joined, font, s) <= max {
                        *line = joined;
                    } else {
                        lines.push(word.clone());
                    }
                }
                None => lines.push(word.clone()),
            }
        }
        if lines.len() <= 2 && lines.iter().all(|l| width(l, font, s) <= max) {
            return (lines, s);
        }
        s -= 1.0;
    }
    (vec![text.to_string()], fit(text, font, size, max, 6.0))
}

/// Plus grand corps (jusqu'à `size`) pour que le texte tienne dans `max`.
fn fit(text: &str, font: Font, size: f32, max: f32, min: f32) -> f32 {
    let w = width(text, font, size);
    if w <= max {
        size
    } else {
        (size * max / w).max(min)
    }
}

struct Page {
    ops: String,
}

impl Page {
    fn color(&mut self, (r, g, b): (f32, f32, f32), fill: bool) {
        let _ = writeln!(
            self.ops,
            "{r:.3} {g:.3} {b:.3} {}",
            if fill { "rg" } else { "RG" }
        );
    }

    fn rounded(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let k = 0.5523 * r;
        let _ = writeln!(
            self.ops,
            "{x0:.2} {y:.2} m {x1:.2} {y:.2} l {c1:.2} {y:.2} {xr:.2} {c2:.2} {xr:.2} {y0:.2} c \
             {xr:.2} {y1:.2} l {xr:.2} {c3:.2} {c4:.2} {yt:.2} {x1:.2} {yt:.2} c {x0:.2} {yt:.2} l \
             {c5:.2} {yt:.2} {x:.2} {c3:.2} {x:.2} {y1:.2} c {x:.2} {y0:.2} l {x:.2} {c2:.2} {c6:.2} {y:.2} {x0:.2} {y:.2} c h",
            x0 = x + r,
            x1 = x + w - r,
            xr = x + w,
            y0 = y + r,
            y1 = y + h - r,
            yt = y + h,
            c1 = x + w - r + k,
            c2 = y + r - k,
            c3 = y + h - r + k,
            c4 = x + w - r + k,
            c5 = x + r - k,
            c6 = x + r - k,
        );
    }

    fn text(&mut self, x: f32, y: f32, text: &str, font: Font, size: f32, color: (f32, f32, f32)) {
        self.color(color, true);
        let _ = writeln!(
            self.ops,
            "BT /{} {size:.2} Tf {x:.2} {y:.2} Td {} Tj ET",
            font.name(),
            pdf_string(text)
        );
    }

    fn centered(
        &mut self,
        cx: f32,
        y: f32,
        text: &str,
        font: Font,
        size: f32,
        color: (f32, f32, f32),
    ) {
        let x = cx - width(text, font, size) / 2.0;
        self.text(x, y, text, font, size, color);
    }

    /// Trait de coupe pointillé autour d'une carte.
    fn cut_line(&mut self, x: f32, y: f32) {
        let _ = writeln!(self.ops, "q 0.6 w [3 2] 0 d");
        self.color((0.62, 0.65, 0.68), false);
        self.rounded(x, y, CARD_W, CARD_H, 3.0 * MM);
        let _ = writeln!(self.ops, "S Q");
    }
}

/// Coin bas gauche de la carte `slot` de la page (recto).
fn slot_origin(slot: usize, mirrored: bool) -> (f32, f32) {
    let mut column = slot % COLUMNS;
    if mirrored {
        column = COLUMNS - 1 - column;
    }
    let row = slot / COLUMNS;
    let total_w = COLUMNS as f32 * CARD_W + (COLUMNS - 1) as f32 * GAP;
    let total_h = ROWS as f32 * CARD_H + (ROWS - 1) as f32 * GAP;
    let left = (PAGE_W - total_w) / 2.0;
    let top = (PAGE_H + total_h) / 2.0;
    (
        left + column as f32 * (CARD_W + GAP),
        top - (row + 1) as f32 * CARD_H - row as f32 * GAP,
    )
}

/// Photo carrée (recadrée au centre) en JPEG, prête à intégrer.
pub(crate) fn photo_jpeg(path: &str, largest: u32) -> Option<(Vec<u8>, u32)> {
    let image = image::open(path).ok()?;
    let side = image.width().min(image.height());
    let square = image.crop_imm(
        (image.width() - side) / 2,
        (image.height() - side) / 2,
        side,
        side,
    );
    let small = square.resize_exact(
        largest.min(side),
        largest.min(side),
        image::imageops::FilterType::Lanczos3,
    );
    let rgb = small.to_rgb8();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 88)
        .encode_image(&rgb)
        .ok()?;
    Some((bytes, rgb.width()))
}

fn initials(card: &Card) -> String {
    [&card.first, &card.last]
        .iter()
        .filter_map(|s| s.chars().find(|c| c.is_alphabetic()))
        .flat_map(char::to_uppercase)
        .collect()
}

/// Le PDF complet des cartes de la classe.
pub(crate) fn access_cards_pdf(class_name: &str, cards: &[Card]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let add = |objects: &mut Vec<Vec<u8>>, body: Vec<u8>| {
        objects.push(body);
        objects.len()
    };
    // 1 : catalogue, 2 : arbre des pages (écrit à la fin).
    add(&mut objects, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    add(&mut objects, Vec::new());
    let fonts = [
        ("F1", "Helvetica"),
        ("F2", "Helvetica-Bold"),
        ("F3", "Courier-Bold"),
    ]
    .map(|(key, base)| {
        let id = add(
            &mut objects,
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>"
            )
            .into_bytes(),
        );
        format!("/{key} {id} 0 R")
    })
    .join(" ");

    // Photos : un objet image par élève qui en a une.
    let photos: Vec<Option<(usize, String)>> = cards
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let (jpeg, side) = photo_jpeg(card.photo.as_deref()?, 360)?;
            let mut body = format!(
                "<< /Type /XObject /Subtype /Image /Width {side} /Height {side} \
                 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                jpeg.len()
            )
            .into_bytes();
            body.extend_from_slice(&jpeg);
            body.extend_from_slice(b"\nendstream");
            Some((add(&mut objects, body), format!("Im{i}")))
        })
        .collect();

    let per_page = COLUMNS * ROWS;
    let mut page_ids = Vec::new();
    let chunks: Vec<&[Card]> = if cards.is_empty() {
        vec![&[]]
    } else {
        cards.chunks(per_page).collect()
    };
    for (chunk_index, chunk) in chunks.iter().enumerate() {
        let first_index = chunk_index * per_page;
        let mut front = Page { ops: String::new() };
        let mut back = Page { ops: String::new() };
        let mut images = String::new();
        for (slot, card) in chunk.iter().enumerate() {
            let photo = &photos[first_index + slot];

            // Recto : photo à gauche, nom et prénom à droite.
            let (x, y) = slot_origin(slot, false);
            front.cut_line(x, y);
            let side = 36.0 * MM;
            let (px, py) = (x + 6.0 * MM, y + (CARD_H - side) / 2.0);
            match photo {
                Some((id, name)) => {
                    let _ = write!(images, " /{name} {id} 0 R");
                    let _ = writeln!(front.ops, "q");
                    front.rounded(px, py, side, side, 3.0 * MM);
                    let _ = writeln!(
                        front.ops,
                        "W n {side:.2} 0 0 {side:.2} {px:.2} {py:.2} cm /{name} Do Q"
                    );
                }
                None => {
                    front.color(WASH, true);
                    front.rounded(px, py, side, side, 3.0 * MM);
                    let _ = writeln!(front.ops, "f");
                    let letters = initials(card);
                    let size = 30.0;
                    front.centered(
                        px + side / 2.0,
                        py + side / 2.0 - size * 0.35,
                        &letters,
                        Font::Bold,
                        size,
                        ACCENT,
                    );
                }
            }
            let tx = px + side + 5.0 * MM;
            let room = x + CARD_W - 5.0 * MM - tx;
            let (last_lines, last_size) = wrap(&card.last.to_uppercase(), Font::Bold, 17.0, room);
            let (first_lines, first_size) = wrap(&card.first, Font::Regular, 16.0, room);
            let lines: Vec<(&str, Font, f32)> = last_lines
                .iter()
                .map(|l| (l.as_str(), Font::Bold, last_size))
                .chain(
                    first_lines
                        .iter()
                        .map(|l| (l.as_str(), Font::Regular, first_size)),
                )
                .collect();
            let gap = 3.0;
            let block: f32 = lines.iter().map(|l| l.2 * 1.12).sum::<f32>() + gap;
            // Bloc centré sur la photo, légèrement remonté au-dessus de la classe.
            let mut baseline = y + CARD_H / 2.0 + block / 2.0 + 2.0;
            for (i, (text, font, size)) in lines.iter().enumerate() {
                if i == last_lines.len() {
                    baseline -= gap;
                }
                baseline -= size * 1.12;
                front.text(tx, baseline + size * 0.25, text, *font, *size, INK);
            }
            let class_size = fit(class_name, Font::Regular, 9.0, room, 6.0);
            front.text(
                tx,
                y + 5.0 * MM,
                class_name,
                Font::Regular,
                class_size,
                MUTED,
            );

            // Verso, au dos exact de la carte : le code en gros.
            let (bx, by) = slot_origin(slot, true);
            back.cut_line(bx, by);
            let cx = bx + CARD_W / 2.0;
            back.centered(
                cx,
                by + CARD_H - 11.0 * MM,
                "Mon code pour les QCM",
                Font::Regular,
                10.0,
                MUTED,
            );
            let spaced: String = card.code.chars().flat_map(|c| [c, ' ']).collect();
            let spaced = spaced.trim_end();
            let code_size = fit(spaced, Font::Mono, 40.0, CARD_W - 12.0 * MM, 14.0);
            back.centered(
                cx,
                by + CARD_H / 2.0 - code_size * 0.35,
                spaced,
                Font::Mono,
                code_size,
                ACCENT,
            );
            let footer = format!("{class_name} • ne le prête à personne");
            let footer_size = fit(&footer, Font::Regular, 8.5, CARD_W - 10.0 * MM, 6.0);
            back.centered(
                cx,
                by + 6.0 * MM,
                &footer,
                Font::Regular,
                footer_size,
                MUTED,
            );
        }
        for page in [front, back] {
            let content = page.ops.into_bytes();
            let mut body = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            body.extend_from_slice(&content);
            body.extend_from_slice(b"\nendstream");
            let content_id = add(&mut objects, body);
            let page_id = add(
                &mut objects,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] \
                     /Resources << /Font << {fonts} >> /XObject <<{images} >> >> /Contents {content_id} 0 R >>"
                )
                .into_bytes(),
            );
            page_ids.push(page_id);
        }
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        page_ids
            .iter()
            .map(|id| format!("{id} 0 R"))
            .collect::<Vec<_>>()
            .join(" "),
        page_ids.len()
    )
    .into_bytes();

    let mut pdf = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    pdf.extend_from_slice(table.as_bytes());
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(first: &str, last: &str, code: &str) -> Card {
        Card {
            first: first.into(),
            last: last.into(),
            code: code.into(),
            photo: None,
        }
    }

    #[test]
    fn recto_puis_verso_et_textes_lisibles() {
        let cards: Vec<Card> = (0..12)
            .map(|i| card("Zoé", &format!("O'Brien (n°{i})"), &format!("K7M2{i}")))
            .collect();
        let pdf = access_cards_pdf("6e B", &cards);
        let doc = pdf_extract::Document::load_mem(&pdf).expect("PDF valide");
        // 12 cartes : deux feuilles, chacune recto puis verso.
        assert_eq!(doc.get_pages().len(), 4);
        let pages = pdf_extract::extract_text_from_mem_by_pages(&pdf).unwrap();
        assert!(pages[0].contains("Zoé"), "{}", pages[0]);
        assert!(pages[0].contains("O'BRIEN"));
        assert!(!pages[0].contains("K 7 M 2 0"));
        assert!(pages[1].contains("K 7 M 2 0"));
        assert!(pages[3].contains("K 7 M 2 1 1"));
    }

    #[test]
    fn le_verso_est_en_miroir() {
        let (front_x, front_y) = slot_origin(0, false);
        let (back_x, back_y) = slot_origin(0, true);
        assert_eq!(front_y, back_y);
        // Retournée sur le bord long, la colonne de gauche passe à droite.
        assert!((front_x + CARD_W + back_x - PAGE_W).abs() < 0.01);
    }

    #[test]
    fn photo_integree_en_jpeg() {
        let dir = std::env::temp_dir().join(format!("cf-cards-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("photo.png");
        image::RgbImage::from_pixel(80, 120, image::Rgb([200, 60, 40]))
            .save(&path)
            .unwrap();
        let mut with_photo = card("Inès", "Bernard", "AB12C");
        with_photo.photo = Some(path.to_string_lossy().into_owned());
        let pdf = access_cards_pdf("5e B", &[with_photo, card("Lou", "Fontaine", "ZZ99Z")]);
        let doc = pdf_extract::Document::load_mem(&pdf).unwrap();
        let first = *doc.get_pages().values().next().unwrap();
        let images = doc.get_page_images(first).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].width, 80);
        std::fs::remove_dir_all(dir).ok();
    }

    /// `CF_CARDS_OUT=cartes.pdf cargo test cartes_exemple -- --ignored`
    #[test]
    #[ignore]
    fn cartes_exemple() {
        let out = std::env::var("CF_CARDS_OUT").expect("CF_CARDS_OUT");
        let dir = std::env::temp_dir().join("cf-cards-sample");
        std::fs::create_dir_all(&dir).unwrap();
        let names = [
            ("Inès", "Bernard"),
            ("Mohamed", "Bertrand"),
            ("Ethan", "Bonnet"),
            ("Sarah", "David"),
            ("Marie-Clémence", "de La Fontaine-Montmorency"),
            ("Zoé", "Dupont"),
            ("Lucas", "Durand"),
            ("Lou", "Fontaine"),
            ("Théo", "Fournier"),
            ("Camille", "Girard"),
            ("Noah", "Lambert"),
        ];
        let cards: Vec<Card> = names
            .iter()
            .enumerate()
            .map(|(i, (first, last))| {
                let photo = (i % 3 != 2).then(|| {
                    let path = dir.join(format!("p{i}.png"));
                    image::RgbImage::from_fn(300, 400, |x, y| {
                        image::Rgb([(x * 255 / 300) as u8, (y * 255 / 400) as u8, (i * 20) as u8])
                    })
                    .save(&path)
                    .unwrap();
                    path.to_string_lossy().into_owned()
                });
                Card {
                    first: first.to_string(),
                    last: last.to_string(),
                    code: format!("K7M{i:02}"),
                    photo,
                }
            })
            .collect();
        std::fs::write(out, access_cards_pdf("5e B", &cards)).unwrap();
    }

    #[test]
    fn noms_trop_longs_reduits() {
        let size = fit(
            "BERNARD-DE-LA-FONTAINE-MONTMORENCY",
            Font::Bold,
            17.0,
            120.0,
            8.0,
        );
        assert!((8.0..17.0).contains(&size));
        assert_eq!(fit("LI", Font::Bold, 17.0, 120.0, 8.0), 17.0);
        let (lines, size) = wrap("DE LA FONTAINE-MONTMORENCY", Font::Bold, 17.0, 120.0);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(size >= 10.0);
        assert_eq!(
            wrap("DUPONT", Font::Bold, 17.0, 120.0),
            (vec!["DUPONT".into()], 17.0)
        );
    }
}

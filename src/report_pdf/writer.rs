//! Écriture du PDF : polices Inter intégrées (TrueType), formes et texte.
//!
//! Les coordonnées sont en points, comptées depuis le HAUT de la page (le PDF
//! compte depuis le bas : la conversion se fait ici). Les polices sont
//! intégrées entières, compressées, en CIDFontType2 (codes = numéros de
//! glyphe) avec une table ToUnicode : le texte du PDF reste copiable et
//! cherchable.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;

pub(super) type Rgb = (f32, f32, f32);

pub(super) const PAGE_W: f32 = 595.28;
pub(super) const PAGE_H: f32 = 841.89;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Font {
    Regular,
    Semi,
    Display,
}

impl Font {
    const ALL: [Font; 3] = [Font::Regular, Font::Semi, Font::Display];

    fn index(self) -> usize {
        self as usize
    }
}

const FILES: [(&str, &[u8]); 3] = [
    (
        "Inter-Regular",
        include_bytes!("../../assets/fonts/pdf/Inter-Regular.ttf"),
    ),
    (
        "Inter-SemiBold",
        include_bytes!("../../assets/fonts/pdf/Inter-SemiBold.ttf"),
    ),
    (
        "InterDisplay-Bold",
        include_bytes!("../../assets/fonts/pdf/InterDisplay-Bold.ttf"),
    ),
];

/// Les trois polices, et les glyphes employés (pour les largeurs et la
/// table ToUnicode).
pub(super) struct Fonts {
    faces: Vec<ttf_parser::Face<'static>>,
    used: RefCell<[BTreeMap<u16, char>; 3]>,
}

impl Fonts {
    pub(super) fn new() -> Self {
        let faces = FILES
            .iter()
            .map(|(_, data)| ttf_parser::Face::parse(data, 0).expect("police Inter intégrée"))
            .collect();
        Self {
            faces,
            used: RefCell::new(Default::default()),
        }
    }

    fn glyph(&self, font: Font, c: char) -> ttf_parser::GlyphId {
        let face = &self.faces[font.index()];
        face.glyph_index(c)
            .or_else(|| face.glyph_index('?'))
            .unwrap_or(ttf_parser::GlyphId(0))
    }

    /// Avance d'un glyphe, en millièmes de corps.
    fn advance(&self, font: Font, glyph: ttf_parser::GlyphId) -> f32 {
        let face = &self.faces[font.index()];
        face.glyph_hor_advance(glyph).unwrap_or(0) as f32 * 1000.0 / face.units_per_em() as f32
    }

    /// Largeur d'un texte, en points.
    pub(super) fn width(&self, text: &str, font: Font, size: f32) -> f32 {
        text.chars()
            .map(|c| self.advance(font, self.glyph(font, c)))
            .sum::<f32>()
            * size
            / 1000.0
    }

    /// Le texte en codes de glyphes (chaîne hexadécimale du PDF).
    fn encode(&self, text: &str, font: Font) -> String {
        let mut used = self.used.borrow_mut();
        let mut out = String::from("<");
        for c in text.chars() {
            let glyph = self.glyph(font, c);
            used[font.index()].entry(glyph.0).or_insert(c);
            let _ = write!(out, "{:04X}", glyph.0);
        }
        out.push('>');
        out
    }

    /// Plus grand corps (jusqu'à `size`, pas sous `min`) pour tenir dans `max`.
    pub(super) fn fit(&self, text: &str, font: Font, size: f32, max: f32, min: f32) -> f32 {
        let w = self.width(text, font, size);
        if w <= max {
            size
        } else {
            (size * max / w).max(min)
        }
    }

    /// Coupe un texte en lignes de `max` points au plus, aux espaces.
    pub(super) fn wrap(&self, text: &str, font: Font, size: f32, max: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match lines.last_mut() {
                Some(line) if self.width(&format!("{line} {word}"), font, size) <= max => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    }
}

/// Le contenu d'une page, en opérateurs PDF.
#[derive(Default)]
pub(super) struct Page {
    ops: String,
    /// Largeur de la page ; un A4 en hauteur par défaut. Un A3 en largeur a
    /// la même hauteur que lui : seule la largeur change.
    width: Option<f32>,
    /// Photos carrées, en JPEG, avec leur côté en pixels.
    images: Vec<(Vec<u8>, u32)>,
}

fn y(top: f32) -> f32 {
    PAGE_H - top
}

impl Page {
    /// Page de cette largeur, haute comme un A4.
    pub(super) fn wide(width: f32) -> Self {
        Self {
            width: Some(width),
            ..Default::default()
        }
    }

    fn fill_color(&mut self, (r, g, b): Rgb) {
        let _ = writeln!(self.ops, "{r:.3} {g:.3} {b:.3} rg");
    }

    fn stroke_color(&mut self, (r, g, b): Rgb, width: f32, dash: Option<(f32, f32)>) {
        let _ = writeln!(self.ops, "{r:.3} {g:.3} {b:.3} RG {width:.2} w");
        match dash {
            Some((on, off)) => {
                let _ = writeln!(self.ops, "[{on:.1} {off:.1}] 0 d");
            }
            None => {
                let _ = writeln!(self.ops, "[] 0 d");
            }
        }
    }

    /// Rectangle plein.
    pub(super) fn rect(&mut self, x: f32, top: f32, w: f32, h: f32, color: Rgb) {
        self.fill_color(color);
        let _ = writeln!(self.ops, "{x:.2} {:.2} {w:.2} {h:.2} re f", y(top + h));
    }

    fn rounded_path(&mut self, x: f32, top: f32, w: f32, h: f32, r: f32) {
        let r = r.min(w / 2.0).min(h / 2.0);
        let k = 0.5523 * r;
        let (b, t) = (y(top + h), y(top));
        let (l, rt) = (x, x + w);
        let _ = writeln!(
            self.ops,
            "{:.2} {b:.2} m {:.2} {b:.2} l {:.2} {b:.2} {rt:.2} {:.2} {rt:.2} {:.2} c \
             {rt:.2} {:.2} l {rt:.2} {:.2} {:.2} {t:.2} {:.2} {t:.2} c {:.2} {t:.2} l \
             {:.2} {t:.2} {l:.2} {:.2} {l:.2} {:.2} c {l:.2} {:.2} l {l:.2} {:.2} {:.2} {b:.2} {:.2} {b:.2} c h",
            l + r,
            rt - r,
            rt - r + k,
            b + r - k,
            b + r,
            t - r,
            t - r + k,
            rt - r + k,
            rt - r,
            l + r,
            l + r - k,
            t - r + k,
            t - r,
            b + r,
            b + r - k,
            l + r - k,
            l + r,
        );
    }

    /// Rectangle arrondi plein.
    pub(super) fn rounded(&mut self, x: f32, top: f32, w: f32, h: f32, r: f32, color: Rgb) {
        self.fill_color(color);
        self.rounded_path(x, top, w, h, r);
        let _ = writeln!(self.ops, "f");
    }

    /// Contour d'un rectangle arrondi, plein ou pointillé.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rounded_outline(
        &mut self,
        x: f32,
        top: f32,
        w: f32,
        h: f32,
        r: f32,
        color: Rgb,
        dash: Option<(f32, f32)>,
    ) {
        self.stroke_color(color, 0.75, dash);
        self.rounded_path(x, top, w, h, r);
        let _ = writeln!(self.ops, "S");
    }

    pub(super) fn line(
        &mut self,
        from: (f32, f32),
        to: (f32, f32),
        color: Rgb,
        width: f32,
        dash: Option<(f32, f32)>,
    ) {
        self.stroke_color(color, width, dash);
        let _ = writeln!(
            self.ops,
            "{:.2} {:.2} m {:.2} {:.2} l S",
            from.0,
            y(from.1),
            to.0,
            y(to.1)
        );
    }

    fn polygon_path(&mut self, points: &[(f32, f32)]) {
        for (i, (px, py)) in points.iter().enumerate() {
            let op = if i == 0 { "m" } else { "l" };
            let _ = writeln!(self.ops, "{px:.2} {:.2} {op}", y(*py));
        }
        let _ = writeln!(self.ops, "h");
    }

    /// Polygone plein, transparent (`alpha` de 0 à 1 : état graphique /GA).
    pub(super) fn polygon_tint(&mut self, points: &[(f32, f32)], color: Rgb) {
        let _ = writeln!(self.ops, "q /GA gs");
        self.fill_color(color);
        self.polygon_path(points);
        let _ = writeln!(self.ops, "f Q");
    }

    pub(super) fn polygon_outline(
        &mut self,
        points: &[(f32, f32)],
        color: Rgb,
        width: f32,
        dash: Option<(f32, f32)>,
    ) {
        self.stroke_color(color, width, dash);
        let _ = writeln!(self.ops, "1 j");
        self.polygon_path(points);
        let _ = writeln!(self.ops, "S 0 j");
    }

    fn circle_path(&mut self, cx: f32, cy: f32, r: f32) {
        let k = 0.5523 * r;
        let cy = y(cy);
        let _ = writeln!(
            self.ops,
            "{:.2} {cy:.2} m {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c \
             {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c \
             {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c \
             {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c h",
            cx + r,
            cx + r,
            cy + k,
            cx + k,
            cy + r,
            cy + r,
            cx - k,
            cy + r,
            cx - r,
            cy + k,
            cx - r,
            cx - r,
            cy - k,
            cx - k,
            cy - r,
            cy - r,
            cx + k,
            cy - r,
            cx + r,
            cy - k,
            cx + r,
        );
    }

    pub(super) fn disc(&mut self, cx: f32, cy: f32, r: f32, color: Rgb) {
        self.fill_color(color);
        self.circle_path(cx, cy, r);
        let _ = writeln!(self.ops, "f");
    }

    pub(super) fn ring(&mut self, cx: f32, cy: f32, r: f32, color: Rgb, width: f32) {
        self.stroke_color(color, width, None);
        self.circle_path(cx, cy, r);
        let _ = writeln!(self.ops, "S");
    }

    /// Photo carrée découpée en rond.
    pub(super) fn round_photo(&mut self, cx: f32, cy: f32, r: f32, jpeg: Vec<u8>, side: u32) {
        let _ = writeln!(self.ops, "q");
        self.circle_path(cx, cy, r);
        let _ = writeln!(
            self.ops,
            "W n {:.2} 0 0 {:.2} {:.2} {:.2} cm /I{} Do Q",
            2.0 * r,
            2.0 * r,
            cx - r,
            y(cy + r),
            self.images.len()
        );
        self.images.push((jpeg, side));
    }

    /// Texte posé sur sa ligne de base (`baseline` depuis le haut).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text(
        &mut self,
        fonts: &Fonts,
        x: f32,
        baseline: f32,
        text: &str,
        font: Font,
        size: f32,
        color: Rgb,
    ) {
        if text.is_empty() {
            return;
        }
        self.fill_color(color);
        let _ = writeln!(
            self.ops,
            "BT /F{} {size:.2} Tf {x:.2} {:.2} Td {} Tj ET",
            font.index(),
            y(baseline),
            fonts.encode(text, font)
        );
    }

    /// Texte calé à droite sur `right`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_right(
        &mut self,
        fonts: &Fonts,
        right: f32,
        baseline: f32,
        text: &str,
        font: Font,
        size: f32,
        color: Rgb,
    ) {
        let x = right - fonts.width(text, font, size);
        self.text(fonts, x, baseline, text, font, size, color);
    }

    /// Texte centré sur `cx`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_center(
        &mut self,
        fonts: &Fonts,
        cx: f32,
        baseline: f32,
        text: &str,
        font: Font,
        size: f32,
        color: Rgb,
    ) {
        let x = cx - fonts.width(text, font, size) / 2.0;
        self.text(fonts, x, baseline, text, font, size, color);
    }

    /// Ajoute des opérateurs déjà écrits (un bloc dessiné à part, posé
    /// par-dessus un fond tracé après coup).
    pub(super) fn append(&mut self, other: Page) {
        self.ops.push_str(&other.ops);
    }
}

fn deflate(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = encoder.write_all(bytes);
    encoder.finish().unwrap_or_default()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\nendstream");
    body
}

/// Table ToUnicode : glyphe → caractère, pour copier et chercher le texte.
fn to_unicode(used: &BTreeMap<u16, char>) -> String {
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<_> = used.iter().collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
        for (glyph, c) in chunk {
            let mut units = [0u16; 2];
            let hex: String = c
                .encode_utf16(&mut units)
                .iter()
                .map(|u| format!("{u:04X}"))
                .collect();
            let _ = writeln!(cmap, "<{glyph:04X}> <{hex}>");
        }
        let _ = writeln!(cmap, "endbfchar");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    cmap
}

/// Le PDF complet : pages, puis les polices employées.
pub(super) fn assemble(pages: Vec<Page>, fonts: &Fonts, title: &str) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let add = |objects: &mut Vec<Vec<u8>>, body: Vec<u8>| {
        objects.push(body);
        objects.len()
    };
    // 1 : catalogue, 2 : arbre des pages (écrit à la fin), 3 : informations.
    add(&mut objects, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    add(&mut objects, Vec::new());
    let title_hex: String = std::iter::once(0xFEFFu16)
        .chain(title.encode_utf16())
        .map(|u| format!("{u:04X}"))
        .collect();
    add(
        &mut objects,
        format!("<< /Title <{title_hex}> /Producer (Classe Facile) >>").into_bytes(),
    );

    let used = fonts.used.borrow().clone();
    let mut font_refs = String::new();
    for font in Font::ALL {
        let glyphs = &used[font.index()];
        if glyphs.is_empty() {
            continue;
        }
        let (name, data) = FILES[font.index()];
        let face = &fonts.faces[font.index()];
        let scale = 1000.0 / face.units_per_em() as f32;
        let file = add(
            &mut objects,
            stream(&format!("/Length1 {}", data.len()), &deflate(data)),
        );
        let bbox = face.global_bounding_box();
        let descriptor = add(
            &mut objects,
            format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 \
                 /FontBBox [{:.0} {:.0} {:.0} {:.0}] /ItalicAngle 0 /Ascent {:.0} \
                 /Descent {:.0} /CapHeight {:.0} /StemV 80 /FontFile2 {file} 0 R >>",
                bbox.x_min as f32 * scale,
                bbox.y_min as f32 * scale,
                bbox.x_max as f32 * scale,
                bbox.y_max as f32 * scale,
                face.ascender() as f32 * scale,
                face.descender() as f32 * scale,
                face.capital_height().unwrap_or(face.ascender()) as f32 * scale,
            )
            .into_bytes(),
        );
        let widths: String = glyphs
            .keys()
            .map(|g| format!("{g} [{:.0}]", fonts.advance(font, ttf_parser::GlyphId(*g))))
            .collect::<Vec<_>>()
            .join(" ");
        let cid = add(
            &mut objects,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor {descriptor} 0 R /CIDToGIDMap /Identity /DW 500 /W [{widths}] >>"
            )
            .into_bytes(),
        );
        let unicode = add(
            &mut objects,
            stream("", &deflate(to_unicode(glyphs).as_bytes())),
        );
        let type0 = add(
            &mut objects,
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H \
                 /DescendantFonts [{cid} 0 R] /ToUnicode {unicode} 0 R >>"
            )
            .into_bytes(),
        );
        let _ = write!(font_refs, " /F{} {type0} 0 R", font.index());
    }

    let mut kids = Vec::new();
    for page in pages {
        let mut photos = String::new();
        for (i, (jpeg, side)) in page.images.iter().enumerate() {
            let mut body = format!(
                "<< /Type /XObject /Subtype /Image /Width {side} /Height {side} \
                 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                jpeg.len()
            )
            .into_bytes();
            body.extend_from_slice(jpeg);
            body.extend_from_slice(b"\nendstream");
            let id = add(&mut objects, body);
            let _ = write!(photos, " /I{i} {id} 0 R");
        }
        let width = page.width.unwrap_or(PAGE_W);
        let content = add(&mut objects, stream("", &deflate(page.ops.as_bytes())));
        let id = add(
            &mut objects,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {PAGE_H}] \
                 /Resources << /Font <<{font_refs} >> /XObject <<{photos} >> /ExtGState << /GA << /ca 0.22 >> >> >> \
                 /Contents {content} 0 R >>"
            )
            .into_bytes(),
        );
        kids.push(format!("{id} 0 R"));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        kids.len()
    )
    .into_bytes();

    let mut pdf = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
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
        "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    pdf.extend_from_slice(table.as_bytes());
    pdf
}

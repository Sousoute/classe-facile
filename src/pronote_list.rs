//! Lecture de « Liste des élèves par classe », le PDF imprimé par Pronote.
//!
//! Le tableau est lu par position : un nom long passe à la ligne sous
//! lui-même, une option aussi, et le texte brut du PDF mélange les deux.
//! Seuls le nom, le prénom et la classe sont gardés ; dates de naissance,
//! adresses, tuteurs et projets ne sortent jamais de ce fichier.

use crate::library::normalize;
use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Listed {
    pub(crate) last: String,
    pub(crate) first: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ListedClass {
    pub(crate) name: String,
    pub(crate) students: Vec<Listed>,
}

/// Un mot et sa place, en points depuis le haut à gauche de la page.
#[derive(Debug, Clone, Default)]
struct Word {
    page: u32,
    x: f64,
    y: f64,
    size: f64,
    text: String,
}

#[derive(Default)]
struct Words {
    page: u32,
    height: f64,
    /// Bord droit du dernier caractère du mot en cours.
    end: Option<f64>,
    words: Vec<Word>,
}

impl OutputDev for Words {
    fn begin_page(
        &mut self,
        page: u32,
        media: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        (self.page, self.height, self.end) = (page, media.ury, None);
        Ok(())
    }
    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        text: &str,
    ) -> Result<(), OutputError> {
        if text.trim().is_empty() {
            self.end = None;
            return Ok(());
        }
        let size = (trm.m11 * trm.m22).abs().sqrt() * font_size;
        let (x, y) = (trm.m31, self.height - trm.m32);
        let follows = self.end.is_some_and(|end| (x - end).abs() < size * 0.2)
            && self.words.last().is_some_and(|w| (w.y - y).abs() < 0.5);
        if !follows {
            self.words.push(Word {
                page: self.page,
                x,
                y,
                size,
                text: String::new(),
            });
        }
        if let Some(word) = self.words.last_mut() {
            word.text.push_str(text);
        }
        self.end = Some(x + width * size);
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Les classes d'un PDF ; `today` (AAAA-MM-JJ) écarte les élèves déjà partis.
pub(crate) fn read_pdf(bytes: &[u8], today: &str) -> Result<Vec<ListedClass>, String> {
    // La bibliothèque PDF peut paniquer sur un fichier mal formé.
    let words = std::panic::catch_unwind(|| -> Result<Vec<Word>, OutputError> {
        let mut doc = Document::load_mem(bytes)?;
        // Pronote interdit la copie, pas la lecture : le mot de passe est vide.
        if doc.is_encrypted() {
            doc.decrypt("")?;
        }
        let mut out = Words::default();
        pdf_extract::output_doc(&doc, &mut out)?;
        Ok(out.words)
    })
    .map_err(|_| "PDF illisible".to_owned())?
    .map_err(|e| format!("PDF illisible ({e})"))?;
    parse(&words, today)
}

/// « 29/12/2011 » → « 2011-12-29 ».
fn iso_date(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split('/').collect();
    let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    match parts[..] {
        [d, m, y] if digits(d, 2) && digits(m, 2) && digits(y, 4) => Some(format!("{y}-{m}-{d}")),
        _ => None,
    }
}

/// « DE LA TOUR Jean Paul » : le nom est en capitales, le prénom suit.
fn split_name(words: &[String]) -> Listed {
    let first = words
        .iter()
        .skip(1)
        .position(|w| w.chars().any(char::is_lowercase))
        .map_or(words.len(), |i| i + 1);
    Listed {
        last: words[..first].join(" "),
        first: words[first..].join(" "),
    }
}

/// Un tableau : son en-tête et les lignes qui le suivent sur la page.
struct Table {
    page: u32,
    /// Ligne d'en-tête et ligne du titre (la classe) au-dessus.
    header: f64,
    title: Option<(f64, String)>,
    born: f64,
    columns: Option<(f64, f64)>,
}

fn tables(words: &[Word]) -> Vec<Table> {
    let mut tables = Vec::new();
    for head in words.iter().filter(|w| normalize(&w.text) == "eleve") {
        let on_line = |name: &str| {
            words
                .iter()
                .filter(|w| w.page == head.page && (w.y - head.y).abs() < 2.0)
                .find(|w| normalize(&w.text) == name)
                .map(|w| w.x)
        };
        let Some(born) = on_line("ne e") else {
            continue;
        };
        // Le titre : la ligne la plus proche au-dessus de l'en-tête.
        let above =
            |w: &&Word| w.page == head.page && w.y < head.y - 3.0 && w.y > head.y - 4.0 * head.size;
        let line = words
            .iter()
            .filter(above)
            .map(|w| w.y)
            .fold(f64::MIN, f64::max);
        let mut title: Vec<&Word> = words
            .iter()
            .filter(above)
            .filter(|w| (w.y - line).abs() < 1.0)
            .collect();
        title.sort_by(|a, b| a.x.total_cmp(&b.x));
        let name = title
            .iter()
            .map(|w| w.text.as_str())
            .take_while(|t| !t.starts_with('('))
            .collect::<Vec<_>>()
            .join(" ");
        tables.push(Table {
            page: head.page,
            header: head.y,
            title: (!name.is_empty()).then_some((line, name)),
            born,
            columns: on_line("entree").zip(on_line("sortie")),
        });
    }
    tables.sort_by(|a, b| (a.page, a.header).partial_cmp(&(b.page, b.header)).unwrap());
    tables
}

fn parse(words: &[Word], today: &str) -> Result<Vec<ListedClass>, String> {
    let tables = tables(words);
    if tables.is_empty() {
        return Err(
            "ce n’est pas une liste d’élèves de Pronote avec les colonnes « Élève » et \
             « Né(e) le »"
                .into(),
        );
    }
    let mut classes: Vec<ListedClass> = Vec::new();
    for (i, table) in tables.iter().enumerate() {
        match &table.title {
            Some((_, name)) => {
                if classes.last().is_none_or(|c| &c.name != name) {
                    classes.push(ListedClass {
                        name: name.clone(),
                        ..Default::default()
                    });
                }
            }
            // Suite d'une classe sur la page suivante, sans titre répété.
            None if !classes.is_empty() => {}
            None => return Err("le nom de la classe manque au-dessus du tableau".into()),
        }
        let bottom = tables
            .get(i + 1)
            .filter(|next| next.page == table.page)
            .map_or(f64::MAX, |next| {
                next.title.as_ref().map_or(next.header, |(y, _)| *y)
            });
        let body: Vec<&Word> = words
            .iter()
            .filter(|w| w.page == table.page && w.y > table.header + 2.0 && w.y < bottom - 1.0)
            .collect();
        let births: Vec<&&Word> = body
            .iter()
            .filter(|w| iso_date(&w.text).is_some() && (w.x - table.born).abs() < 40.0)
            .collect();
        let left = births.iter().map(|w| w.x).fold(f64::MAX, f64::min);
        let mut rows: Vec<f64> = births.iter().map(|w| w.y).collect();
        rows.sort_by(f64::total_cmp);
        for (r, &row) in rows.iter().enumerate() {
            let next = rows.get(r + 1).copied().unwrap_or(f64::MAX);
            let mut cell: Vec<&&Word> = body
                .iter()
                .filter(|w| w.x < left - 1.0 && w.y > row - 1.0 && w.y < next - 1.0)
                .collect();
            cell.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
            // Les lignes d'un nom se touchent : au-delà, c'est le bas de page.
            let mut last = row;
            let name: Vec<String> = cell
                .into_iter()
                .take_while(|w| {
                    let near = w.y - last < 1.6 * w.size;
                    last = w.y;
                    near
                })
                .map(|w| w.text.clone())
                .collect();
            let gone = table.columns.is_some_and(|(entry, exit)| {
                body.iter()
                    .filter(|w| (w.y - row).abs() < 1.0 && w.x > left + 1.0)
                    .filter(|w| (w.x - exit).abs() < (w.x - entry).abs())
                    .filter_map(|w| iso_date(&w.text))
                    .any(|date| date.as_str() <= today)
            });
            if !name.is_empty()
                && !gone
                && let Some(class) = classes.last_mut()
            {
                class.students.push(split_name(&name));
            }
        }
    }
    classes.retain(|c| !c.students.is_empty());
    if classes.is_empty() {
        return Err("aucun élève trouvé dans ce PDF".into());
    }
    Ok(classes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(words: &mut Vec<Word>, page: u32, y: f64, cells: &[(f64, &str)]) {
        for (x, text) in cells {
            let mut x = *x;
            for part in text.split(' ') {
                words.push(Word {
                    page,
                    x,
                    y,
                    size: 7.0,
                    text: part.into(),
                });
                x += part.len() as f64 * 4.0 + 2.0;
            }
        }
    }
    fn header(words: &mut Vec<Word>, page: u32, y: f64, title: &str) {
        if !title.is_empty() {
            line(words, page, y - 11.0, &[(29.0, title)]);
        }
        let cells = [
            (54.0, "Élève"),
            (110.0, "Né(e) le"),
            (231.0, "Entrée"),
            (275.0, "Sortie"),
            (430.0, "Options"),
        ];
        line(words, page, y, &cells);
    }
    fn listed(last: &str, first: &str) -> Listed {
        Listed {
            last: last.into(),
            first: first.into(),
        }
    }

    #[test]
    fn noms_sur_deux_lignes_options_et_departs() {
        let mut w = Vec::new();
        line(&mut w, 1, 29.0, &[(29.0, "CLG DES TILLEULS")]);
        header(&mut w, 1, 78.0, "3A (Trimestre 2)");
        let born = (103.0, "01/02/2012");
        let entry = (222.0, "01/09/2026");
        line(
            &mut w,
            1,
            89.0,
            &[(29.0, "MARTIN Léa"), born, entry, (440.0, "SECTION FOOT")],
        );
        // Une option qui passe à la ligne n'est pas un nom.
        line(&mut w, 1, 97.0, &[(440.0, "LCA LATIN")]);
        line(&mut w, 1, 108.0, &[(29.0, "DUPONT"), born, entry]);
        line(&mut w, 1, 116.0, &[(29.0, "Marie-Sarah")]);
        line(&mut w, 1, 127.0, &[(29.0, "DE LA"), born, entry]);
        line(&mut w, 1, 135.0, &[(29.0, "TOUR Jean Paul")]);
        line(
            &mut w,
            1,
            146.0,
            &[(29.0, "PARTI Tom"), born, entry, (266.0, "15/11/2026")],
        );
        line(
            &mut w,
            1,
            157.0,
            &[(29.0, "BIENTÔT Zoé"), born, entry, (266.0, "03/07/2027")],
        );
        header(&mut w, 1, 200.0, "3B (Trimestre 2)");
        line(&mut w, 1, 211.0, &[(29.0, "PETIT Noé"), born, entry]);
        line(&mut w, 1, 800.0, &[(29.0, "Page 1")]);
        // La classe continue sur la page suivante, sans titre.
        header(&mut w, 2, 40.0, "");
        line(&mut w, 2, 51.0, &[(29.0, "ROUX Inès"), born, entry]);

        let classes = parse(&w, "2026-12-28").unwrap();
        assert_eq!(classes.len(), 2);
        assert_eq!(classes[0].name, "3A");
        assert_eq!(
            classes[0].students,
            [
                listed("MARTIN", "Léa"),
                listed("DUPONT", "Marie-Sarah"),
                listed("DE LA TOUR", "Jean Paul"),
                listed("BIENTÔT", "Zoé"),
            ]
        );
        assert_eq!(classes[1].name, "3B");
        assert_eq!(
            classes[1].students,
            [listed("PETIT", "Noé"), listed("ROUX", "Inès")]
        );
    }

    #[test]
    fn un_autre_document_est_refuse() {
        let mut w = Vec::new();
        line(&mut w, 1, 40.0, &[(29.0, "Bulletin du trimestre 2")]);
        assert!(parse(&w, "2026-12-28").is_err());
    }

    /// Un vrai export : `CF_LISTE=liste.pdf cargo test vrai_export -- --ignored
    /// --nocapture`. N'affiche que des effectifs, jamais de nom.
    #[test]
    #[ignore]
    fn vrai_export() {
        let bytes = std::fs::read(std::env::var("CF_LISTE").unwrap()).unwrap();
        for class in read_pdf(&bytes, &crate::library::today()).unwrap() {
            let odd = class
                .students
                .iter()
                .filter(|s| s.first.is_empty() || s.last.chars().any(char::is_lowercase))
                .count();
            let long = class.students.iter().filter(|s| s.last.contains(' '));
            println!(
                "{} : {} élèves, {odd} à vérifier, {} noms composés",
                class.name,
                class.students.len(),
                long.count()
            );
        }
    }
}

//! Bibliothèque de la classe : les livres (du rallye lecture ou non), leurs
//! exemplaires, et les prêts aux élèves.
//!
//! La bibliothèque est commune à toutes les classes : ce sont les mêmes livres
//! physiques. Chaque prêt garde le nom de l'élève et de sa classe tels qu'ils
//! étaient au moment du prêt : l'historique reste lisible même si l'élève est
//! supprimé ou change de classe l'année suivante.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Library {
    #[serde(default)]
    pub(crate) books: Vec<Book>,
    #[serde(default)]
    pub(crate) loans: Vec<Loan>,
    #[serde(default = "first_id")]
    pub(crate) next_id: u64,
    /// Durée d'un prêt, en jours.
    #[serde(default = "default_loan_days")]
    pub(crate) loan_days: u32,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            books: vec![],
            loans: vec![],
            next_id: first_id(),
            loan_days: default_loan_days(),
        }
    }
}

fn first_id() -> u64 {
    1
}
fn default_loan_days() -> u32 {
    21
}
fn one() -> u32 {
    1
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct Book {
    pub(crate) id: u64,
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) isbn: String,
    #[serde(default)]
    pub(crate) cover: Option<String>,
    /// Nombre d'exemplaires possédés.
    #[serde(default = "one")]
    pub(crate) copies: u32,
    /// Livre du rallye lecture.
    #[serde(default)]
    pub(crate) rally: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) note: String,
    /// Étiquettes libres, en pratique les classes : « 6C », « 5e », « Rallye 6e »…
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
}

impl Book {
    pub(crate) fn has_tag(&self, tag: &str) -> bool {
        let key = normalize(tag);
        self.tags.iter().any(|t| normalize(t) == key)
    }
}

/// Le titre sans l'indication de jeu : « Le Petit Prince — Jeu A » donne
/// « Le Petit Prince ».
pub(crate) fn base_title(title: &str) -> &str {
    title
        .split_once(" — ")
        .map_or(title, |(base, _)| base)
        .trim()
}

/// Une étiquette propre : espaces réduits, 30 caractères au plus.
pub(crate) fn clean_tag(tag: &str) -> String {
    tag.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(30)
        .collect()
}

/// Ajoute l'étiquette si elle n'y est pas déjà (sans tenir compte des
/// majuscules ni des accents). Rend `true` si elle a été ajoutée.
pub(crate) fn add_tag(tags: &mut Vec<String>, tag: &str) -> bool {
    let tag = clean_tag(tag);
    let key = normalize(&tag);
    if key.is_empty() || tags.iter().any(|t| normalize(t) == key) {
        return false;
    }
    tags.push(tag);
    true
}

/// Ordre d'affichage des étiquettes : les nombres selon leur valeur
/// (« 6A » avant « 10A »), puis l'alphabet.
pub(crate) fn tag_order(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| {
        let s = normalize(s);
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        (
            digits.parse::<u32>().unwrap_or(u32::MAX),
            s[digits.len()..].to_owned(),
        )
    };
    key(a).cmp(&key(b))
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct Loan {
    pub(crate) id: u64,
    pub(crate) book_id: u64,
    pub(crate) student_id: u64,
    pub(crate) student_name: String,
    pub(crate) class_name: String,
    /// Dates au format AAAA-MM-JJ.
    pub(crate) out: String,
    pub(crate) due: String,
    #[serde(default)]
    pub(crate) back: Option<String>,
}

impl Loan {
    pub(crate) fn is_open(&self) -> bool {
        self.back.is_none()
    }
    /// Jours de retard (0 si dans les temps ou rendu).
    pub(crate) fn days_late(&self, today: &str) -> i64 {
        match (self.is_open(), parse_date(&self.due), parse_date(today)) {
            (true, Some(due), Some(today)) => (today - due).max(0),
            _ => 0,
        }
    }
}

/// Livres affichés : tous, ceux d'une étiquette, ou ceux sans étiquette.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub(crate) enum TagFilter {
    #[default]
    All,
    Untagged,
    Tag(String),
}

/// Étiquettes existantes, puis noms des classes qui n'en sont pas encore,
/// sans doublon et dans l'ordre d'affichage.
pub(crate) fn tag_suggestions<'a>(
    existing: impl IntoIterator<Item = &'a str>,
    classes: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for tag in existing.into_iter().chain(classes) {
        add_tag(&mut all, tag);
    }
    all.sort_by(|a, b| tag_order(a, b));
    all
}

/// Rangs des classes dont le livre porte l'étiquette : son jeu leur est réservé.
pub(crate) fn reserved_classes(book: &Book, classes: &[String]) -> Vec<usize> {
    classes
        .iter()
        .enumerate()
        .filter(|(_, name)| book.has_tag(name))
        .map(|(i, _)| i)
        .collect()
}

pub(crate) struct Borrower<'a> {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) class_name: &'a str,
}

impl Library {
    /// Toutes les étiquettes, avec le nombre de livres de chacune, triées.
    pub(crate) fn tags(&self) -> Vec<(String, usize)> {
        let mut tags: Vec<(String, usize)> = Vec::new();
        for tag in self.books.iter().flat_map(|b| &b.tags) {
            let key = normalize(tag);
            match tags.iter_mut().find(|(t, _)| normalize(t) == key) {
                Some((_, count)) => *count += 1,
                None => tags.push((tag.clone(), 1)),
            }
        }
        tags.sort_by(|a, b| tag_order(&a.0, &b.0));
        tags
    }

    /// Pose (`on`) ou retire l'étiquette sur ces livres. Rend le nombre de
    /// livres changés.
    pub(crate) fn tag_books(&mut self, ids: &[u64], tag: &str, on: bool) -> usize {
        let key = normalize(tag);
        let mut changed = 0;
        for book in self.books.iter_mut().filter(|b| ids.contains(&b.id)) {
            let before = book.tags.len();
            if on {
                add_tag(&mut book.tags, tag);
            } else {
                book.tags.retain(|t| normalize(t) != key);
            }
            changed += usize::from(book.tags.len() != before);
        }
        changed
    }

    /// Renomme l'étiquette sur tous les livres (« 6C » devient « 5C » à la
    /// rentrée) ; fusionne si la nouvelle existe déjà.
    pub(crate) fn rename_tag(&mut self, old: &str, new: &str) {
        let (old_key, new) = (normalize(old), clean_tag(new));
        if normalize(&new).is_empty() {
            return;
        }
        for book in &mut self.books {
            if let Some(i) = book.tags.iter().position(|t| normalize(t) == old_key) {
                book.tags.remove(i);
                if !book.has_tag(&new) {
                    book.tags.insert(i, new.clone());
                }
            }
        }
    }

    /// Dédouble les livres en deux jeux séparés : la fiche existante devient
    /// « Titre — Jeu A » (avec ses prêts), une copie « Titre — Jeu B » est créée
    /// avec la même couverture, le même auteur, le même nombre d'exemplaires.
    /// Chaque fiche reçoit l'étiquette de son jeu. Les étiquettes pour
    /// lesquelles `drop_on_copy` répond oui (les classes) ne passent pas sur la
    /// copie : le second jeu va à d'autres classes. Un livre déjà dédoublé est
    /// laissé tel quel. Rend les identifiants des fiches créées.
    pub(crate) fn split_sets(
        &mut self,
        ids: &[u64],
        first: &str,
        second: &str,
        drop_on_copy: impl Fn(&str) -> bool,
    ) -> Vec<u64> {
        let (first, second) = (clean_tag(first), clean_tag(second));
        if normalize(&first).is_empty()
            || normalize(&second).is_empty()
            || normalize(&first) == normalize(&second)
        {
            return vec![];
        }
        let mut created = Vec::new();
        for id in ids {
            let Some(book) = self.book(*id).cloned() else {
                continue;
            };
            let base = base_title(&book.title).to_owned();
            let second_title = format!("{base} — {second}");
            if self
                .books
                .iter()
                .any(|b| normalize(&b.title) == normalize(&second_title))
            {
                continue;
            }
            let mut copy = book.clone();
            copy.title = second_title;
            copy.tags
                .retain(|t| !drop_on_copy(t) && normalize(t) != normalize(&first));
            add_tag(&mut copy.tags, &second);
            if let Some(original) = self.books.iter_mut().find(|b| b.id == *id) {
                original.title = format!("{base} — {first}");
                add_tag(&mut original.tags, &first);
            }
            created.push(self.add_book(copy));
        }
        created
    }

    /// Livres qui répondent à la recherche (titre, auteur, ISBN, étiquettes)
    /// et au filtre, par ordre alphabétique.
    pub(crate) fn shown_books(&self, search: &str, filter: &TagFilter) -> Vec<&Book> {
        let query = normalize(search);
        let mut books: Vec<&Book> = self
            .books
            .iter()
            .filter(|b| {
                query.is_empty()
                    || normalize(&format!(
                        "{} {} {} {}",
                        b.title,
                        b.author,
                        b.isbn,
                        b.tags.join(" ")
                    ))
                    .contains(&query)
            })
            .filter(|b| match filter {
                TagFilter::All => true,
                TagFilter::Untagged => b.tags.is_empty(),
                TagFilter::Tag(tag) => b.has_tag(tag),
            })
            .collect();
        books.sort_by_key(|b| normalize(&b.title));
        books
    }

    pub(crate) fn untagged(&self) -> usize {
        self.books.iter().filter(|b| b.tags.is_empty()).count()
    }

    /// Prêts en cours (`open`, les plus anciennes échéances d'abord, donc les
    /// retards en tête) ou rendus (les plus récents d'abord), filtrés par
    /// élève, classe ou titre.
    pub(crate) fn find_loans(&self, search: &str, open: bool) -> Vec<&Loan> {
        let query = normalize(search);
        let mut loans: Vec<&Loan> = self
            .loans
            .iter()
            .filter(|l| l.is_open() == open)
            .filter(|l| {
                query.is_empty()
                    || normalize(&format!(
                        "{} {} {}",
                        l.student_name,
                        l.class_name,
                        self.book(l.book_id).map_or("", |b| b.title.as_str())
                    ))
                    .contains(&query)
            })
            .collect();
        if open {
            loans.sort_by(|a, b| a.due.cmp(&b.due));
        } else {
            loans.sort_by(|a, b| b.back.cmp(&a.back));
        }
        loans
    }

    /// Prêts rendus de ce livre, du plus ancien au plus récent.
    pub(crate) fn past_loans(&self, book_id: u64) -> Vec<&Loan> {
        self.loans
            .iter()
            .filter(|l| l.book_id == book_id && !l.is_open())
            .collect()
    }

    /// Enregistre une fiche : remplace le livre de même identifiant, ou
    /// l'ajoute. Jamais moins d'exemplaires que de livres prêtés. Rend
    /// l'identifiant du livre.
    pub(crate) fn save_book(&mut self, mut book: Book) -> u64 {
        let out = self.open_loans(book.id).count() as u32;
        book.copies = book.copies.max(out).max(1);
        match self
            .books
            .iter_mut()
            .find(|b| b.id == book.id && book.id != 0)
        {
            Some(existing) => {
                *existing = book;
                existing.id
            }
            None => self.add_book(book),
        }
    }

    pub(crate) fn remove_tag(&mut self, tag: &str) {
        let key = normalize(tag);
        for book in &mut self.books {
            book.tags.retain(|t| normalize(t) != key);
        }
    }

    pub(crate) fn book(&self, id: u64) -> Option<&Book> {
        self.books.iter().find(|b| b.id == id)
    }

    pub(crate) fn open_loans(&self, book_id: u64) -> impl Iterator<Item = &Loan> {
        self.loans
            .iter()
            .filter(move |l| l.book_id == book_id && l.is_open())
    }

    pub(crate) fn available(&self, book_id: u64) -> u32 {
        let copies = self.book(book_id).map_or(0, |b| b.copies);
        copies.saturating_sub(self.open_loans(book_id).count() as u32)
    }

    pub(crate) fn loans_of_student(&self, student_id: u64) -> impl Iterator<Item = &Loan> {
        self.loans
            .iter()
            .filter(move |l| l.student_id == student_id && l.is_open())
    }

    pub(crate) fn add_book(&mut self, mut book: Book) -> u64 {
        book.id = self.next_id;
        book.copies = book.copies.max(1);
        self.next_id += 1;
        self.books.push(book);
        self.next_id - 1
    }

    /// Prête un exemplaire. Refuse s'il n'en reste plus, ou si l'élève a déjà ce livre.
    pub(crate) fn lend(
        &mut self,
        book_id: u64,
        student: &Borrower,
        today: &str,
    ) -> Result<u64, String> {
        if self.book(book_id).is_none() {
            return Err("livre introuvable".into());
        }
        if self.open_loans(book_id).any(|l| l.student_id == student.id) {
            return Err(format!("{} a déjà ce livre", student.name));
        }
        if self.available(book_id) == 0 {
            return Err("plus aucun exemplaire disponible".into());
        }
        let due = parse_date(today)
            .map(|d| format_iso(d + self.loan_days as i64))
            .unwrap_or_else(|| today.to_owned());
        let id = self.next_id;
        self.next_id += 1;
        self.loans.push(Loan {
            id,
            book_id,
            student_id: student.id,
            student_name: student.name.clone(),
            class_name: student.class_name.to_owned(),
            out: today.to_owned(),
            due,
            back: None,
        });
        Ok(id)
    }

    pub(crate) fn give_back(&mut self, loan_id: u64, today: &str) {
        if let Some(loan) = self.loans.iter_mut().find(|l| l.id == loan_id) {
            loan.back = Some(today.to_owned());
        }
    }

    /// Supprime un livre et son historique. Refusé tant qu'un exemplaire est prêté.
    pub(crate) fn remove_book(&mut self, book_id: u64) -> Result<(), String> {
        let out = self.open_loans(book_id).count();
        if out > 0 {
            return Err(format!(
                "{out} exemplaire{} encore prêté{} : faites-le rendre d’abord",
                plural(out),
                plural(out)
            ));
        }
        self.books.retain(|b| b.id != book_id);
        self.loans.retain(|l| l.book_id != book_id);
        Ok(())
    }

    /// Ajoute les livres des QCM du rallye (titre et couverture) qui ne sont pas
    /// encore dans la bibliothèque. Rend le nombre de livres ajoutés.
    pub(crate) fn import_rally<'a>(
        &mut self,
        quizzes: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    ) -> usize {
        let mut added = 0;
        for (title, cover) in quizzes {
            let title = title.trim();
            if title.is_empty() {
                continue;
            }
            // « Le Petit Prince — Jeu A » et « — Jeu B » sont ce livre-là.
            let key = normalize(title);
            let mut found = false;
            for book in self
                .books
                .iter_mut()
                .filter(|b| normalize(base_title(&b.title)) == key)
            {
                found = true;
                book.rally = true;
                if book.cover.is_none() {
                    book.cover = cover.map(str::to_owned);
                }
            }
            if found {
                continue;
            }
            self.add_book(Book {
                title: title.to_owned(),
                cover: cover.map(str::to_owned),
                copies: 1,
                rally: true,
                ..Default::default()
            });
            added += 1;
        }
        added
    }
}

/// Pour comparer des titres : minuscules, sans accents ni ponctuation.
pub(crate) fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

// ── Dates (sans dépendance) : jours depuis le 1er janvier 1970 ──────────────

/// Algorithme de Howard Hinnant.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub(crate) fn parse_date(iso: &str) -> Option<i64> {
    let mut parts = iso.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days_from_civil(y, m, d))
}

pub(crate) fn format_iso(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// « jeudi 11 décembre » : la date du jour en toutes lettres.
pub(crate) fn long_date(iso: &str) -> String {
    const DAYS: [&str; 7] = [
        "jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi",
    ];
    const MONTHS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let Some(days) = parse_date(iso) else {
        return String::new();
    };
    let (_, m, d) = civil_from_days(days);
    // Le 1er janvier 1970 était un jeudi.
    let weekday = DAYS[days.rem_euclid(7) as usize];
    let day = if d == 1 {
        "1er".to_string()
    } else {
        d.to_string()
    };
    format!("{weekday} {day} {}", MONTHS[(m - 1) as usize])
}

/// Date du jour (heure de Paris approchée : UTC + 1 h, + 2 h en été).
pub(crate) fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    let utc_day = secs.div_euclid(86_400);
    let (_, m, _) = civil_from_days(utc_day);
    let offset = if (4..=10).contains(&m) { 7_200 } else { 3_600 };
    format_iso((secs + offset).div_euclid(86_400))
}

/// « 2026-12-06 » → « 06/12/2026 ».
pub(crate) fn display_date(iso: &str) -> String {
    match parse_date(iso).map(civil_from_days) {
        Some((y, m, d)) => format!("{d:02}/{m:02}/{y}"),
        None => iso.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_en_toutes_lettres() {
        assert_eq!(long_date("2026-12-11"), "vendredi 11 décembre");
        assert_eq!(long_date("2027-01-01"), "vendredi 1er janvier");
        assert_eq!(long_date("2026-12-14"), "lundi 14 décembre");
    }

    fn lea() -> Borrower<'static> {
        Borrower {
            id: 7,
            name: "Léa Martin".into(),
            class_name: "6e A",
        }
    }

    #[test]
    fn dates_round_trip_and_count_days() {
        for iso in ["1970-01-01", "2024-02-29", "2026-12-06", "2027-03-01"] {
            assert_eq!(format_iso(parse_date(iso).unwrap()), iso);
        }
        assert_eq!(
            parse_date("2027-01-01").unwrap() - parse_date("2026-12-06").unwrap(),
            26
        );
        assert_eq!(display_date("2026-12-06"), "06/12/2026");
        assert!(parse_date("pas une date").is_none());
        assert_eq!(today().len(), 10);
    }

    #[test]
    fn lending_respects_copies_and_due_date() {
        let mut lib = Library::default();
        let book = lib.add_book(Book {
            title: "Contes du Japon".into(),
            copies: 2,
            ..Default::default()
        });
        let loan = lib.lend(book, &lea(), "2026-12-06").unwrap();
        assert_eq!(lib.loans[0].due, "2026-12-27", "3 semaines par défaut");
        assert_eq!(lib.available(book), 1);
        assert!(
            lib.lend(book, &lea(), "2026-12-06").is_err(),
            "déjà emprunté"
        );
        let other = Borrower {
            id: 8,
            name: "Rayan".into(),
            class_name: "6e A",
        };
        lib.lend(book, &other, "2026-12-06").unwrap();
        let third = Borrower {
            id: 9,
            name: "Nour".into(),
            class_name: "6e B",
        };
        assert!(
            lib.lend(book, &third, "2026-12-06").is_err(),
            "plus d'exemplaire"
        );
        assert_eq!(lib.loans[0].days_late("2027-01-02"), 6);
        lib.give_back(loan, "2027-01-02");
        assert_eq!(
            lib.loans[0].days_late("2027-01-10"),
            0,
            "rendu : plus de retard"
        );
        assert_eq!(lib.available(book), 1);
        assert!(
            lib.remove_book(book).is_err(),
            "un exemplaire est encore prêté"
        );
    }

    #[test]
    fn rally_books_are_imported_once_with_their_cover() {
        let mut lib = Library::default();
        lib.add_book(Book {
            title: "Les Contes du Japon".into(),
            ..Default::default()
        });
        let added = lib.import_rally([
            ("Les contes du Japon", Some("/c/japon.jpg")),
            ("Le Petit Prince", None),
            ("  ", None),
            ("Le petit prince !", None),
        ]);
        assert_eq!(added, 1);
        assert_eq!(lib.books.len(), 2);
        assert!(lib.books[0].rally);
        assert_eq!(lib.books[0].cover.as_deref(), Some("/c/japon.jpg"));
    }

    #[test]
    fn old_data_files_without_library_still_load() {
        let lib: Library = serde_json::from_str("{}").unwrap();
        assert_eq!(lib.loan_days, 21);
        assert_eq!(lib.next_id, 1);
    }

    #[test]
    fn tags_by_class() {
        let mut lib = Library::default();
        let a = lib.add_book(Book {
            title: "A".into(),
            ..Default::default()
        });
        let b = lib.add_book(Book {
            title: "B".into(),
            ..Default::default()
        });
        assert_eq!(lib.tag_books(&[a, b], " 6C ", true), 2);
        // Même étiquette à la casse près : pas de doublon.
        assert_eq!(lib.tag_books(&[a], "6c", true), 0);
        lib.tag_books(&[b], "10A", true);
        lib.tag_books(&[a], "5A", true);
        assert_eq!(
            lib.tags(),
            [("5A".into(), 1), ("6C".into(), 2), ("10A".into(), 1)]
        );
        assert!(lib.book(a).unwrap().has_tag("6C"));
        // À la rentrée, les 6C passent en 5C ; « 5A » fusionne avec un existant.
        lib.rename_tag("6c", "5C");
        lib.rename_tag("10A", "5A");
        assert_eq!(lib.book(a).unwrap().tags, ["5C", "5A"]);
        assert_eq!(lib.book(b).unwrap().tags, ["5C", "5A"]);
        assert_eq!(lib.tag_books(&[a, b], "5a", false), 2);
        lib.remove_tag("5C");
        assert!(lib.tags().is_empty());
        let mut tags = vec![];
        assert!(!add_tag(&mut tags, "   "));
        assert!(add_tag(&mut tags, "Rallye   6e"));
        assert_eq!(tags, ["Rallye 6e"]);
    }

    #[test]
    fn two_separate_sets() {
        let mut lib = Library::default();
        let prince = lib.add_book(Book {
            title: "Le Petit Prince".into(),
            author: "Saint-Exupéry".into(),
            cover: Some("/c.png".into()),
            copies: 15,
            tags: vec!["6e1".into(), "Rallye".into()],
            ..Default::default()
        });
        let horla = lib.add_book(Book {
            title: "Le Horla".into(),
            copies: 12,
            ..Default::default()
        });
        let student = Borrower {
            id: 9,
            name: "Léa".into(),
            class_name: "6e1",
        };
        lib.lend(prince, &student, "2026-12-01").unwrap();
        let created = lib.split_sets(&[prince, horla], "Jeu A", "Jeu B", |t| t == "6e1");
        assert_eq!(created.len(), 2);
        let a = lib.book(prince).unwrap().clone();
        let b = lib.book(created[0]).unwrap().clone();
        assert_eq!(a.title, "Le Petit Prince — Jeu A");
        assert_eq!(a.tags, ["6e1", "Rallye", "Jeu A"]);
        assert_eq!(b.title, "Le Petit Prince — Jeu B");
        // La copie garde couverture, auteur, exemplaires ; pas la classe.
        assert_eq!((b.author.as_str(), b.copies), ("Saint-Exupéry", 15));
        assert_eq!(b.cover.as_deref(), Some("/c.png"));
        assert_eq!(b.tags, ["Rallye", "Jeu B"]);
        // Le prêt reste sur le jeu A ; le jeu B est entièrement disponible.
        assert_eq!(lib.available(prince), 14);
        assert_eq!(lib.available(created[0]), 15);
        // Recommencer ne crée rien de plus.
        assert!(
            lib.split_sets(&[prince, created[0]], "Jeu A", "Jeu B", |_| false)
                .is_empty()
        );
        assert_eq!(lib.books.len(), 4);
        // L'import du rallye reconnaît les deux jeux : pas de troisième fiche.
        assert_eq!(lib.import_rally([("Le petit prince", None)]), 0);
        assert!(lib.book(created[0]).unwrap().rally);
        assert!(
            lib.split_sets(&[horla], "Jeu A", "jeu a", |_| false)
                .is_empty()
        );
    }

    #[test]
    fn recherche_et_filtre_des_livres() {
        let mut lib = Library::default();
        let zadig = lib.add_book(Book {
            title: "Zadig".into(),
            author: "Voltaire".into(),
            tags: vec!["5A".into()],
            ..Default::default()
        });
        lib.add_book(Book {
            title: "Émile et les détectives".into(),
            ..Default::default()
        });
        lib.add_book(Book {
            title: "Contes".into(),
            isbn: "978-2".into(),
            tags: vec!["6C".into()],
            ..Default::default()
        });
        let titles = |books: Vec<&Book>| books.iter().map(|b| b.title.clone()).collect::<Vec<_>>();
        assert_eq!(
            titles(lib.shown_books("", &TagFilter::All)),
            ["Contes", "Émile et les détectives", "Zadig"]
        );
        assert_eq!(
            titles(lib.shown_books("voltaire", &TagFilter::All)),
            ["Zadig"]
        );
        assert_eq!(titles(lib.shown_books("emile", &TagFilter::All)).len(), 1);
        assert_eq!(titles(lib.shown_books("6c", &TagFilter::All)), ["Contes"]);
        assert_eq!(
            titles(lib.shown_books("", &TagFilter::Tag("5a".into()))),
            ["Zadig"]
        );
        assert_eq!(
            titles(lib.shown_books("", &TagFilter::Untagged)),
            ["Émile et les détectives"]
        );
        assert_eq!(lib.untagged(), 1);
        assert_eq!(
            reserved_classes(lib.book(zadig).unwrap(), &["6C".into(), "5a".into()]),
            [1]
        );
    }

    #[test]
    fn prets_en_cours_et_rendus_tries_et_filtres() {
        let mut lib = Library::default();
        let book = lib.add_book(Book {
            title: "Zadig".into(),
            copies: 3,
            ..Default::default()
        });
        let borrower = |id, name: &str| Borrower {
            id,
            name: name.into(),
            class_name: "5A",
        };
        let first = lib.lend(book, &borrower(1, "Ana"), "2026-11-01").unwrap();
        lib.lend(book, &borrower(2, "Bob"), "2026-10-01").unwrap();
        let third = lib.lend(book, &borrower(3, "Chloé"), "2026-12-01").unwrap();
        lib.give_back(first, "2026-11-20");
        lib.give_back(third, "2026-12-05");
        let names = |loans: Vec<&Loan>| {
            loans
                .iter()
                .map(|l| l.student_name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(lib.find_loans("", true)), ["Bob"]);
        assert_eq!(names(lib.find_loans("", false)), ["Chloé", "Ana"]);
        assert_eq!(names(lib.find_loans("zadig ana", false)).len(), 0);
        assert_eq!(names(lib.find_loans("chloe", false)), ["Chloé"]);
        assert_eq!(names(lib.past_loans(book)), ["Ana", "Chloé"]);
    }

    #[test]
    fn enregistrer_une_fiche() {
        let mut lib = Library::default();
        let id = lib.save_book(Book {
            title: "Zadig".into(),
            copies: 0,
            ..Default::default()
        });
        assert_eq!(lib.book(id).unwrap().copies, 1);
        lib.save_book(Book {
            id,
            title: "Zadig".into(),
            copies: 2,
            ..Default::default()
        });
        lib.lend(id, &lea(), "2026-12-01").unwrap();
        // Modifiée : même fiche, mais pas moins d'exemplaires que de prêtés.
        let same = lib.save_book(Book {
            id,
            title: "Zadig ou la Destinée".into(),
            copies: 0,
            ..Default::default()
        });
        assert_eq!(same, id);
        assert_eq!(lib.books.len(), 1);
        assert_eq!(lib.book(id).unwrap().title, "Zadig ou la Destinée");
        assert_eq!(lib.book(id).unwrap().copies, 1);
    }

    #[test]
    fn suggestions_d_etiquettes() {
        assert_eq!(
            tag_suggestions(["6C", "Rallye"], ["10A", "6c", "5B"]),
            ["5B", "6C", "10A", "Rallye"]
        );
    }
}

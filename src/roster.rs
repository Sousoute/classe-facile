//! Liste du collège : tous les élèves, chacun avec un identifiant qui ne
//! change jamais. Elle vit dans un fichier du dossier partagé (Nextcloud),
//! écrit par le référent et lu par les collègues — et par Mosaïque.
//!
//! Le fichier ne contient que l'identifiant, le nom, le prénom, la classe et
//! le code affiché (« 3A001 »). Le code dit la place dans la classe cette
//! année et peut changer ; rien ne s'y rattache.
//!
//! Notes, commentaires et photos restent dans le fichier de chaque
//! professeur : une classe reliée reçoit les nouveaux élèves de la liste,
//! mais personne n'en est jamais retiré automatiquement.

use crate::library::{normalize, parse_date};
use crate::model::{Classroom, Data, Student, generate_access_code};
use crate::pronote_list::{Listed, ListedClass};
use crate::shared::{Expect, Source};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(crate) const FILE: &str = "classe-facile-eleves.json";
const TEACHERS: &str = "professeurs";
const FORMAT: u32 = 1;
/// Un élève parti est oublié au bout d'un an.
const KEEP_GONE_DAYS: i64 = 365;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct Entry {
    pub(crate) id: String,
    #[serde(rename = "nom")]
    pub(crate) last: String,
    #[serde(rename = "prenom")]
    pub(crate) first: String,
    /// Vide : l'élève n'est plus dans les listes importées.
    #[serde(rename = "classe")]
    pub(crate) class: String,
    #[serde(default)]
    pub(crate) code: String,
    /// Date du départ (AAAA-MM-JJ).
    #[serde(default, rename = "parti", skip_serializing_if = "String::is_empty")]
    pub(crate) gone: String,
}

impl Entry {
    fn key(&self) -> String {
        name_key(&self.last, &self.first)
    }
    /// « Léa MARTIN ».
    pub(crate) fn label(&self) -> String {
        format!("{} {}", self.first, self.last).trim().to_owned()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct Directory {
    pub(crate) format: u32,
    /// « 2026-2027 ».
    #[serde(rename = "annee")]
    pub(crate) year: String,
    #[serde(rename = "eleves")]
    pub(crate) students: Vec<Entry>,
}

/// Ce qu'un import change, à montrer avant d'écrire.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Changes {
    /// Classe et effectif, pour chaque liste importée.
    pub(crate) classes: Vec<(String, usize)>,
    pub(crate) added: usize,
    pub(crate) moved: Vec<String>,
    pub(crate) gone: Vec<String>,
    /// Un homonyme existe dans une classe qui n'est pas dans l'import.
    pub(crate) doubts: Vec<String>,
}

fn name_key(last: &str, first: &str) -> String {
    format!("{}|{}", normalize(last), normalize(first))
}

/// « 3e A », « 3ème A » et « 3A » désignent la même classe.
pub(crate) fn class_key(name: &str) -> String {
    let compact: String = normalize(name).split_whitespace().collect();
    if let Some(level) = compact.chars().next().filter(|c| ('3'..='6').contains(c)) {
        let rest = &compact[1..];
        for suffix in ["eme", "e"] {
            if let Some(end) = rest.strip_prefix(suffix).filter(|r| !r.is_empty()) {
                return format!("{level}{end}");
            }
        }
    }
    compact
}

/// Identifiant aléatoire (UUID version 4).
fn new_id() -> Result<String, String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| format!("identifiant impossible à créer ({e})"))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

impl Directory {
    pub(crate) fn get(&self, id: &str) -> Option<&Entry> {
        self.students.iter().find(|s| s.id == id)
    }

    pub(crate) fn of_class(&self, class: &str) -> impl Iterator<Item = &Entry> {
        let key = class_key(class);
        self.students
            .iter()
            .filter(move |s| !s.class.is_empty() && class_key(&s.class) == key)
    }

    /// Les classes et leur effectif, des 6e aux 3e.
    pub(crate) fn classes(&self) -> Vec<(String, usize)> {
        let mut classes: Vec<(String, usize)> = Vec::new();
        for s in self.students.iter().filter(|s| !s.class.is_empty()) {
            match classes.iter_mut().find(|(name, _)| *name == s.class) {
                Some((_, count)) => *count += 1,
                None => classes.push((s.class.clone(), 1)),
            }
        }
        classes.sort_by_key(|(name, _)| {
            let key = class_key(name);
            let level = key.chars().next().and_then(|c| c.to_digit(10)).unwrap_or(0);
            (std::cmp::Reverse(level), key)
        });
        classes
    }

    /// La liste après import. Un élève est reconnu à son nom : dans sa classe
    /// d'abord, sinon s'il a quitté une classe elle aussi importée, ou les
    /// listes. Dans le doute, il est ajouté et signalé, jamais confondu.
    pub(crate) fn import(
        &self,
        lists: &[ListedClass],
        year: &str,
        today: &str,
    ) -> Result<(Self, Changes), String> {
        let mut next = self.clone();
        (next.format, next.year) = (FORMAT, year.to_owned());
        if self.year != year {
            // Nouvelle année : plus personne n'est en classe tant que sa
            // nouvelle liste n'est pas importée ; l'identifiant, lui, reste.
            for s in next.students.iter_mut().filter(|s| !s.class.is_empty()) {
                s.class.clear();
                s.gone = today.to_owned();
            }
        }
        let imported: HashSet<String> = lists.iter().map(|l| class_key(&l.name)).collect();
        let mut used = vec![false; next.students.len()];
        let known = next.students.len();
        let mut waiting: Vec<(&str, &Listed)> = Vec::new();
        let mut changes = Changes::default();
        for list in lists {
            match changes.classes.iter_mut().find(|(n, _)| *n == list.name) {
                Some((_, count)) => *count += list.students.len(),
                None => changes
                    .classes
                    .push((list.name.clone(), list.students.len())),
            }
            let class = class_key(&list.name);
            for listed in &list.students {
                let key = name_key(&listed.last, &listed.first);
                let same = (0..known).find(|&i| {
                    let s = &next.students[i];
                    !used[i]
                        && !s.class.is_empty()
                        && class_key(&s.class) == class
                        && s.key() == key
                });
                match same {
                    Some(i) => {
                        used[i] = true;
                        next.students[i].class = list.name.clone();
                    }
                    None => waiting.push((&list.name, listed)),
                }
            }
        }
        for (class, listed) in waiting {
            let key = name_key(&listed.last, &listed.first);
            let homonyms: Vec<usize> = (0..known)
                .filter(|&i| !used[i] && next.students[i].key() == key)
                .collect();
            let free: Vec<usize> = homonyms
                .iter()
                .copied()
                .filter(|&i| {
                    let s = &next.students[i];
                    s.class.is_empty() || imported.contains(&class_key(&s.class))
                })
                .collect();
            if let ([i], 1) = (&free[..], homonyms.len()) {
                let s = &mut next.students[*i];
                used[*i] = true;
                changes.moved.push(if s.class.is_empty() {
                    format!("{} : {class}", s.label())
                } else {
                    format!("{} : {} → {class}", s.label(), s.class)
                });
                s.class = class.to_owned();
                s.gone.clear();
                continue;
            }
            let entry = Entry {
                id: new_id()?,
                last: listed.last.clone(),
                first: listed.first.clone(),
                class: class.to_owned(),
                ..Default::default()
            };
            if let Some(&i) = homonyms.first() {
                let other = &next.students[i].class;
                changes.doubts.push(if other.is_empty() {
                    format!(
                        "{} ({class}) : plusieurs anciens élèves du même nom",
                        entry.label()
                    )
                } else {
                    format!("{} ({class}) : même nom en {other}", entry.label())
                });
            }
            changes.added += 1;
            next.students.push(entry);
        }
        for (i, s) in next.students.iter_mut().enumerate().take(known) {
            if !used[i] && !s.class.is_empty() && imported.contains(&class_key(&s.class)) {
                changes.gone.push(format!("{} ({})", s.label(), s.class));
                s.class.clear();
                s.gone = today.to_owned();
            }
        }
        if let Some(now) = parse_date(today) {
            next.students
                .retain(|s| parse_date(&s.gone).is_none_or(|gone| now - gone <= KEEP_GONE_DAYS));
        }
        next.number();
        Ok((next, changes))
    }

    /// Range la liste et refait les codes affichés : « 3A001 ».
    fn number(&mut self) {
        self.students.sort_by_cached_key(|s| {
            let class = class_key(&s.class);
            (class, normalize(&s.last), normalize(&s.first), s.id.clone())
        });
        let (mut class, mut rank) = (String::new(), 0);
        for s in &mut self.students {
            let key = class_key(&s.class);
            if key != class {
                (class, rank) = (key, 0);
            }
            rank += 1;
            s.code = if s.class.is_empty() {
                String::new()
            } else {
                format!("{}{rank:03}", class.to_uppercase())
            };
        }
    }
}

/// Lit la liste partagée et sa version ; `None` s'il n'y en a pas encore.
pub(crate) fn read(source: &Source) -> Result<Option<(Directory, String)>, String> {
    let Some(file) = source.get(FILE)? else {
        return Ok(None);
    };
    let list: Directory = serde_json::from_slice(&file.bytes).map_err(|_| {
        "La liste partagée est illisible : elle est peut-être en cours de synchronisation."
            .to_owned()
    })?;
    if list.format > FORMAT {
        return Err(
            "La liste partagée vient d’une version plus récente de Classe Facile : \
             mettez l’application à jour."
                .into(),
        );
    }
    Ok(Some((list, file.version)))
}

/// Écrit la liste, sauf si quelqu'un l'a changée depuis `version`.
pub(crate) fn write(
    source: &Source,
    list: &Directory,
    version: Option<&str>,
) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    source.put(FILE, &json, Expect::Version(version))
}

/// Les classes d'un professeur : il les retrouve sur un autre ordinateur en
/// choisissant son nom. Un fichier par professeur, donc pas de conflit.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub(crate) struct Teacher {
    #[serde(rename = "nom")]
    pub(crate) name: String,
    #[serde(rename = "annee")]
    pub(crate) year: String,
    pub(crate) classes: Vec<String>,
}

fn teacher_file(name: &str) -> String {
    format!("{}.json", normalize(name).replace(' ', "-"))
}

pub(crate) fn teachers(source: &Source) -> Result<Vec<Teacher>, String> {
    let mut found: Vec<Teacher> = Vec::new();
    for file in source.list(TEACHERS)? {
        let Some(stored) = source.get(&format!("{TEACHERS}/{file}"))? else {
            continue;
        };
        if let Ok(teacher) = serde_json::from_slice::<Teacher>(&stored.bytes)
            // Ignore les copies « en conflit » que crée la synchronisation.
            && file == teacher_file(&teacher.name)
        {
            found.push(teacher);
        }
    }
    found.sort_by_cached_key(|t| normalize(&t.name));
    Ok(found)
}

pub(crate) fn write_teacher(source: &Source, teacher: &Teacher) -> Result<(), String> {
    if normalize(&teacher.name).is_empty() {
        return Ok(());
    }
    let json = serde_json::to_vec_pretty(teacher).map_err(|e| e.to_string())?;
    let name = format!("{TEACHERS}/{}", teacher_file(&teacher.name));
    source.put(&name, &json, Expect::Any)
}

/// Rapprochement d'une classe du professeur avec celle de la liste.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Match {
    /// Reconnus à leur nom : (élève du carnet, identifiant de la liste).
    pub(crate) known: Vec<(u64, String)>,
    /// Dans la liste seulement.
    pub(crate) missing: Vec<String>,
    /// Dans le carnet seulement, et qui ils sont dans la liste, si le
    /// professeur l'a dit.
    pub(crate) alone: Vec<(u64, Option<String>)>,
}

pub(crate) fn compare(list: &Directory, name: &str, class: &Classroom) -> Match {
    let mut free: Vec<&Entry> = list.of_class(name).collect();
    let mut found = Match::default();
    for s in &class.students {
        let key = name_key(&s.last, &s.first);
        match free.iter().position(|e| e.id == s.uid || e.key() == key) {
            Some(i) => found.known.push((s.id, free.remove(i).id.clone())),
            None => found.alone.push((s.id, None)),
        }
    }
    found.missing = free.iter().map(|e| e.id.clone()).collect();
    found
}

/// La classe du carnet qui porte ce nom et n'est encore reliée à rien.
pub(crate) fn same_name(data: &Data, name: &str) -> Option<usize> {
    let key = class_key(name);
    data.classes
        .iter()
        .position(|c| c.roster.is_empty() && class_key(&c.name) == key)
}

pub(crate) fn linked(data: &Data, list: &Directory, name: &str) -> bool {
    data.classes.iter().any(|c| {
        c.roster_year == list.year
            && !c.roster.is_empty()
            && class_key(&c.roster) == class_key(name)
    })
}

fn add_student(data: &mut Data, class: usize, entry: &Entry) {
    let id = data.next_student_id.max(1);
    data.next_student_id = id + 1;
    data.classes[class].students.push(Student {
        id,
        uid: entry.id.clone(),
        first: entry.first.clone(),
        last: entry.last.clone(),
        access_code: generate_access_code(),
        ..Default::default()
    });
}

/// Relie la classe `index` du carnet à celle de la liste : les élèves reconnus
/// gardent tout, les autres élèves de la liste sont ajoutés, personne n'est
/// retiré.
pub(crate) fn link(data: &mut Data, list: &Directory, name: &str, index: usize, found: &Match) {
    let mut taken: HashSet<&String> = HashSet::new();
    let chosen = found
        .alone
        .iter()
        .filter_map(|(s, id)| Some((s, id.as_ref()?)));
    for (student, id) in found.known.iter().map(|(s, id)| (s, id)).chain(chosen) {
        if taken.insert(id)
            && let Some(s) = data.classes[index]
                .students
                .iter_mut()
                .find(|s| s.id == *student)
        {
            s.uid = id.clone();
        }
    }
    for id in found.missing.iter().filter(|id| !taken.contains(id)) {
        if let Some(entry) = list.get(id) {
            add_student(data, index, entry);
        }
    }
    let class = &mut data.classes[index];
    class.roster = name.to_owned();
    class.roster_year = list.year.clone();
    class.roster_seen = list.of_class(name).map(|e| e.id.clone()).collect();
    data.sort_students();
}

/// Ajoute au carnet une classe de la liste, toute remplie.
pub(crate) fn add_class(data: &mut Data, list: &Directory, name: &str) {
    let mut class = Classroom::new(name.to_owned());
    class.bank.rewards = crate::bank::rewards_for(data.french);
    let found = compare(list, name, &class);
    data.classes.push(class);
    link(data, list, name, data.classes.len() - 1, &found);
}

/// Ajoute les élèves arrivés depuis la dernière fois dans les classes reliées.
/// Un élève déjà vu puis supprimé par le professeur ne revient pas.
pub(crate) fn sync(data: &mut Data, list: &Directory) -> Vec<String> {
    let mut news = Vec::new();
    for index in 0..data.classes.len() {
        let class = &data.classes[index];
        if class.roster.is_empty() || class.roster_year != list.year {
            continue;
        }
        let arrived: Vec<Entry> = list
            .of_class(&class.roster)
            .filter(|e| !class.roster_seen.contains(&e.id))
            .cloned()
            .collect();
        for entry in arrived {
            let class = &mut data.classes[index];
            class.roster_seen.push(entry.id.clone());
            if class.students.iter().any(|s| s.uid == entry.id) {
                continue;
            }
            // Déjà ajouté à la main avant l'arrivée de la nouvelle liste ?
            let by_hand = class
                .students
                .iter_mut()
                .find(|s| s.uid.is_empty() && name_key(&s.last, &s.first) == entry.key());
            if let Some(s) = by_hand {
                s.uid = entry.id;
                continue;
            }
            news.push(format!("{} ({})", entry.label(), data.classes[index].name));
            add_student(data, index, &entry);
        }
    }
    if !news.is_empty() {
        data.sort_students();
    }
    news
}

/// L'élève relié a-t-il quitté la classe d'après la liste ?
pub(crate) fn has_left(list: &Directory, class: &Classroom, student: &Student) -> bool {
    !student.uid.is_empty()
        && !class.roster.is_empty()
        && class.roster_year == list.year
        && list.of_class(&class.roster).all(|e| e.id != student.uid)
}

#[cfg(test)]
mod tests {
    use super::*;

    const YEAR: &str = "2026-2027";
    const DAY: &str = "2026-12-28";

    fn class(name: &str, students: &[(&str, &str)]) -> ListedClass {
        ListedClass {
            name: name.into(),
            students: students
                .iter()
                .map(|(last, first)| Listed {
                    last: (*last).into(),
                    first: (*first).into(),
                })
                .collect(),
        }
    }
    fn id(list: &Directory, last: &str) -> String {
        let found: Vec<_> = list.students.iter().filter(|s| s.last == last).collect();
        assert_eq!(found.len(), 1, "{last}");
        found[0].id.clone()
    }
    fn first() -> Directory {
        let lists = [
            class("3A", &[("MARTIN", "Léa"), ("ALI", "Tom")]),
            class("3B", &[("PETIT", "Noé")]),
        ];
        Directory::default().import(&lists, YEAR, DAY).unwrap().0
    }

    #[test]
    fn noms_de_classe_equivalents() {
        for name in ["3A", "3e A", "3ème A", "3 a"] {
            assert_eq!(class_key(name), "3a");
        }
        assert_eq!(class_key("6E"), "6e");
        assert_eq!(class_key("Groupe 2"), "groupe2");
    }

    #[test]
    fn codes_affiches_et_identifiants_uniques() {
        let list = first();
        let codes: Vec<_> = list
            .students
            .iter()
            .map(|s| (s.last.as_str(), s.code.as_str()))
            .collect();
        assert_eq!(
            codes,
            [("ALI", "3A001"), ("MARTIN", "3A002"), ("PETIT", "3B001")]
        );
        let ids: HashSet<_> = list.students.iter().map(|s| &s.id).collect();
        assert_eq!(ids.len(), 3);
        assert!(ids.iter().all(|id| id.len() == 36));
    }

    #[test]
    fn reimporter_la_meme_liste_ne_change_rien() {
        let list = first();
        let same = [class("3A", &[("Ali", "TOM"), ("MARTIN", "Lea")])];
        let (again, changes) = list.import(&same, YEAR, DAY).unwrap();
        assert_eq!(again, list);
        assert_eq!(
            (changes.added, changes.moved.len(), changes.gone.len()),
            (0, 0, 0)
        );
    }

    #[test]
    fn changement_de_classe_arrivee_et_depart_gardent_l_identifiant() {
        let list = first();
        let lists = [
            class("3A", &[("ALI", "Tom"), ("NEUF", "Adam")]),
            class("3B", &[("MARTIN", "Léa")]),
        ];
        let (next, changes) = list.import(&lists, YEAR, DAY).unwrap();
        assert_eq!(id(&next, "MARTIN"), id(&list, "MARTIN"));
        assert_eq!(changes.added, 1);
        assert_eq!(changes.moved, ["Léa MARTIN : 3A → 3B"]);
        assert_eq!(changes.gone, ["Noé PETIT (3B)"]);
        // Noé revient plus tard : même identifiant.
        let back = [class(
            "3A",
            &[("ALI", "Tom"), ("NEUF", "Adam"), ("PETIT", "Noé")],
        )];
        let (last, _) = next.import(&back, YEAR, DAY).unwrap();
        assert_eq!(id(&last, "PETIT"), id(&list, "PETIT"));
    }

    #[test]
    fn un_homonyme_d_une_autre_classe_n_est_jamais_confondu() {
        let list = first();
        let lists = [class("5C", &[("MARTIN", "Léa")])];
        let (next, changes) = list.import(&lists, YEAR, DAY).unwrap();
        assert_eq!(
            next.students.iter().filter(|s| s.last == "MARTIN").count(),
            2
        );
        assert_eq!(changes.doubts, ["Léa MARTIN (5C) : même nom en 3A"]);
    }

    #[test]
    fn nouvelle_annee_meme_identifiant_et_vieux_departs_oublies() {
        let list = Directory::default()
            .import(
                &[class("6C", &[("ROUX", "Inès"), ("VIEUX", "Paul")])],
                YEAR,
                DAY,
            )
            .unwrap()
            .0;
        let (next, _) = list
            .import(
                &[class("5B", &[("ROUX", "Inès")])],
                "2027-2028",
                "2027-09-03",
            )
            .unwrap();
        assert_eq!(id(&next, "ROUX"), id(&list, "ROUX"));
        assert_eq!(next.classes(), [("5B".to_owned(), 1)]);
        let (later, _) = next
            .import(
                &[class("5B", &[("ROUX", "Inès")])],
                "2028-2029",
                "2028-10-01",
            )
            .unwrap();
        assert!(later.students.iter().all(|s| s.last != "VIEUX"));
    }

    fn teacher() -> Data {
        let mut class = Classroom::new("3e A".into());
        class.students = vec![
            Student {
                id: 1,
                first: "Léa".into(),
                last: "Martin".into(),
                comment: "privé".into(),
                ..Default::default()
            },
            Student {
                id: 2,
                first: "Tommy".into(),
                last: "Ali".into(),
                ..Default::default()
            },
        ];
        Data {
            classes: vec![class],
            next_student_id: 3,
            ..Data::default()
        }
    }

    #[test]
    fn relier_une_classe_existante_garde_les_eleves_et_n_ajoute_que_les_absents() {
        let list = first();
        let mut data = teacher();
        assert_eq!(same_name(&data, "3A"), Some(0));
        let mut found = compare(&list, "3A", &data.classes[0]);
        assert_eq!(found.known, [(1, id(&list, "MARTIN"))]);
        assert_eq!(found.alone, [(2, None)]);
        assert_eq!(found.missing, [id(&list, "ALI")]);
        // « Tommy » est bien Tom.
        found.alone[0].1 = Some(id(&list, "ALI"));
        link(&mut data, &list, "3A", 0, &found);
        let students = &data.classes[0].students;
        assert_eq!(students.len(), 2);
        assert_eq!(students[0].comment, "privé");
        assert_eq!(students[1].uid, id(&list, "ALI"));
        assert!(linked(&data, &list, "3e A"));
    }

    #[test]
    fn les_arrivees_suivent_les_suppressions_restent() {
        let list = first();
        let mut data = Data::default();
        add_class(&mut data, &list, "3A");
        assert_eq!(data.classes[0].students.len(), 2);
        // Le professeur retire Tom : la liste ne le ramène pas.
        data.classes[0].students.retain(|s| s.last != "ALI");
        assert!(sync(&mut data, &list).is_empty());
        let lists = [class("3A", &[("ALI", "Tom"), ("NEUF", "Adam")])];
        let (next, _) = list.import(&lists, YEAR, DAY).unwrap();
        assert_eq!(sync(&mut data, &next), ["Adam NEUF (3A)"]);
        assert!(sync(&mut data, &next).is_empty());
        // Léa n'est plus en 3A : signalée, jamais retirée.
        let class = &data.classes[0];
        let lea = class.students.iter().find(|s| s.last == "MARTIN").unwrap();
        assert!(has_left(&next, class, lea));
    }

    #[test]
    fn une_classe_de_l_an_dernier_ne_recoit_pas_les_nouveaux() {
        let list = first();
        let mut data = Data::default();
        add_class(&mut data, &list, "3A");
        let (next, _) = list
            .import(
                &[class("3A", &[("AUTRE", "Eva")])],
                "2027-2028",
                "2027-09-03",
            )
            .unwrap();
        assert!(sync(&mut data, &next).is_empty());
        assert!(!linked(&data, &next, "3A"));
    }

    #[test]
    fn fichiers_du_dossier_partage() {
        let dir = std::env::temp_dir().join(format!("cf-liste-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = Source::Folder(dir.clone());
        assert_eq!(read(&source), Ok(None));
        let list = first();
        write(&source, &list, None).unwrap();
        let (again, version) = read(&source).unwrap().unwrap();
        assert_eq!(again, list);
        assert!(write(&source, &list, None).is_err(), "elle existe déjà");
        write(&source, &list, Some(&version)).unwrap();
        let me = Teacher {
            name: "M. Exemple".into(),
            year: YEAR.into(),
            classes: vec!["3A".into()],
        };
        write_teacher(&source, &me).unwrap();
        std::fs::write(
            dir.join("professeurs/m-exemple (conflicted copy).json"),
            serde_json::to_vec(&me).unwrap(),
        )
        .unwrap();
        assert_eq!(teachers(&source), Ok(vec![me]));
        std::fs::write(dir.join(FILE), r#"{"format":9,"annee":"","eleves":[]}"#).unwrap();
        assert!(read(&source).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            read(&source).is_err(),
            "dossier débranché : une erreur, pas une liste vide"
        );
    }
}

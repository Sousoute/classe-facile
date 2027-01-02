//! Données de l’application : classes, élèves, notes, plans, QCM.
//! Le fichier enregistré est la sérialisation de `Data`.

use serde::{Deserialize, Serialize};

mod grades;
mod migrate;
mod portal;
mod quiz;
mod seating;
#[cfg(test)]
mod tests;

pub(crate) use grades::*;
pub(crate) use migrate::*;
pub(crate) use portal::*;
pub(crate) use quiz::*;
pub(crate) use seating::*;

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Data {
    pub(crate) classes: Vec<Classroom>,
    pub(crate) active_class: usize,
    #[serde(default)]
    pub(crate) next_student_id: u64,
    #[serde(default = "default_quiz_id")]
    pub(crate) next_quiz_id: u64,
    /// Relance le portail QCM au démarrage s’il était ouvert à la fermeture.
    #[serde(default)]
    pub(crate) portal_enabled: bool,
    #[serde(default = "default_portal_port")]
    pub(crate) portal_port: u16,
    /// Voix d'accueil et annonce du prénom tiré par la roulette.
    #[serde(default = "default_true")]
    pub(crate) voice_enabled: bool,
    /// Phrase prononcée à l'ouverture (« Bienvenue, Madame Dupont »).
    #[serde(default = "default_welcome")]
    pub(crate) welcome_text: String,
    /// Bibliothèque commune à toutes les classes : livres et prêts.
    #[serde(default)]
    pub(crate) library: crate::library::Library,
    /// Modèles de grilles d'évaluation, communs à toutes les classes.
    #[serde(default = "crate::rubric::default_rubrics")]
    pub(crate) rubrics: Vec<crate::rubric::Rubric>,
    /// Textes de fluence de lecture, communs à toutes les classes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) fluency_texts: Vec<crate::fluency::FluencyText>,
    /// Évaluation diagnostique de 6e : les six épreuves, communes aux classes.
    #[serde(default = "crate::diagnostic::default_tasks")]
    pub(crate) diagnostic: Vec<crate::diagnostic::Task>,
    /// Nom du collège, en tête des bulletins souvenirs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) school_name: String,
    /// Ordre des élèves dans toutes les classes.
    #[serde(default)]
    pub(crate) student_order: StudentOrder,
    /// Thème sombre, gardé d'une séance à l'autre.
    #[serde(default)]
    pub(crate) dark_theme: bool,
    /// Couleur d'accent choisie (index dans `theme::ACCENTS`).
    #[serde(default)]
    pub(crate) accent: usize,
    /// Fond de la page d'accueil.
    #[serde(default)]
    pub(crate) backdrop: crate::backdrop::Backdrop,
    /// Carnet de notes : cases colorées selon la note.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sheet_colors: bool,
    /// Animations réduites (préférence d'accessibilité).
    #[serde(default)]
    pub(crate) reduce_motion: bool,
    /// Musique jouée en boucle dans l'onglet Banque (copie locale du fichier).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bank_music: Option<String>,
    #[serde(default = "default_true")]
    pub(crate) bank_music_on: bool,
    #[serde(default = "default_music_volume")]
    pub(crate) bank_music_volume: f32,
    /// Podium : musique et affichage des moyennes.
    #[serde(default)]
    pub(crate) podium: crate::podium::Settings,
    /// Dernière durée choisie pour le minuteur, en secondes.
    #[serde(default = "default_timer_seconds")]
    pub(crate) timer_seconds: u32,
    /// Petit carillon quand le minuteur arrive à zéro.
    #[serde(default = "default_true")]
    pub(crate) timer_sound: bool,
    /// Dossier où déposer chaque jour un profil complet (clé USB, dossier
    /// synchronisé). Propre à cet ordinateur : vidé à l'import d'un profil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) backup_folder: Option<String>,
    /// Module Français : bibliothèque, rallye lecture, fluence, diagnostic de
    /// 6e et évaluations nationales. Un fichier d'avant ce réglage le garde
    /// allumé ; une installation neuve démarre sans. L'éteindre masque ces
    /// outils sans effacer leurs données.
    #[serde(default = "default_true")]
    pub(crate) french: bool,
    /// Dossier où vit la liste des élèves du collège, quand elle ne passe pas
    /// par Nextcloud (`shared::Account`, gardé à part). Propre à cet ordinateur : vidé à l'import d'un profil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) roster_folder: Option<String>,
    /// Liste du collège gardée ici, tant qu'aucun dossier n'est choisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) directory: Option<crate::roster::Directory>,
    /// Nom du professeur : ses classes l'attendent sous ce nom.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) teacher: String,
    /// Version de Classe Facile qui a écrit le fichier (renseignée à
    /// l'enregistrement) : une version plus ancienne refuse de l'écraser.
    #[serde(default)]
    pub(crate) version: String,
}

fn default_timer_seconds() -> u32 {
    300
}

fn default_music_volume() -> f32 {
    0.5
}

/// Ordre des élèves : par nom de famille, par prénom, ou dans l'ordre où ils
/// ont été ajoutés.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum StudentOrder {
    #[default]
    Added,
    LastName,
    FirstName,
}

impl Data {
    /// Allume ou éteint le module Français. À l'allumage, les grilles de
    /// récitation et de lecture rejoignent les modèles si elles n'y sont pas.
    pub(crate) fn set_french(&mut self, on: bool) {
        self.french = on;
        if on {
            for rubric in crate::rubric::default_rubrics() {
                if !self.rubrics.iter().any(|r| r.name == rubric.name) {
                    self.rubrics.push(rubric);
                }
            }
        }
    }

    /// Range les élèves de toutes les classes selon `student_order`.
    pub(crate) fn sort_students(&mut self) {
        let order = self.student_order;
        for class in &mut self.classes {
            class.sort_students(order);
        }
    }
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Classroom {
    pub(crate) name: String,
    pub(crate) students: Vec<Student>,
    pub(crate) grades: Vec<Grade>,
    /// Hérité (≤ 1.1, références par position). Lu seulement par `migrate_data`,
    /// puis vidé ; toujours écrit pour qu’une version antérieure relise le fichier.
    #[serde(default, rename = "seats")]
    pub(crate) legacy_seats: Vec<Option<usize>>,
    #[serde(default = "default_class_icon")]
    pub(crate) icon: String,
    #[serde(default)]
    pub(crate) quizzes: Vec<Quiz>,
    #[serde(default)]
    pub(crate) plans: Vec<SeatingPlan>,
    #[serde(default)]
    pub(crate) current_plan: usize,
    #[serde(default)]
    pub(crate) periods: Vec<String>,
    #[serde(default)]
    pub(crate) appreciations: Vec<Appreciation>,
    #[serde(default)]
    pub(crate) quiz_folders: Vec<String>,
    #[serde(default)]
    pub(crate) wheel_excluded_ids: Vec<u64>,
    #[serde(default = "default_desk_id")]
    pub(crate) next_desk_id: u64,
    /// Banque de la classe : porte-monnaie, magasin, coffre.
    #[serde(default)]
    pub(crate) bank: crate::bank::Bank,
    /// Épreuves diagnostiques ouvertes aux élèves de la classe sur le portail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) diagnostic_open: Vec<crate::diagnostic::TaskKind>,
    /// Classe de la liste du collège à laquelle celle-ci est reliée, et son
    /// année scolaire. Vide : classe à part.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) roster: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) roster_year: String,
    /// Élèves de la liste déjà reçus : un élève supprimé ici ne revient pas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) roster_seen: Vec<String>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct Student {
    #[serde(default)]
    pub(crate) id: u64,
    /// Identifiant dans la liste du collège ; vide : élève à part.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) uid: String,
    pub(crate) first: String,
    pub(crate) last: String,
    #[serde(default)]
    pub(crate) photo: Option<String>,
    /// Code personnel saisi par l’élève sur le portail QCM.
    #[serde(default)]
    pub(crate) access_code: String,
    /// Prénom tel qu'il doit être prononcé par la voix (vide : le prénom écrit).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) spoken: String,
    /// Pas de photo de cet élève sur le podium projeté ou affiché.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) podium_no_photo: bool,
    /// Commentaire libre de l'enseignant (jamais montré aux élèves).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) comment: String,
    /// Livret scolaire (LSU) en PDF : le dossier de tous les bilans de
    /// l'élève depuis le CP. Un seul en principe ; les fichiers joints par
    /// période dans les versions 1.11 à 1.14 restent listés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lsu: Vec<LsuFile>,
    /// Bulletins trimestriels de l'année, avec les moyennes lues dedans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) bulletins: Vec<crate::bulletin::Bulletin>,
    /// Évaluations nationales (début de 6e) : français et mathématiques.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) national: Vec<crate::national::NationalEval>,
    /// Fluence de lecture : une passation par trimestre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) fluency: Vec<crate::fluency::Run>,
    /// Évaluation diagnostique de 6e : une copie par épreuve passée.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) diagnostic: Vec<crate::diagnostic::TaskResult>,
}
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub(crate) struct LsuFile {
    /// Hérité (1.11 à 1.14 : un LSU par période). Toujours écrit, vide,
    /// pour qu'une version antérieure relise le fichier.
    #[serde(default)]
    pub(crate) period: String,
    /// Copie du PDF gardée par l'application.
    pub(crate) path: String,
    /// Nom du fichier d'origine, pour l'afficher.
    pub(crate) name: String,
}
/// Joint le LSU de l'élève : il remplace le(s) précédent(s).
pub(crate) fn attach_lsu(files: &mut Vec<LsuFile>, file: LsuFile) {
    files.clear();
    files.push(file);
}
impl Student {
    /// Nom affiché : « MARTIN Léa » quand la classe est rangée par nom de
    /// famille (comme dans Pronote), « Léa Martin » sinon. Les deux parties
    /// sont rendues à part pour les écrans qui les affichent séparément.
    pub(crate) fn name_parts(&self, order: StudentOrder) -> (String, String) {
        let (first, last) = (self.first.trim(), self.last.trim());
        match order {
            StudentOrder::LastName => (last.to_uppercase(), first.to_owned()),
            _ => (first.to_owned(), last.to_owned()),
        }
    }

    pub(crate) fn display_name(&self, order: StudentOrder) -> String {
        let (a, b) = self.name_parts(order);
        format!("{a} {b}").trim().to_owned()
    }
}

/// Niveau d'une classe d'après son nom : « 6e A », « 6ème B », « 6A », « 601 »,
/// « Sixième 2 » donnent 6. `None` si le nom ne le dit pas.
pub(crate) fn school_year(name: &str) -> Option<u8> {
    let name = crate::library::normalize(name.trim());
    for (word, year) in [("sixi", 6), ("cinqui", 5), ("quatri", 4), ("troisi", 3)] {
        if name.starts_with(word) {
            return Some(year);
        }
    }
    let digits = name.chars().take_while(char::is_ascii_digit).count();
    let year = name.chars().next()?.to_digit(10)? as u8;
    // « 6 », « 6e », « 6A » ou « 601 » (niveau puis numéro de classe).
    ((3..=6).contains(&year) && (digits == 1 || digits == 3)).then_some(year)
}

impl Classroom {
    /// Niveau de la classe (6 pour une 6e), d'après son nom.
    pub(crate) fn school_year(&self) -> Option<u8> {
        school_year(&self.name)
    }

    /// Range les élèves. Tri stable, sans tenir compte des accents ni des
    /// majuscules ; « Ordre d'ajout » retrouve l'ordre de création.
    pub(crate) fn sort_students(&mut self, order: StudentOrder) {
        let key = |s: &str| crate::library::normalize(s);
        match order {
            StudentOrder::Added => self.students.sort_by_key(|s| s.id),
            StudentOrder::LastName => self
                .students
                .sort_by_cached_key(|s| (key(&s.last), key(&s.first), s.id)),
            StudentOrder::FirstName => self
                .students
                .sort_by_cached_key(|s| (key(&s.first), key(&s.last), s.id)),
        }
    }

    /// Renomme un onglet (période) partout : évaluations et appréciations.
    pub(crate) fn rename_period(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || old == new || self.periods.iter().any(|p| p == new) {
            return false;
        }
        for period in &mut self.periods {
            if period == old {
                *period = new.to_owned();
            }
        }
        for grade in &mut self.grades {
            if grade.period == old {
                grade.period = new.to_owned();
            }
        }
        for appreciation in &mut self.appreciations {
            if appreciation.period == old {
                appreciation.period = new.to_owned();
            }
        }
        true
    }
    /// Supprime un onglet vide (sans évaluation).
    pub(crate) fn remove_period(&mut self, name: &str) -> bool {
        if self.grades.iter().any(|g| g.period == name) {
            return false;
        }
        self.periods.retain(|p| p != name);
        self.appreciations.retain(|a| a.period != name);
        true
    }
    pub(crate) fn appreciation_for(&self, student_id: u64, period: &str) -> Option<&Appreciation> {
        self.appreciations
            .iter()
            .find(|a| a.student_id == student_id && a.period == period)
    }
}
impl Default for Data {
    fn default() -> Self {
        Self {
            classes: vec![],
            active_class: 0,
            next_student_id: 1,
            next_quiz_id: default_quiz_id(),
            portal_enabled: false,
            portal_port: default_portal_port(),
            voice_enabled: true,
            welcome_text: default_welcome(),
            library: Default::default(),
            rubrics: crate::rubric::universal_rubrics(),
            fluency_texts: Vec::new(),
            diagnostic: crate::diagnostic::default_tasks(),
            school_name: String::new(),
            student_order: StudentOrder::Added,
            dark_theme: false,
            accent: 0,
            backdrop: Default::default(),
            sheet_colors: false,
            reduce_motion: false,
            bank_music: None,
            bank_music_on: true,
            bank_music_volume: default_music_volume(),
            podium: Default::default(),
            timer_seconds: default_timer_seconds(),
            timer_sound: true,
            backup_folder: None,
            french: false,
            roster_folder: None,
            directory: None,
            teacher: String::new(),
            version: String::new(),
        }
    }
}
pub(crate) fn default_quiz_id() -> u64 {
    1
}
pub(crate) fn default_true() -> bool {
    true
}
pub(crate) fn default_welcome() -> String {
    "Bienvenue.".into()
}
pub(crate) fn default_portal_port() -> u16 {
    8765
}
pub(crate) fn default_coefficient() -> f32 {
    1.0
}
pub(crate) fn default_period() -> String {
    "Trimestre 1".into()
}
pub(crate) fn default_class_icon() -> String {
    "📘".into()
}
pub(crate) fn default_desk_id() -> u64 {
    1
}
impl Classroom {
    pub(crate) fn new(name: String) -> Self {
        let primary_plan = SeatingPlan {
            name: "Plan principal".into(),
            rows: 4,
            columns: 6,
            legacy_seats: vec![],
            student_ids: vec![None; 24],
            desk_positions: vec![],
            desk_positions_initialized: true,
            desk_scale: None,
        };
        Self {
            name,
            students: vec![],
            grades: vec![],
            legacy_seats: vec![],
            icon: "📘".into(),
            quizzes: vec![],
            plans: vec![primary_plan],
            current_plan: 0,
            periods: vec![
                "Trimestre 1".into(),
                "Trimestre 2".into(),
                "Trimestre 3".into(),
            ],
            appreciations: vec![],
            quiz_folders: vec![],
            wheel_excluded_ids: vec![],
            next_desk_id: 1,
            bank: Default::default(),
            diagnostic_open: Vec::new(),
            roster: String::new(),
            roster_year: String::new(),
            roster_seen: Vec::new(),
        }
    }
}

pub(crate) fn remove_student_records(
    class: &mut Classroom,
    index: usize,
    clear_all_tokens: bool,
) -> Option<String> {
    if index >= class.students.len() {
        return None;
    }
    let removed = class.students.remove(index);
    let student_id = removed.id;
    let student_name = format!("{} {}", removed.first, removed.last);
    for grade in &mut class.grades {
        grade.scores_by_student_id.remove(&student_id);
        grade.rubric_choices.remove(&student_id);
        grade.marks.remove(&student_id);
    }
    for quiz in &mut class.quizzes {
        quiz.attempts
            .retain(|attempt| attempt.student_id != student_id);
    }
    class
        .appreciations
        .retain(|appreciation| appreciation.student_id != student_id);
    class.wheel_excluded_ids.retain(|&id| id != student_id);
    class.bank.forget_student(student_id);
    for plan in &mut class.plans {
        for id in &mut plan.student_ids {
            if *id == Some(student_id) {
                *id = None;
            }
        }
        for desk in &mut plan.desk_positions {
            if desk.student_id == student_id {
                desk.student_id = 0;
            }
        }
    }
    for quiz in &mut class.quizzes {
        for session in &mut quiz.sessions {
            session.results.retain(|result| {
                result.student_id != Some(student_id)
                    && !result.student.eq_ignore_ascii_case(&student_name)
            });
            if clear_all_tokens {
                session.tokens.clear();
            } else {
                session
                    .tokens
                    .retain(|(name, _)| !name.eq_ignore_ascii_case(&student_name));
            }
        }
    }
    removed.photo
}

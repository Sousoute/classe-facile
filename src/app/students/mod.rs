//! Écran « Mes élèves » : liste, fiche (création ou modification), pièces
//! jointes (LSU, bulletins) et suppression.
//!
//! La fiche ouverte et la suppression en attente désignent l'élève par son
//! identifiant, jamais par son rang : un tri, une suppression, « Annuler »
//! ou un changement de classe ne peuvent pas les reporter sur un autre élève.

use super::*;
use std::path::Path;

mod documents;
mod form;
mod list;

pub(crate) use documents::bulletin_summary;

/// Ce qu'on saisit dans la fiche élève.
#[derive(Default, Clone)]
pub(crate) struct StudentDraft {
    first: String,
    last: String,
    photo: Option<String>,
    spoken: String,
    comment: String,
    lsu: Vec<LsuFile>,
    bulletins: Vec<crate::bulletin::Bulletin>,
}

impl StudentDraft {
    fn of(student: &Student) -> Self {
        Self {
            first: student.first.clone(),
            last: student.last.clone(),
            photo: student.photo.clone(),
            spoken: student.spoken.clone(),
            comment: student.comment.clone(),
            lsu: student.lsu.clone(),
            bulletins: student.bulletins.clone(),
        }
    }
}

/// Fiche ouverte en haut de la page.
struct StudentForm {
    /// `None` : nouvel élève ; `Some(id)` : élève modifié.
    editing: Option<u64>,
    draft: StudentDraft,
    message: String,
}

/// État de la page, gardé d'une image à l'autre.
#[derive(Default)]
pub(crate) struct Students {
    search: String,
    form: Option<StudentForm>,
    /// Élève dont la suppression attend confirmation.
    delete_pending: Option<u64>,
}

impl Students {
    /// La classe change (sélecteur, suppression de classe, « Annuler ») : la
    /// fiche ouverte et la suppression en attente étaient pour l'autre classe.
    pub(crate) fn forget_class(&mut self) {
        self.form = None;
        self.delete_pending = None;
    }
}

/// Enregistre la fiche dans la classe : modifie l'élève `editing` ou ajoute
/// un élève d'identifiant `new_id`. Renvoie `true` si un élève a été ajouté.
fn save_student(
    class: &mut Classroom,
    editing: Option<u64>,
    draft: &StudentDraft,
    new_id: u64,
) -> Result<bool, &'static str> {
    let (first, last) = (draft.first.trim(), draft.last.trim());
    if first.is_empty() || last.is_empty() {
        return Err("Saisissez le prénom et le nom pour continuer.");
    }
    let (first, last) = (first.to_owned(), last.to_owned());
    let spoken = draft.spoken.trim().to_owned();
    let comment = draft.comment.trim().to_owned();
    match editing {
        Some(id) => {
            let student = class
                .students
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("Cette fiche n'existe plus (élève supprimé ou modification annulée).")?;
            student.first = first;
            student.last = last;
            student.photo = draft.photo.clone();
            student.spoken = spoken;
            student.comment = comment;
            student.lsu = draft.lsu.clone();
            student.bulletins = draft.bulletins.clone();
            Ok(false)
        }
        None => {
            class.students.push(Student {
                id: new_id,
                uid: String::new(),
                first,
                last,
                photo: draft.photo.clone(),
                access_code: generate_access_code(),
                podium_no_photo: false,
                spoken,
                comment,
                lsu: draft.lsu.clone(),
                bulletins: draft.bulletins.clone(),
                national: Vec::new(),
                fluency: Vec::new(),
                diagnostic: Vec::new(),
            });
            Ok(true)
        }
    }
}

impl ClasseFacileApp {
    /// Change l'ordre des élèves (toutes les classes) et l'enregistre.
    pub(crate) fn set_student_order(&mut self, order: StudentOrder) {
        self.push_undo_snapshot();
        self.data.student_order = order;
        self.data.sort_students();
        save(&self.data);
    }

    pub(crate) fn students_page(&mut self, ui: &mut egui::Ui) {
        let (class_name, count) = self
            .current()
            .map(|c| (c.name.clone(), c.students.len()))
            .unwrap_or_default();
        Self::heading(
            ui,
            "Mes élèves",
            &format!(
                "{class_name} · {count} élève{}",
                if count > 1 { "s" } else { "" }
            ),
        );
        ui.add_space(18.0);
        self.students_toolbar(ui);
        ui.add_space(12.0);
        if let Some(form) = &self.students.form {
            // Un historique de frappe par fiche : Ctrl+Z ne ramène pas le nom
            // d'un autre élève.
            let id = ("student_form", form.editing);
            ui.push_id(id, |ui| self.student_form(ui));
            ui.add_space(12.0);
        }
        self.student_list(ui);
        self.student_delete_window(ui);
    }

    /// Identifiant que recevra le prochain élève créé (pour nommer ses PDF).
    fn draft_student_id(&self, editing: Option<u64>) -> u64 {
        editing.unwrap_or(self.data.next_student_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class() -> Classroom {
        let mut class = Classroom::new("5e B".into());
        for (id, first, last) in [(1, "Inès", "Bernard"), (2, "Paul", "Arnaud")] {
            class.students.push(Student {
                id,
                first: first.into(),
                last: last.into(),
                ..Student::default()
            });
        }
        class
    }

    #[test]
    fn la_fiche_modifie_l_eleve_par_son_identifiant() {
        let mut class = class();
        let mut draft = StudentDraft::of(&class.students[1]);
        draft.comment = "  Lecture à voix haute à travailler ".into();
        // L'ordre a changé depuis l'ouverture de la fiche.
        class.students.reverse();
        assert_eq!(save_student(&mut class, Some(2), &draft, 99), Ok(false));
        let paul = class.students.iter().find(|s| s.id == 2).unwrap();
        assert_eq!(paul.comment, "Lecture à voix haute à travailler");
        let ines = class.students.iter().find(|s| s.id == 1).unwrap();
        assert_eq!((ines.first.as_str(), ines.comment.as_str()), ("Inès", ""));
    }

    #[test]
    fn une_fiche_dont_l_eleve_a_disparu_n_ecrase_personne() {
        let mut class = class();
        let mut draft = StudentDraft::of(&class.students[0]);
        draft.first = "Inès-Marie".into();
        // Fiche d'un élève d'une autre classe, ou supprimé entre-temps.
        assert!(save_student(&mut class, Some(7), &draft, 99).is_err());
        assert_eq!(class.students[0].first, "Inès");
        assert_eq!(class.students[1].first, "Paul");
    }

    #[test]
    fn nouvel_eleve_et_champs_obligatoires() {
        let mut class = class();
        let mut draft = StudentDraft {
            first: " Léa ".into(),
            ..StudentDraft::default()
        };
        assert!(save_student(&mut class, None, &draft, 3).is_err());
        draft.last = "Martin".into();
        assert_eq!(save_student(&mut class, None, &draft, 3), Ok(true));
        let lea = class.students.last().unwrap();
        assert_eq!((lea.id, lea.first.as_str()), (3, "Léa"));
        assert_eq!(lea.access_code.len(), crate::model::ACCESS_CODE_LEN);
    }
}

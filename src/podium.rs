//! Podium d'une période : les trois meilleures moyennes de la classe, ou les
//! trois plus grands progrès depuis la période précédente, et la
//! place de chacun sur les marches. Le dessin est partagé par l'écran
//! (`app::podium`) et l'affiche à imprimer (`report_pdf::podium`).

use crate::grading;
use crate::model::{Classroom, Grade};
use serde::{Deserialize, Serialize};

/// Réglages du podium, gardés d'un trimestre à l'autre.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct Settings {
    /// Moyennes écrites sur les marches. Non par défaut : le podium se
    /// projette devant la classe et l'affiche reste au mur.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) averages: bool,
    /// Points gagnés écrits sur les marches du podium des progrès. Oui par
    /// défaut : ils ne disent rien du niveau de l'élève.
    pub(crate) gains: bool,
    pub(crate) music_on: bool,
    /// Morceau de l'enseignant ; `None` : la marche de l'application.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) music: Option<String>,
    pub(crate) volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            averages: false,
            gains: true,
            music_on: true,
            music: None,
            volume: 0.7,
        }
    }
}

impl Settings {
    /// Le chiffre de chaque élève s'écrit-il sur sa marche ?
    pub(crate) fn figures(&self, progress: bool) -> bool {
        if progress { self.gains } else { self.averages }
    }
}

/// Or, argent, bronze : la face d'une marche, son dessus, puis son numéro.
pub(crate) const METALS: [[(u8, u8, u8); 3]; 3] = [
    [(236, 186, 72), (249, 217, 134), (146, 96, 10)],
    [(190, 199, 212), (223, 229, 238), (92, 104, 124)],
    [(212, 146, 98), (235, 184, 146), (122, 62, 24)],
];
/// Le décor, à l'écran comme sur l'affiche : haut et bas du ciel, sol, texte
/// secondaire.
pub(crate) const NIGHT: (u8, u8, u8) = (12, 18, 52);
pub(crate) const DUSK: (u8, u8, u8) = (62, 36, 98);
pub(crate) const FLOOR: (u8, u8, u8) = (30, 20, 58);
pub(crate) const SOFT: (u8, u8, u8) = (203, 198, 230);

/// Les étoiles : place dans le ciel et taille, en parts de la largeur et de
/// la hauteur. Aucune près du titre, où elle passerait pour un accent.
pub(crate) fn stars() -> impl Iterator<Item = (f32, f32, f32)> {
    (0..90u32)
        .map(|i| {
            (
                chance(i * 3 + 1000),
                0.72 * chance(i * 3 + 1001),
                0.0007 + 0.0012 * chance(i * 3 + 1002),
            )
        })
        .filter(|(x, y, _)| *y > 0.19 || (x - 0.5).abs() > 0.25)
}

/// Couleurs des feux d'artifice.
pub(crate) const SPARKS: [(u8, u8, u8); 6] = [
    (255, 205, 92),
    (255, 122, 104),
    (120, 214, 255),
    (186, 146, 255),
    (134, 240, 172),
    (255, 160, 216),
];

/// Encre posée sur les marches.
pub(crate) const STEP_INK: (u8, u8, u8) = (38, 28, 20);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Winner {
    pub(crate) id: u64,
    /// 1, 2 ou 3. Deux premiers ex æquo : la place suivante est la troisième.
    pub(crate) rank: u8,
    pub(crate) first: String,
    pub(crate) last: String,
    /// `None` : pas de photo, ou l'enseignant ne veut pas la montrer.
    pub(crate) photo: Option<String>,
    /// L'enseignant a choisi de ne pas montrer sa photo.
    pub(crate) photo_hidden: bool,
    pub(crate) average: f32,
    /// Podium des progrès : sa moyenne à la période précédente.
    pub(crate) before: Option<f32>,
    /// Évaluations où l'élève a une note, et évaluations notées en tout. Pour
    /// un progrès, celles de la période où il en a le moins.
    pub(crate) marks: usize,
    pub(crate) of: usize,
}

impl Winner {
    pub(crate) fn initials(&self) -> String {
        [&self.first, &self.last]
            .iter()
            .filter_map(|s| s.chars().find(|c| c.is_alphabetic()))
            .flat_map(char::to_uppercase)
            .collect()
    }

    /// Moins de la moitié des évaluations : la moyenne ne dit pas grand-chose.
    /// Un progrès mesuré sur une seule note non plus.
    pub(crate) fn few_marks(&self) -> bool {
        self.marks * 2 < self.of || (self.before.is_some() && self.marks < 2)
    }

    /// Ce qui s'écrit sur la marche : « 16,67 », ou « +2,50 pts ».
    pub(crate) fn figure(&self) -> String {
        match self.before {
            Some(before) => {
                let gain = hundredths(self.average) - hundredths(before);
                format!("+{} pts", average_text(gain as f32 / 100.0))
            }
            None => average_text(self.average),
        }
    }
}

/// Moyenne telle qu'elle s'affiche : « 16,67 ».
pub(crate) fn average_text(average: f32) -> String {
    format!("{average:.2}").replace('.', ",")
}

/// Au centième, comme à l'affichage.
fn hundredths(average: f32) -> i32 {
    (average * 100.0).round() as i32
}

/// Les élèves des trois premières places, du premier au dernier. `period` à
/// `None` : toute l'année. Deux moyennes qui s'affichent pareil sont ex æquo.
pub(crate) fn ranking(class: &Classroom, period: Option<&str>) -> Vec<Winner> {
    let list = averages(class, period);
    place(
        list.into_iter()
            .map(|w| (hundredths(w.average), w))
            .collect(),
    )
}

/// Les élèves notés aux deux périodes, avec leurs deux moyennes.
fn compared(class: &Classroom, from: &str, to: &str) -> Vec<Winner> {
    let before = averages(class, Some(from));
    averages(class, Some(to))
        .into_iter()
        .filter_map(|now| {
            let old = before.iter().find(|w| w.id == now.id)?;
            let fewest = if (old.few_marks(), now.marks) > (now.few_marks(), old.marks) {
                old
            } else {
                &now
            };
            Some(Winner {
                before: Some(old.average),
                marks: fewest.marks,
                of: fewest.of,
                ..now
            })
        })
        .collect()
}

/// Les trois plus grands progrès de `from` à `to`, en points de moyenne. Seuls
/// ceux dont la moyenne a monté : le podium peut rester incomplet.
pub(crate) fn progress(class: &Classroom, from: &str, to: &str) -> Vec<Winner> {
    let list = compared(class, from, to);
    place(
        list.into_iter()
            .map(|w| {
                let before = w.before.unwrap_or(w.average);
                (hundredths(w.average) - hundredths(before), w)
            })
            .filter(|(gain, _)| *gain > 0)
            .collect(),
    )
}

/// Au moins un élève a une moyenne aux deux périodes.
pub(crate) fn comparable(class: &Classroom, from: &str, to: &str) -> bool {
    !compared(class, from, to).is_empty()
}

/// La période d'avant ; aucune pour la première.
pub(crate) fn previous<'a>(class: &'a Classroom, period: &str) -> Option<&'a str> {
    let i = class.periods.iter().position(|p| p == period)?;
    Some(class.periods.get(i.checked_sub(1)?)?.as_str())
}

/// Tous les élèves qui ont une moyenne, sans place encore.
fn averages(class: &Classroom, period: Option<&str>) -> Vec<Winner> {
    let grades: Vec<&Grade> = class
        .grades
        .iter()
        .filter(|g| period.is_none_or(|p| g.period == p))
        .filter(|g| g.max > 0.0 && g.coefficient > 0.0)
        .filter(|g| class.students.iter().any(|s| g.score_for(s.id).is_some()))
        .collect();
    class
        .students
        .iter()
        .filter_map(|s| {
            let average = grading::breakdown(grades.iter().copied(), s.id)?.average;
            Some(Winner {
                id: s.id,
                rank: 0,
                first: s.first.trim().to_owned(),
                last: s.last.trim().to_owned(),
                photo: s.photo.clone().filter(|_| !s.podium_no_photo),
                photo_hidden: s.podium_no_photo,
                average,
                before: None,
                marks: grades
                    .iter()
                    .filter(|g| g.score_for(s.id).is_some())
                    .count(),
                of: grades.len(),
            })
        })
        .collect()
}

/// Range par valeur et garde les trois premières places, ex æquo compris.
fn place(mut list: Vec<(i32, Winner)>) -> Vec<Winner> {
    list.sort_by(|(a, x), (b, y)| {
        b.cmp(a)
            .then_with(|| x.last.cmp(&y.last))
            .then_with(|| x.first.cmp(&y.first))
    });
    let values: Vec<i32> = list.iter().map(|(v, _)| *v).collect();
    list.into_iter()
        .map(|(value, winner)| (values.iter().filter(|v| **v > value).count(), winner))
        .take_while(|(above, _)| *above < 3)
        .map(|(above, winner)| Winner {
            rank: above as u8 + 1,
            ..winner
        })
        .collect()
}

/// Largeur d'une marche. L'unité est libre : l'écran et l'affiche ont la leur.
pub(crate) const STEP_W: f32 = 3.6;

/// Une marche, posée sur le sol : `x` compté depuis le milieu du podium.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    pub(crate) rank: u8,
    pub(crate) x: f32,
    pub(crate) height: f32,
    pub(crate) people: Vec<Spot>,
}

/// Un élève sur sa marche : le centre de sa photo, compté depuis le milieu et
/// vers le haut depuis le sol, son rayon, et la largeur laissée à son nom.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spot {
    /// Rang dans la liste des gagnants.
    pub(crate) winner: usize,
    pub(crate) x: f32,
    pub(crate) up: f32,
    pub(crate) radius: f32,
    pub(crate) width: f32,
}

/// La première place au milieu, la deuxième à gauche, la troisième à droite.
/// Une place que personne n'occupe (ex æquo au-dessus) n'a pas de marche.
pub(crate) fn steps(winners: &[Winner]) -> Vec<Step> {
    [
        (2, -STEP_W, 3.1, 1.0),
        (1, 0.0, 3.7, 1.2),
        (3, STEP_W, 2.65, 1.0),
    ]
    .into_iter()
    .filter_map(|(rank, x, height, largest)| {
        let on: Vec<usize> = (0..winners.len())
            .filter(|i| winners[*i].rank == rank)
            .collect();
        if on.is_empty() {
            return None;
        }
        let width = STEP_W / on.len() as f32;
        let radius = f32::min(largest, width * 0.46);
        let people = on
            .iter()
            .enumerate()
            .map(|(k, winner)| Spot {
                winner: *winner,
                x: x - STEP_W / 2.0 + width * (k as f32 + 0.5),
                up: height + radius + 0.12,
                radius,
                width: width - 0.24,
            })
            .collect();
        Some(Step {
            rank,
            x,
            height,
            people,
        })
    })
    .collect()
}

/// Du sol au haut de la plus grande photo.
pub(crate) const HEIGHT: f32 = 6.3;

/// Période proposée : la dernière où un élève a une note.
pub(crate) fn last_period(class: &Classroom) -> Option<String> {
    class
        .periods
        .iter()
        .rev()
        .find(|p| !ranking(class, Some(p)).is_empty())
        .cloned()
}

/// Période proposée pour les progrès : la dernière qui en montre, sinon la
/// dernière comparable, sinon la deuxième.
pub(crate) fn last_progress(class: &Classroom) -> Option<String> {
    let pairs = || class.periods.windows(2).rev();
    pairs()
        .find(|p| !progress(class, &p[0], &p[1]).is_empty())
        .or_else(|| pairs().find(|p| comparable(class, &p[0], &p[1])))
        .or_else(|| class.periods.windows(2).next())
        .map(|p| p[1].clone())
}

/// Nombre pseudo-aléatoire entre 0 et 1, toujours le même pour `seed` : les
/// confettis et les fusées se calculent sans rien garder en mémoire.
pub(crate) fn chance(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 16)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Student;

    fn class(marks: &[&[Option<f32>]]) -> Classroom {
        let mut class = Classroom::default();
        for (i, row) in marks.iter().enumerate() {
            class.students.push(Student {
                id: i as u64 + 1,
                first: format!("Élève{i}"),
                last: format!("Nom{i}"),
                ..Default::default()
            });
            for (g, mark) in row.iter().enumerate() {
                if class.grades.len() <= g {
                    class.grades.push(Grade {
                        max: 20.0,
                        coefficient: if g == 1 { 2.0 } else { 1.0 },
                        period: "Trimestre 1".into(),
                        ..Default::default()
                    });
                }
                if mark.is_some() {
                    class.grades[g]
                        .scores_by_student_id
                        .insert(i as u64 + 1, *mark);
                }
            }
        }
        class
    }

    fn ranks(winners: &[Winner]) -> Vec<(u64, u8)> {
        winners.iter().map(|w| (w.id, w.rank)).collect()
    }

    #[test]
    fn les_coefficients_font_le_classement() {
        let c = class(&[
            &[Some(20.0), Some(11.0)],
            &[Some(10.0), Some(17.0)],
            &[Some(12.0), Some(12.0)],
            &[Some(5.0), Some(5.0)],
        ]);
        let top = ranking(&c, Some("Trimestre 1"));
        assert_eq!(ranks(&top), [(2, 1), (1, 2), (3, 3)]);
        assert!(ranking(&c, Some("Trimestre 2")).is_empty());
        assert_eq!(ranking(&c, None).len(), 3);
    }

    #[test]
    fn les_ex_aequo_partagent_la_marche() {
        let c = class(&[
            &[Some(15.0)],
            &[Some(18.0)],
            &[Some(18.0)],
            &[Some(15.0)],
            &[Some(12.0)],
        ]);
        let top = ranking(&c, None);
        assert_eq!(ranks(&top), [(2, 1), (3, 1), (1, 3), (4, 3)]);
        let steps = steps(&top);
        assert_eq!(steps.iter().map(|s| s.rank).collect::<Vec<_>>(), [1, 3]);
        for step in &steps {
            let [a, b] = &step.people[..] else {
                panic!("deux élèves par marche")
            };
            assert!(a.x + a.radius < b.x - b.radius, "photos séparées");
            assert!(a.x - a.radius >= step.x - STEP_W / 2.0);
        }
    }

    #[test]
    fn peu_de_notes_et_eleves_sans_note() {
        let c = class(&[
            &[Some(20.0), None, None],
            &[Some(14.0), Some(14.0), Some(14.0)],
            &[None, None, None],
        ]);
        let top = ranking(&c, None);
        assert_eq!(ranks(&top), [(1, 1), (2, 2)]);
        assert!(top[0].few_marks());
        assert_eq!((top[0].marks, top[0].of), (1, 3));
        assert!(!top[1].few_marks());
        assert_eq!(top[0].initials(), "ÉN");
        assert_eq!(average_text(16.666), "16,67");
    }

    #[test]
    fn les_progres_d_une_periode_a_l_autre() {
        let mut c = class(&[
            &[Some(10.0), Some(10.0), Some(13.0), Some(13.0)],
            &[Some(18.0), Some(18.0), Some(18.5), Some(18.5)],
            // Recule : jamais sur le podium.
            &[Some(15.0), Some(15.0), Some(12.0), Some(12.0)],
            // Stable, puis absent à la première période.
            &[Some(14.0), Some(14.0), Some(14.0), Some(14.0)],
            &[None, None, Some(20.0), Some(20.0)],
            // Une seule note au départ : à signaler.
            &[Some(8.0), None, Some(11.0), Some(11.0)],
        ]);
        c.periods = (1..=3).map(|n| format!("Trimestre {n}")).collect();
        for grade in &mut c.grades[2..] {
            grade.period = "Trimestre 2".into();
        }
        let top = progress(&c, "Trimestre 1", "Trimestre 2");
        assert_eq!(ranks(&top), [(1, 1), (6, 1), (2, 3)]);
        assert_eq!(top[0].figure(), "+3,00 pts");
        assert_eq!(top[2].figure(), "+0,50 pts");
        assert!(!top[0].few_marks() && top[1].few_marks());
        assert_eq!((top[1].marks, top[1].of), (1, 2));

        assert_eq!(last_progress(&c).as_deref(), Some("Trimestre 2"));
        assert_eq!(previous(&c, "Trimestre 2"), Some("Trimestre 1"));
        assert_eq!(previous(&c, "Trimestre 1"), None);
        assert!(progress(&c, "Trimestre 2", "Trimestre 1").len() == 1);
        assert!(!comparable(&c, "Trimestre 2", "Trimestre 3"));
        c.periods.truncate(1);
        assert_eq!(last_progress(&c), None);
    }

    #[test]
    fn le_hasard_reste_entre_zero_et_un() {
        let values: Vec<f32> = (0..2000).map(chance).collect();
        assert!(values.iter().all(|v| (0.0..1.0).contains(v)));
        let mean = values.iter().sum::<f32>() / 2000.0;
        assert!((mean - 0.5).abs() < 0.03);
    }
}

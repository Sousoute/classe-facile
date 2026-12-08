//! Export du carnet de notes au format CSV, séparé de l’interface pour être testable.
use crate::model::Classroom;
use crate::stats::weighted_average_20;
use std::io::Write;

fn export_periods(class: &Classroom) -> Vec<String> {
    if class.periods.is_empty() {
        vec![
            "Trimestre 1".into(),
            "Trimestre 2".into(),
            "Trimestre 3".into(),
        ]
    } else {
        class.periods.clone()
    }
}

/// Écrit une ligne par élève : notes, barèmes, coefficients, moyenne pondérée /20
/// et appréciations de chaque période.
pub(crate) fn write_grades_csv<W: Write>(class: &Classroom, out: W) -> csv::Result<()> {
    let mut writer = csv::Writer::from_writer(out);
    let periods = export_periods(class);
    let mut header = vec!["Prénom".to_owned(), "Nom".into()];
    for grade in &class.grades {
        header.extend([
            format!("{} - note", grade.title),
            format!("{} - /{}", grade.title, grade.max),
            format!("{} - coefficient", grade.title),
        ]);
    }
    header.push("Moyenne /20".into());
    for period in &periods {
        header.push(format!("Appréciation {period}"));
    }
    writer.write_record(header)?;
    for student in &class.students {
        let mut record = vec![student.first.clone(), student.last.clone()];
        for grade in &class.grades {
            let score = grade.score_for(student.id);
            record.push(match grade.mark_for(student.id) {
                Some(mark) => mark.label().to_owned(),
                None => score.map(|n| n.to_string()).unwrap_or_default(),
            });
            record.push(grade.max.to_string());
            record.push(grade.coefficient.to_string());
        }
        let average = weighted_average_20(
            class
                .grades
                .iter()
                .map(|grade| (grade.score_for(student.id), grade.max, grade.coefficient)),
        );
        record.push(average.map(|n| format!("{n:.2}")).unwrap_or_default());
        for period in &periods {
            record.push(
                class
                    .appreciation_for(student.id, period)
                    .map(|a| a.text.clone())
                    .unwrap_or_default(),
            );
        }
        writer.write_record(record)?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Appreciation, Grade, Student};

    #[test]
    fn csv_contains_scores_weighted_average_and_appreciations() {
        let mut class = Classroom::new("4e C".into());
        class.students = vec![
            Student {
                id: 1,
                first: "Ada".into(),
                last: "Lovelace".into(),
                photo: None,
                access_code: String::new(),
                spoken: String::new(),
                ..Default::default()
            },
            Student {
                id: 2,
                first: "Alan".into(),
                last: "Turing".into(),
                photo: None,
                access_code: String::new(),
                spoken: String::new(),
                ..Default::default()
            },
        ];
        for (title, max, coefficient, scores) in [
            ("Dictée", 20.0, 1.0, [Some(10.0), None]),
            ("Lecture", 10.0, 2.0, [Some(9.0), None]),
        ] {
            let mut grade = Grade {
                title: title.into(),
                max,
                coefficient,
                ..Grade::default()
            };
            grade.set_scores(&class.students, &scores);
            class.grades.push(grade);
        }
        class.appreciations.push(Appreciation {
            legacy_student: 0,
            student_id: 1,
            period: "Trimestre 2".into(),
            text: "Progrès nets, à poursuivre".into(),
        });
        let mut out = Vec::new();
        write_grades_csv(&class, &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("Prénom,Nom,Dictée - note,Dictée - /20,Dictée - coefficient"));
        assert!(lines[0].ends_with("Appréciation Trimestre 3"));
        // (10/20·20·1 + 9/10·20·2) / 3 = (10 + 36) / 3 = 15.33
        assert_eq!(
            lines[1],
            "Ada,Lovelace,10,20,1,9,10,2,15.33,,\"Progrès nets, à poursuivre\","
        );
        assert_eq!(lines[2], "Alan,Turing,,20,1,,10,2,,,,");
    }
}

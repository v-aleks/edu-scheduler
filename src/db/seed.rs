use chrono::{Datelike, Duration, NaiveDate};

use crate::db::{Database, DbError};
use crate::domain::model::{Position, Slot, SlotKind, Subject, Teacher, Weekday};
use crate::domain::validation::{
    SlotCandidate, ValidatedPosition, ValidatedSubject, ValidatedTeacher,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeedReport {
    pub positions: usize,
    pub subjects: usize,
    pub teachers: usize,
    pub slots: usize,
}

impl SeedReport {
    pub fn is_empty(&self) -> bool {
        self.positions == 0 && self.subjects == 0 && self.teachers == 0 && self.slots == 0
    }
}

pub fn seed_demo(database: &mut Database, today: NaiveDate) -> Result<SeedReport, DbError> {
    let mut report = SeedReport::default();
    let mut positions = database.positions()?;
    let mut subjects = database.subjects()?;
    let mut teachers = database.teachers()?;
    let mut slots = database.slots()?;

    let docent = ensure_position(database, &mut positions, &mut report, "Доцент", 720)?;
    let senior = ensure_position(
        database,
        &mut positions,
        &mut report,
        "Старший преподаватель",
        900,
    )?;

    let math = ensure_subject(database, &mut subjects, &mut report, "Математика")?;
    let physics = ensure_subject(database, &mut subjects, &mut report, "Физика")?;
    let informatics = ensure_subject(database, &mut subjects, &mut report, "Информатика")?;

    let year_end = NaiveDate::from_ymd_opt(today.year(), 12, 31).unwrap_or(today);
    let mid_year = today + Duration::days(180);

    let ivanov = ensure_teacher(
        database,
        &mut teachers,
        &mut report,
        teacher(
            "Иванов Иван Иванович",
            vec![math, physics],
            Some(docent),
            10_000,
            Some(year_end),
            "Куратор направления",
            "#2563EB",
        ),
    )?;
    let petrova = ensure_teacher(
        database,
        &mut teachers,
        &mut report,
        teacher(
            "Петрова Анна Сергеевна",
            vec![informatics],
            Some(docent),
            5_000,
            Some(mid_year),
            "Ведёт профильные группы",
            "#059669",
        ),
    )?;
    let sidorov = ensure_teacher(
        database,
        &mut teachers,
        &mut report,
        teacher(
            "Сидоров Пётр Алексеевич",
            vec![math, informatics],
            Some(senior),
            12_500,
            None,
            "Совмещает преподавание и методическую работу",
            "#D97706",
        ),
    )?;

    ensure_slot(
        database,
        &mut slots,
        &mut report,
        lesson(
            Weekday::Monday,
            9 * 60,
            10 * 60 + 30,
            "Математика",
            "Аудитория 101",
            vec![ivanov],
        ),
    )?;
    ensure_slot(
        database,
        &mut slots,
        &mut report,
        lesson(
            Weekday::Monday,
            11 * 60,
            12 * 60 + 30,
            "Физика",
            "Лаборатория 204",
            vec![ivanov],
        ),
    )?;
    ensure_slot(
        database,
        &mut slots,
        &mut report,
        lesson(
            Weekday::Tuesday,
            9 * 60,
            12 * 60,
            "Информатика",
            "Компьютерный класс 305",
            vec![petrova],
        ),
    )?;
    ensure_slot(
        database,
        &mut slots,
        &mut report,
        lesson(
            Weekday::Wednesday,
            9 * 60,
            10 * 60 + 30,
            "Математика",
            "Аудитория 102",
            vec![sidorov],
        ),
    )?;
    ensure_slot(
        database,
        &mut slots,
        &mut report,
        lesson(
            Weekday::Thursday,
            13 * 60,
            14 * 60 + 30,
            "Информатика",
            "Компьютерный класс 305",
            vec![petrova],
        ),
    )?;
    ensure_slot(
        database,
        &mut slots,
        &mut report,
        lesson(
            Weekday::Friday,
            9 * 60,
            12 * 60,
            "Физика",
            "Лаборатория 204",
            vec![sidorov],
        ),
    )?;
    ensure_slot(
        database,
        &mut slots,
        &mut report,
        SlotCandidate {
            id: None,
            weekday: Weekday::Friday,
            start_minute: 12 * 60,
            end_minute: 12 * 60 + 30,
            kind: SlotKind::Break,
            title: "Перемена".to_string(),
            description: String::new(),
            teacher_ids: Vec::new(),
        },
    )?;

    Ok(report)
}

fn ensure_position(
    database: &mut Database,
    positions: &mut Vec<Position>,
    report: &mut SeedReport,
    name: &str,
    annual_hours: u32,
) -> Result<i64, DbError> {
    if let Some(position) = positions
        .iter()
        .find(|position| position.name.eq_ignore_ascii_case(name))
    {
        return Ok(position.id);
    }

    let id = database.save_position(&position(name, annual_hours))?;
    positions.push(Position {
        id,
        name: name.to_string(),
        annual_hours,
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.positions += 1;

    Ok(id)
}

fn ensure_subject(
    database: &mut Database,
    subjects: &mut Vec<Subject>,
    report: &mut SeedReport,
    name: &str,
) -> Result<i64, DbError> {
    if let Some(subject) = subjects
        .iter()
        .find(|subject| subject.name.eq_ignore_ascii_case(name))
    {
        return Ok(subject.id);
    }

    let id = database.save_subject(&subject(name))?;
    subjects.push(Subject {
        id,
        name: name.to_string(),
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.subjects += 1;

    Ok(id)
}

fn ensure_teacher(
    database: &mut Database,
    teachers: &mut Vec<Teacher>,
    report: &mut SeedReport,
    demo: ValidatedTeacher,
) -> Result<i64, DbError> {
    if let Some(teacher) = teachers
        .iter()
        .find(|teacher| teacher.name.eq_ignore_ascii_case(&demo.name))
    {
        return Ok(teacher.id);
    }

    let name = demo.name.clone();
    let id = database.save_teacher(&demo)?;
    teachers.push(Teacher {
        id,
        name,
        subject_ids: demo.subject_ids.clone(),
        position_id: demo.position_id,
        rate_bp: demo.rate_bp,
        planning_end_date: demo.planning_end_date,
        note: demo.note.clone(),
        color: demo.color.clone(),
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.teachers += 1;

    Ok(id)
}

fn ensure_slot(
    database: &mut Database,
    slots: &mut Vec<Slot>,
    report: &mut SeedReport,
    candidate: SlotCandidate,
) -> Result<(), DbError> {
    let exists = slots.iter().any(|slot| {
        slot.weekday == candidate.weekday
            && slot.start_minute == candidate.start_minute
            && slot.end_minute == candidate.end_minute
            && slot.kind == candidate.kind
            && slot.title.eq_ignore_ascii_case(&candidate.title)
    });

    if exists {
        return Ok(());
    }

    let id = database.save_slot(&candidate)?;
    slots.push(Slot {
        id,
        weekday: candidate.weekday,
        start_minute: candidate.start_minute,
        end_minute: candidate.end_minute,
        kind: candidate.kind,
        title: candidate.title,
        description: candidate.description,
        teacher_ids: candidate.teacher_ids,
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.slots += 1;

    Ok(())
}

fn position(name: &str, annual_hours: u32) -> ValidatedPosition {
    ValidatedPosition {
        id: None,
        name: name.to_string(),
        annual_hours,
    }
}

fn subject(name: &str) -> ValidatedSubject {
    ValidatedSubject {
        id: None,
        name: name.to_string(),
    }
}

fn teacher(
    name: &str,
    subject_ids: Vec<i64>,
    position_id: Option<i64>,
    rate_bp: u32,
    planning_end_date: Option<NaiveDate>,
    note: &str,
    color: &str,
) -> ValidatedTeacher {
    ValidatedTeacher {
        id: None,
        name: name.to_string(),
        subject_ids,
        position_id,
        rate_bp,
        planning_end_date,
        note: note.to_string(),
        color: color.to_string(),
    }
}

fn lesson(
    weekday: Weekday,
    start_minute: u16,
    end_minute: u16,
    title: &str,
    description: &str,
    teacher_ids: Vec<i64>,
) -> SlotCandidate {
    SlotCandidate {
        id: None,
        weekday,
        start_minute,
        end_minute,
        kind: SlotKind::Lesson,
        title: title.to_string(),
        description: description.to_string(),
        teacher_ids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()
    }

    #[test]
    fn seeds_demo_data_once() {
        let mut database = Database::open_in_memory().unwrap();

        let first = seed_demo(&mut database, today()).unwrap();
        assert_eq!(
            first,
            SeedReport {
                positions: 2,
                subjects: 3,
                teachers: 3,
                slots: 7,
            }
        );
        assert!(!first.is_empty());

        let teachers = database.teachers().unwrap();
        assert_eq!(teachers.len(), 3);
        assert!(teachers[0].position_id.is_some());
        assert_eq!(database.positions().unwrap().len(), 2);
        assert_eq!(database.subjects().unwrap().len(), 3);
        assert_eq!(database.slots().unwrap().len(), 7);

        let second = seed_demo(&mut database, today()).unwrap();
        assert!(second.is_empty());
        assert_eq!(database.teachers().unwrap().len(), 3);
        assert_eq!(database.slots().unwrap().len(), 7);
    }

    #[test]
    fn appends_demo_data_to_existing_database() {
        let mut database = Database::open_in_memory().unwrap();
        let existing = ValidatedTeacher {
            id: None,
            name: "Своев Преподаватель".to_string(),
            subject_ids: Vec::new(),
            position_id: None,
            rate_bp: 10_000,
            planning_end_date: None,
            note: String::new(),
            color: "#475569".to_string(),
        };
        database.save_teacher(&existing).unwrap();

        let report = seed_demo(&mut database, today()).unwrap();

        assert_eq!(report.teachers, 3);
        assert_eq!(database.teachers().unwrap().len(), 4);
    }
}

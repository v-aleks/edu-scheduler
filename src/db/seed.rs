use chrono::{Duration, NaiveDate};

use crate::db::{Database, DbError};
use crate::domain::date::week_start;
use crate::domain::model::{Group, Location, Position, Slot, SlotType, Subject, Teacher, Weekday};
use crate::domain::validation::{
    SlotCandidate, ValidatedGroup, ValidatedLocation, ValidatedPosition, ValidatedSubject,
    ValidatedTeacher,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeedReport {
    pub positions: usize,
    pub subjects: usize,
    pub teachers: usize,
    pub locations: usize,
    pub groups: usize,
    pub slots: usize,
}

impl SeedReport {
    pub fn is_empty(&self) -> bool {
        self.positions == 0
            && self.subjects == 0
            && self.teachers == 0
            && self.locations == 0
            && self.groups == 0
            && self.slots == 0
    }
}

pub fn seed_demo(database: &mut Database, today: NaiveDate) -> Result<SeedReport, DbError> {
    let mut report = SeedReport::default();
    let mut positions = database.positions()?;
    let mut subjects = database.subjects()?;
    let mut teachers = database.teachers()?;
    let mut locations = database.locations()?;
    let mut groups = database.groups()?;
    let slot_types: Vec<SlotType> = database.slot_types()?;
    let mut slots = database.slots()?;
    let lesson_type = slot_types
        .iter()
        .find(|slot_type| slot_type.counts_as_lesson)
        .map(|slot_type| slot_type.id)
        .unwrap_or(1);
    let break_type = slot_types
        .iter()
        .find(|slot_type| !slot_type.counts_as_lesson)
        .map(|slot_type| slot_type.id)
        .unwrap_or(lesson_type);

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
    let room_101 = ensure_location(database, &mut locations, &mut report, "Аудитория 101")?;
    let room_102 = ensure_location(database, &mut locations, &mut report, "Аудитория 102")?;
    let lab_204 = ensure_location(database, &mut locations, &mut report, "Лаборатория 204")?;
    let class_305 = ensure_location(
        database,
        &mut locations,
        &mut report,
        "Компьютерный класс 305",
    )?;
    let group_is21 = ensure_group(database, &mut groups, &mut report, "ИС-21")?;
    let group_is22 = ensure_group(database, &mut groups, &mut report, "ИС-22")?;
    let group_pm21 = ensure_group(database, &mut groups, &mut report, "ПМ-21")?;

    let ivanov = ensure_teacher(
        database,
        &mut teachers,
        &mut report,
        teacher(
            "Иванов Иван Иванович",
            vec![math, physics],
            Some(docent),
            10_000,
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
            "Совмещает преподавание и методическую работу",
            "#D97706",
        ),
    )?;

    let mut ensure = |weekday: Weekday,
                      order: u8,
                      location_id: Option<i64>,
                      description: &str,
                      teacher_ids: Vec<i64>,
                      group_ids: Vec<i64>,
                      type_id: i64| {
        let date = week_start(today) + Duration::days(weekday.index() as i64);
        let topic_number = if type_id == lesson_type {
            format!("{}.{}", weekday.index() + 1, order)
        } else {
            String::new()
        };
        ensure_slot(
            database,
            &mut slots,
            &mut report,
            SlotCandidate {
                id: None,
                weekday,
                once_date: Some(date),
                order_index: order,
                type_id,
                duration_minutes: 90,
                rating: None,
                location_id,
                subject_id: None,
                topic_number,
                description: description.to_string(),
                teacher_ids,
                group_ids,
            },
        )
    };
    ensure(
        Weekday::Monday,
        1,
        Some(room_101),
        "Практическое занятие",
        vec![ivanov],
        vec![group_is21],
        lesson_type,
    )?;
    ensure(
        Weekday::Monday,
        2,
        Some(lab_204),
        "Лабораторная работа",
        vec![ivanov],
        vec![group_is22],
        lesson_type,
    )?;
    ensure(
        Weekday::Tuesday,
        1,
        Some(class_305),
        "Компьютерный практикум",
        vec![petrova],
        vec![group_is21],
        lesson_type,
    )?;
    ensure(
        Weekday::Wednesday,
        1,
        Some(room_102),
        "Лекция",
        vec![sidorov],
        vec![group_pm21],
        lesson_type,
    )?;
    ensure(
        Weekday::Thursday,
        1,
        Some(class_305),
        "Практикум",
        vec![petrova],
        vec![group_is22],
        lesson_type,
    )?;
    ensure(
        Weekday::Friday,
        1,
        Some(lab_204),
        "Лабораторная работа",
        vec![sidorov],
        vec![group_pm21],
        lesson_type,
    )?;
    ensure(
        Weekday::Friday,
        2,
        None,
        "",
        Vec::new(),
        Vec::new(),
        break_type,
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
    let id = database.save_position(&ValidatedPosition {
        id: None,
        name: name.to_string(),
        annual_hours,
    })?;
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
    let id = database.save_subject(&ValidatedSubject {
        id: None,
        name: name.to_string(),
        alias: String::new(),
    })?;
    subjects.push(Subject {
        id,
        name: name.to_string(),
        alias: String::new(),
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.subjects += 1;
    Ok(id)
}

fn ensure_location(
    database: &mut Database,
    locations: &mut Vec<Location>,
    report: &mut SeedReport,
    name: &str,
) -> Result<i64, DbError> {
    if let Some(location) = locations
        .iter()
        .find(|location| location.name.eq_ignore_ascii_case(name))
    {
        return Ok(location.id);
    }
    let id = database.save_location(&ValidatedLocation {
        id: None,
        name: name.to_string(),
    })?;
    locations.push(Location {
        id,
        name: name.to_string(),
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.locations += 1;
    Ok(id)
}

fn ensure_group(
    database: &mut Database,
    groups: &mut Vec<Group>,
    report: &mut SeedReport,
    name: &str,
) -> Result<i64, DbError> {
    if let Some(group) = groups
        .iter()
        .find(|group| group.name.eq_ignore_ascii_case(name))
    {
        return Ok(group.id);
    }
    let id = database.save_group(&ValidatedGroup {
        id: None,
        name: name.to_string(),
        stream_id: None,
    })?;
    groups.push(Group {
        id,
        name: name.to_string(),
        stream_id: None,
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.groups += 1;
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
            && slot.order_index == candidate.order_index
            && slot.type_id == candidate.type_id
            && slot.location_id == candidate.location_id
    });
    if exists {
        return Ok(());
    }
    let id = database.save_slot(&candidate)?;
    slots.push(Slot {
        id,
        weekday: candidate.weekday,
        once_date: candidate.once_date,
        order_index: candidate.order_index,
        type_id: candidate.type_id,
        duration_minutes: candidate.duration_minutes,
        rating: candidate.rating,
        location_id: candidate.location_id,
        subject_id: candidate.subject_id,
        topic_number: candidate.topic_number,
        description: candidate.description,
        teacher_ids: candidate.teacher_ids,
        group_ids: candidate.group_ids,
        created_at: String::new(),
        updated_at: String::new(),
    });
    report.slots += 1;
    Ok(())
}

fn teacher(
    name: &str,
    subject_ids: Vec<i64>,
    position_id: Option<i64>,
    rate_bp: u32,
    note: &str,
    color: &str,
) -> ValidatedTeacher {
    ValidatedTeacher {
        id: None,
        name: name.to_string(),
        subject_ids,
        position_id,
        rate_bp,
        note: note.to_string(),
        color: color.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_demo_data_once() {
        let mut database = Database::open_in_memory().unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let first = seed_demo(&mut database, today).unwrap();
        assert_eq!(
            first,
            SeedReport {
                positions: 2,
                subjects: 3,
                teachers: 3,
                locations: 4,
                groups: 3,
                slots: 7,
            }
        );
        let second = seed_demo(&mut database, today).unwrap();
        assert!(second.is_empty());
        assert_eq!(database.slots().unwrap().len(), 7);
    }
}

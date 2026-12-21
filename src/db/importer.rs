//! Планирование и транзакционное выполнение импорта.

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, params};

use crate::db::repo::{Database, DbError};
use crate::domain::date::{format_date_input, format_db_date};
use crate::domain::import::{
    ImportIssue, ImportReport, SourceLesson, canonical_alias, normalize_key, teacher_names_match,
};
use crate::domain::model::{
    Group, Location, Slot, SlotId, SlotType, Stream, Subject, Teacher, TeacherId, Weekday,
};
use crate::domain::validation::{SlotCandidate, SlotConflictKind, find_conflicts};

pub(super) struct ImportCatalog {
    teachers: Vec<Teacher>,
    subjects: Vec<Subject>,
    slot_types: Vec<SlotType>,
    streams: Vec<Stream>,
    groups: Vec<Group>,
    locations: Vec<Location>,
    slots: Vec<Slot>,
}

impl ImportCatalog {
    pub(super) fn load(database: &Database) -> Result<Self, DbError> {
        Ok(Self {
            teachers: database.teachers()?,
            subjects: database.subjects()?,
            slot_types: database.slot_types()?,
            streams: database.streams()?,
            groups: database.groups()?,
            locations: database.locations()?,
            slots: database.slots()?,
        })
    }
}

#[derive(Default)]
struct Pending {
    subjects: Vec<(i64, String, String)>,
    slot_types: Vec<(i64, String, String)>,
    streams: Vec<(i64, String)>,
    groups: Vec<(i64, String, Option<i64>)>,
}

fn normalized_matches<'a, T>(
    items: &'a [T],
    name: impl Fn(&T) -> &str,
    alias: impl Fn(&T) -> &str,
    key: &str,
) -> Vec<&'a T> {
    items
        .iter()
        .filter(|item| {
            normalize_key(name(item)) == key
                || (!alias(item).trim().is_empty() && normalize_key(alias(item)) == key)
        })
        .collect()
}

fn resolve_teachers(names: &[String], teachers: &[Teacher]) -> Result<Vec<TeacherId>, String> {
    let mut resolved = Vec::new();
    for name in names {
        let key = normalize_key(name);
        let exact: Vec<&Teacher> = teachers
            .iter()
            .filter(|teacher| normalize_key(&teacher.name) == key)
            .collect();
        let candidates = if exact.is_empty() {
            teachers
                .iter()
                .filter(|teacher| teacher_names_match(name, &teacher.name))
                .collect::<Vec<_>>()
        } else {
            exact
        };
        match candidates.as_slice() {
            [teacher] => resolved.push(teacher.id),
            [] => return Err(format!("преподаватель «{name}» не найден в справочнике")),
            _ => return Err(format!("преподаватель «{name}» найден несколько раз")),
        }
    }
    resolved.sort_unstable();
    resolved.dedup();
    Ok(resolved)
}

fn insert_subject(connection: &Connection, name: &str, alias: &str) -> rusqlite::Result<i64> {
    connection.execute(
        "INSERT INTO subjects (name, alias) VALUES (?1, ?2)",
        params![name, alias],
    )?;
    Ok(connection.last_insert_rowid())
}

fn insert_slot_type(connection: &Connection, name: &str, alias: &str) -> rusqlite::Result<i64> {
    connection.execute(
        "INSERT INTO slot_types (name, alias, counts_as_lesson) VALUES (?1, ?2, 1)",
        params![name, alias],
    )?;
    Ok(connection.last_insert_rowid())
}

fn insert_stream(connection: &Connection, name: &str) -> rusqlite::Result<i64> {
    connection.execute("INSERT INTO streams (name) VALUES (?1)", params![name])?;
    Ok(connection.last_insert_rowid())
}

fn insert_group(
    connection: &Connection,
    name: &str,
    stream_id: Option<i64>,
) -> rusqlite::Result<i64> {
    connection.execute(
        "INSERT INTO groups (name, stream_id) VALUES (?1, ?2)",
        params![name, stream_id],
    )?;
    Ok(connection.last_insert_rowid())
}

fn remap(id: i64, mapping: &HashMap<i64, i64>) -> i64 {
    mapping.get(&id).copied().unwrap_or(id)
}

fn already_imported(slot: &Slot, candidate: &SlotCandidate) -> bool {
    slot.once_date == candidate.once_date
        && slot.order_index == candidate.order_index
        && slot.type_id == candidate.type_id
        && slot.subject_id == candidate.subject_id
        && slot.location_id == candidate.location_id
        && slot.topic_number == candidate.topic_number
        && slot.group_ids == candidate.group_ids
        && slot
            .teacher_ids
            .iter()
            .all(|teacher_id| candidate.teacher_ids.contains(teacher_id))
}

fn issue(row: u32, message: impl Into<String>) -> ImportIssue {
    ImportIssue {
        row,
        message: message.into(),
    }
}

pub(super) fn run_import(
    connection: &Connection,
    mut catalog: ImportCatalog,
    execute: bool,
    rows: &[SourceLesson],
) -> Result<ImportReport, DbError> {
    let mut report = ImportReport::default();
    let mut next_temp: i64 = -1;

    for row in rows {
        let mut pending = Pending::default();
        let mut row_warnings = Vec::new();
        let mut department_comment = None;
        let teacher_ids = if row.departments.len() > 1 {
            let departments = row
                .departments
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let teachers = row.teachers.join(", ");
            let comment = if teachers.is_empty() {
                format!("В строке несколько кафедр: {departments}. Преподаватели не назначены.")
            } else {
                format!(
                    "В строке несколько кафедр: {departments}. Не назначены преподаватели: {teachers}."
                )
            };
            let warning = if teachers.is_empty() {
                format!("в строке несколько кафедр ({departments}); преподаватели не назначены")
            } else {
                format!(
                    "в строке несколько кафедр ({departments}); преподаватели не назначены, все преподаватели из ячейки записаны в комментарий: {teachers}"
                )
            };
            department_comment = Some(comment);
            row_warnings.push(issue(row.row, warning));
            Vec::new()
        } else {
            match resolve_teachers(&row.teachers, &catalog.teachers) {
                Ok(ids) => ids,
                Err(message) => {
                    report.skipped.push(issue(row.row, message));
                    continue;
                }
            }
        };

        let subject_key = normalize_key(&row.subject);
        let subject_matches = normalized_matches(
            &catalog.subjects,
            |item| &item.name,
            |item| &item.alias,
            &subject_key,
        );
        let subject_id = match subject_matches.as_slice() {
            [subject] => subject.id,
            [] => {
                let alias = canonical_alias(&row.subject);
                let id = next_temp;
                next_temp -= 1;
                pending.subjects.push((id, row.subject.clone(), alias));
                id
            }
            _ => {
                report.skipped.push(issue(
                    row.row,
                    format!("дисциплина «{}» найдена несколько раз", row.subject),
                ));
                continue;
            }
        };

        let type_key = normalize_key(&row.lesson_type);
        let type_matches = normalized_matches(
            &catalog.slot_types,
            |item| &item.name,
            |item| &item.alias,
            &type_key,
        );
        let type_id = match type_matches.as_slice() {
            [slot_type] => slot_type.id,
            [] => {
                let alias = canonical_alias(&row.lesson_type);
                let id = next_temp;
                next_temp -= 1;
                pending
                    .slot_types
                    .push((id, row.lesson_type.clone(), alias));
                id
            }
            _ => {
                report.skipped.push(issue(
                    row.row,
                    format!("вид занятия «{}» найден несколько раз", row.lesson_type),
                ));
                continue;
            }
        };

        let stream_key = row.stream.as_deref().map(normalize_key);
        let group_key = normalize_key(&row.group);
        let group_matches =
            normalized_matches(&catalog.groups, |item| &item.name, |_| "", &group_key);
        let group_id = match group_matches.as_slice() {
            [group] => {
                if let Some(stream_key) = &stream_key {
                    let existing_stream = group
                        .stream_id
                        .and_then(|id| catalog.streams.iter().find(|stream| stream.id == id));
                    if existing_stream
                        .map(|stream| normalize_key(&stream.name))
                        .as_deref()
                        != Some(stream_key.as_str())
                    {
                        row_warnings.push(issue(
                            row.row,
                            format!(
                                "группа «{}» уже относится к другому потоку; связь группы не изменена",
                                group.name
                            ),
                        ));
                    }
                }
                group.id
            }
            [] => {
                let stream_id = if let Some(stream_name) = &row.stream {
                    let key = normalize_key(stream_name);
                    let matches =
                        normalized_matches(&catalog.streams, |item| &item.name, |_| "", &key);
                    match matches.as_slice() {
                        [stream] => Some(stream.id),
                        [] => {
                            let id = next_temp;
                            next_temp -= 1;
                            pending.streams.push((id, stream_name.clone()));
                            Some(id)
                        }
                        _ => {
                            report.skipped.push(issue(
                                row.row,
                                format!("поток «{stream_name}» найден несколько раз"),
                            ));
                            continue;
                        }
                    }
                } else {
                    None
                };
                let id = next_temp;
                next_temp -= 1;
                pending.groups.push((id, row.group.clone(), stream_id));
                id
            }
            _ => {
                report.skipped.push(issue(
                    row.row,
                    format!("группа «{}» найдена несколько раз", row.group),
                ));
                continue;
            }
        };

        let location_id = if let Some(location_name) = &row.location {
            let key = normalize_key(location_name);
            let matches = normalized_matches(&catalog.locations, |item| &item.name, |_| "", &key);
            match matches.as_slice() {
                [location] => Some(location.id),
                [] => {
                    row_warnings.push(issue(
                        row.row,
                        format!(
                            "место проведения «{location_name}» не найдено — занятие импортируется без места"
                        ),
                    ));
                    None
                }
                _ => {
                    report.skipped.push(issue(
                        row.row,
                        format!("аудитория «{location_name}» найдена несколько раз"),
                    ));
                    continue;
                }
            }
        } else {
            None
        };

        let mut candidate = SlotCandidate {
            id: None,
            weekday: Weekday::from_date(row.date),
            once_date: Some(row.date),
            order_index: row.order,
            type_id,
            duration_minutes: 90,
            rating: None,
            location_id,
            subject_id: Some(subject_id),
            topic_number: row.topic_number.clone(),
            description: department_comment.unwrap_or_default(),
            teacher_ids,
            group_ids: vec![group_id],
        };

        if catalog
            .slots
            .iter()
            .any(|slot| already_imported(slot, &candidate))
        {
            report.existing_rows += 1;
            continue;
        }

        let conflicts = find_conflicts(
            &candidate,
            &catalog.slots,
            &catalog.teachers,
            &catalog.groups,
        );
        if conflicts
            .iter()
            .any(|conflict| matches!(conflict.kind, SlotConflictKind::Group(_)))
        {
            report.skipped.push(issue(
                row.row,
                conflicts
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; "),
            ));
            continue;
        }
        if !conflicts.is_empty() {
            let conflicting: BTreeSet<TeacherId> = conflicts
                .iter()
                .filter_map(|conflict| match conflict.kind {
                    SlotConflictKind::Teacher(teacher_id) => Some(teacher_id),
                    SlotConflictKind::Group(_) => None,
                })
                .collect();
            let names: Vec<String> = conflicting
                .iter()
                .filter_map(|teacher_id| {
                    catalog
                        .teachers
                        .iter()
                        .find(|teacher| teacher.id == *teacher_id)
                })
                .map(|teacher| teacher.display_name().to_string())
                .collect();
            let names = names.join(", ");
            let date = format_date_input(row.date);
            candidate
                .teacher_ids
                .retain(|teacher_id| !conflicting.contains(teacher_id));
            candidate.description = if conflicting.len() == 1 {
                format!(
                    "Не назначен преподаватель: {names} (уже занят на {date}, пара {}).",
                    row.order
                )
            } else {
                format!(
                    "Не назначены преподаватели: {names} (уже заняты на {date}, пара {}).",
                    row.order
                )
            };
            row_warnings.push(issue(
                row.row,
                if conflicting.len() == 1 {
                    format!(
                        "конфликт по дате: преподаватель {names} уже занят на {date}, пара {}; занятие импортировано без преподавателя, имя добавлено в комментарий",
                        row.order
                    )
                } else {
                    format!(
                        "конфликт по дате: преподаватели {names} уже заняты на {date}, пара {}; занятие импортировано без них, имена добавлены в комментарий",
                        row.order
                    )
                },
            ));
        }

        let mut id_map = HashMap::new();
        for (id, name, alias) in &pending.subjects {
            let actual = if execute {
                insert_subject(connection, name, alias)?
            } else {
                *id
            };
            id_map.insert(*id, actual);
            catalog.subjects.push(Subject {
                id: actual,
                name: name.clone(),
                alias: alias.clone(),
                created_at: String::new(),
                updated_at: String::new(),
            });
            report.created.subjects.push(name.clone());
        }
        for (id, name, alias) in &pending.slot_types {
            let actual = if execute {
                insert_slot_type(connection, name, alias)?
            } else {
                *id
            };
            id_map.insert(*id, actual);
            catalog.slot_types.push(SlotType {
                id: actual,
                name: name.clone(),
                alias: alias.clone(),
                counts_as_lesson: true,
                created_at: String::new(),
                updated_at: String::new(),
            });
            report.created.slot_types.push(name.clone());
        }
        for (id, name) in &pending.streams {
            let actual = if execute {
                insert_stream(connection, name)?
            } else {
                *id
            };
            id_map.insert(*id, actual);
            catalog.streams.push(Stream {
                id: actual,
                name: name.clone(),
                created_at: String::new(),
                updated_at: String::new(),
            });
            report.created.streams.push(name.clone());
        }
        for (id, name, stream_id) in &pending.groups {
            let stream_id = stream_id.map(|id| remap(id, &id_map));
            let actual = if execute {
                insert_group(connection, name, stream_id)?
            } else {
                *id
            };
            id_map.insert(*id, actual);
            catalog.groups.push(Group {
                id: actual,
                name: name.clone(),
                stream_id,
                created_at: String::new(),
                updated_at: String::new(),
            });
            report.created.groups.push(name.clone());
        }
        let type_id = remap(type_id, &id_map);
        let subject_id = Some(remap(subject_id, &id_map));
        let location_id = location_id.map(|id| remap(id, &id_map));
        let group_id = remap(group_id, &id_map);
        let mut final_candidate = candidate.clone();
        final_candidate.type_id = type_id;
        final_candidate.subject_id = subject_id;
        final_candidate.location_id = location_id;
        final_candidate.group_ids = vec![group_id];

        let slot_id: SlotId = if execute {
            connection.execute(
                "INSERT INTO slots
                 (weekday, order_index, type_id, duration_minutes, rating, location_id,
                  description, once_date, topic_number, subject_id)
                VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8, ?9)",
                params![
                    Weekday::from_date(row.date).number(),
                    row.order,
                    type_id,
                    final_candidate.duration_minutes,
                    location_id,
                    final_candidate.description,
                    format_db_date(row.date),
                    row.topic_number,
                    subject_id
                ],
            )?;
            let slot_id = connection.last_insert_rowid();
            for teacher_id in &final_candidate.teacher_ids {
                connection.execute(
                    "INSERT INTO slot_teachers (slot_id, teacher_id) VALUES (?1, ?2)",
                    params![slot_id, teacher_id],
                )?;
            }
            connection.execute(
                "INSERT INTO slot_groups (slot_id, group_id) VALUES (?1, ?2)",
                params![slot_id, group_id],
            )?;
            slot_id
        } else {
            let id = next_temp;
            next_temp -= 1;
            id
        };

        catalog.slots.push(Slot {
            id: slot_id,
            weekday: final_candidate.weekday,
            once_date: final_candidate.once_date,
            order_index: final_candidate.order_index,
            type_id,
            duration_minutes: final_candidate.duration_minutes,
            rating: None,
            location_id,
            subject_id,
            topic_number: final_candidate.topic_number,
            description: final_candidate.description,
            teacher_ids: final_candidate.teacher_ids,
            group_ids: final_candidate.group_ids,
            created_at: String::new(),
            updated_at: String::new(),
        });
        report.accepted_rows += 1;
        report.warnings.extend(row_warnings);
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::domain::import::parse_import_sheet;
    use crate::domain::validation::{ValidatedSlotType, ValidatedSubject, ValidatedTeacher};

    fn teacher(name: &str) -> ValidatedTeacher {
        ValidatedTeacher {
            id: None,
            name: name.to_string(),
            subject_ids: Vec::new(),
            position_id: None,
            rate_bp: 10_000,
            note: String::new(),
            color: "#2563EB".to_string(),
        }
    }

    fn fixture_rows() -> Vec<SourceLesson> {
        parse_import_sheet(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/import-schedule.xlsx"),
            "Расписание",
            "15",
        )
        .unwrap()
        .lessons
    }

    fn database_with_aliases() -> Database {
        let mut database = Database::open_in_memory().unwrap();
        database
            .save_teacher(&teacher("Иванов Иван Иванович"))
            .unwrap();
        database
            .save_teacher(&teacher("Петров Пётр Петрович"))
            .unwrap();
        database
            .save_teacher(&teacher("Сидоров Сергей Сергеевич"))
            .unwrap();
        database
            .save_subject(&ValidatedSubject {
                id: None,
                name: "Теория проектирования".to_string(),
                alias: "тпд".to_string(),
            })
            .unwrap();
        database
            .save_slot_type(&ValidatedSlotType {
                id: None,
                name: "Лекция".to_string(),
                alias: "л".to_string(),
                counts_as_lesson: true,
            })
            .unwrap();
        database
    }

    #[test]
    fn preview_does_not_write_and_import_reuses_or_creates_dictionaries() {
        let mut database = database_with_aliases();
        let rows = fixture_rows();
        let preview = database.preview_schedule_import(&rows).unwrap();
        assert_eq!(preview.accepted_rows, 5);
        assert_eq!(preview.existing_rows, 1);
        assert_eq!(preview.skipped.len(), 2);
        assert_eq!(preview.created.subjects, vec!["МТО"]);
        assert_eq!(preview.created.slot_types, vec!["с"]);
        assert_eq!(preview.created.streams, vec!["10070"]);
        assert_eq!(preview.created.groups, vec!["ПМО-111", "ПМО-112"]);
        assert!(database.locations().unwrap().is_empty());
        assert_eq!(preview.warnings.len(), 7);
        assert_eq!(
            preview
                .warnings
                .iter()
                .filter(|issue| issue.message.contains("импортируется без места"))
                .count(),
            5
        );
        assert!(preview.warnings.iter().any(|issue| {
            issue.row == 3 && issue.message.contains("в строке несколько кафедр")
        }));
        assert!(preview.warnings.iter().any(|issue| {
            issue.row == 7 && issue.message.contains("в строке несколько кафедр")
        }));
        assert!(database.slots().unwrap().is_empty());
        assert_eq!(database.subjects().unwrap().len(), 1);

        let report = database.import_schedule(&rows).unwrap();
        assert_eq!(report.accepted_rows, 5);
        assert_eq!(report.existing_rows, 1);
        assert_eq!(report.skipped.len(), 2);
        assert!(
            report
                .skipped
                .iter()
                .any(|issue| issue.message.contains("Неизвестный"))
        );
        assert!(
            report
                .skipped
                .iter()
                .any(|issue| issue.message.contains("уже занят"))
        );
        assert!(
            report
                .skipped
                .iter()
                .any(|issue| issue.row == 8 && issue.message.contains("Неизвестный"))
        );

        let subjects = database.subjects().unwrap();
        assert_eq!(subjects.len(), 2);
        assert!(
            subjects
                .iter()
                .any(|subject| subject.name == "Теория проектирования")
        );
        assert!(subjects.iter().any(|subject| subject.name == "МТО"));
        assert!(
            !subjects
                .iter()
                .any(|subject| subject.name == "Новая дисциплина")
        );
        assert!(
            !subjects
                .iter()
                .any(|subject| subject.name == "Другая дисциплина")
        );
        assert_eq!(database.teachers().unwrap().len(), 3);
        assert_eq!(database.slot_types().unwrap().len(), 4);

        let slots = database.slots().unwrap();
        assert_eq!(slots.len(), 5);
        assert!(slots.iter().all(|slot| slot.duration_minutes == 90));
        assert!(slots.iter().all(|slot| slot.subject_id.is_some()));
        assert!(slots.iter().all(|slot| slot.rating.is_none()));
        assert!(slots.iter().all(|slot| slot.location_id.is_none()));
        assert!(slots.iter().all(|slot| slot.group_ids.len() == 1));
        assert!(database.locations().unwrap().is_empty());
        let first = slots
            .iter()
            .find(|slot| slot.once_date == Some(row_date(&rows, 3)))
            .unwrap();
        assert!(first.teacher_ids.is_empty());
        assert!(
            first
                .description
                .contains("Иванов Иван Иванович, Петров П.П.")
        );
        let shared = slots
            .iter()
            .find(|slot| slot.once_date == Some(row_date(&rows, 11)))
            .unwrap();
        assert!(shared.teacher_ids.contains(&1));
        let subject = database
            .subjects()
            .unwrap()
            .into_iter()
            .find(|subject| Some(subject.id) == shared.subject_id)
            .unwrap();
        assert_eq!(subject.alias, "тпд");
        let mto_id = subjects
            .iter()
            .find(|subject| subject.name == "МТО")
            .unwrap()
            .id;
        database.delete_subject(mto_id).unwrap();
        let after_delete = database.slots().unwrap();
        assert_eq!(after_delete.len(), 5);
        assert!(
            after_delete
                .iter()
                .all(|slot| slot.subject_id != Some(mto_id))
        );
    }

    fn row_date(rows: &[SourceLesson], row_number: u32) -> chrono::NaiveDate {
        rows.iter().find(|row| row.row == row_number).unwrap().date
    }

    #[test]
    fn repeated_import_is_idempotent_and_keeps_manual_changes() {
        let mut database = database_with_aliases();
        let rows = fixture_rows();
        database.import_schedule(&rows).unwrap();
        let first_count = database.slots().unwrap().len();
        let mut edited = database.slots().unwrap().into_iter().next().unwrap();
        edited.duration_minutes = 180;
        let candidate = SlotCandidate {
            id: Some(edited.id),
            weekday: edited.weekday,
            once_date: edited.once_date,
            order_index: edited.order_index,
            type_id: edited.type_id,
            duration_minutes: 180,
            rating: edited.rating,
            location_id: edited.location_id,
            subject_id: edited.subject_id,
            topic_number: edited.topic_number,
            description: edited.description,
            teacher_ids: edited.teacher_ids,
            group_ids: edited.group_ids,
        };
        database.save_slot(&candidate).unwrap();

        let repeated = database.import_schedule(&rows).unwrap();
        assert_eq!(repeated.accepted_rows, 0);
        assert_eq!(repeated.existing_rows, 6);
        assert_eq!(repeated.skipped.len(), 2);
        assert!(repeated.created.subjects.is_empty());
        assert!(repeated.created.groups.is_empty());
        assert_eq!(database.slots().unwrap().len(), first_count);
        assert_eq!(
            database
                .slots()
                .unwrap()
                .into_iter()
                .find(|slot| slot.id == edited.id)
                .unwrap()
                .duration_minutes,
            180
        );
        assert_eq!(database.teachers().unwrap().len(), 3);
    }

    #[test]
    fn existing_group_stream_is_not_changed_and_mismatch_is_a_warning() {
        let mut database = database_with_aliases();
        let stream = database
            .save_stream(&crate::domain::validation::ValidatedStream {
                id: None,
                name: "Другой поток".to_string(),
            })
            .unwrap();
        database
            .save_group(&crate::domain::validation::ValidatedGroup {
                id: None,
                name: "ПМО-111".to_string(),
                stream_id: Some(stream),
            })
            .unwrap();
        let rows = fixture_rows();
        let preview = database.preview_schedule_import(&rows).unwrap();
        assert!(
            preview
                .warnings
                .iter()
                .any(|issue| issue.message.contains("другому потоку"))
        );
        database.import_schedule(&rows).unwrap();
        let group = database
            .groups()
            .unwrap()
            .into_iter()
            .find(|group| group.name == "ПМО-111")
            .unwrap();
        assert_eq!(group.stream_id, Some(stream));
    }

    #[test]
    fn existing_location_is_reused_and_missing_location_is_not_created() {
        let mut database = database_with_aliases();
        let room = database
            .save_location(&crate::domain::validation::ValidatedLocation {
                id: None,
                name: "435".to_string(),
            })
            .unwrap();
        let rows = fixture_rows();
        let preview = database.preview_schedule_import(&rows).unwrap();
        assert_eq!(preview.accepted_rows, 5);
        assert_eq!(preview.warnings.len(), 4);
        assert_eq!(
            preview
                .warnings
                .iter()
                .filter(|issue| issue.message.contains("«лз4»"))
                .count(),
            2
        );
        assert!(preview.warnings.iter().any(|issue| {
            issue.row == 3 && issue.message.contains("в строке несколько кафедр")
        }));
        assert!(preview.warnings.iter().any(|issue| {
            issue.row == 7 && issue.message.contains("в строке несколько кафедр")
        }));

        database.import_schedule(&rows).unwrap();
        assert_eq!(database.locations().unwrap().len(), 1);
        let slots = database.slots().unwrap();
        assert_eq!(
            slots
                .iter()
                .filter(|slot| slot.location_id == Some(room))
                .count(),
            3
        );
        assert_eq!(
            slots
                .iter()
                .filter(|slot| slot.location_id.is_none())
                .count(),
            2
        );
    }

    #[test]
    fn surname_only_teacher_matches_when_unique_and_is_skipped_when_ambiguous() {
        let rows = parse_import_sheet(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/import-snippet.xlsx"),
            "Расписание",
            "21",
        )
        .unwrap()
        .lessons;
        assert_eq!(rows.len(), 5);

        let mut database = Database::open_in_memory().unwrap();
        let teacher_id = database
            .save_teacher(&teacher("Емельянов Александр Александрович"))
            .unwrap();
        let report = database.import_schedule(&rows).unwrap();
        assert_eq!(report.accepted_rows, 5);
        assert!(report.skipped.is_empty());
        let slots = database.slots().unwrap();
        assert_eq!(slots.len(), 5);
        assert!(
            slots
                .iter()
                .all(|slot| slot.teacher_ids == vec![teacher_id])
        );

        let mut ambiguous = Database::open_in_memory().unwrap();
        ambiguous
            .save_teacher(&teacher("Емельянов Александр Александрович"))
            .unwrap();
        ambiguous
            .save_teacher(&teacher("Емельянов Пётр Викторович"))
            .unwrap();
        let preview = ambiguous.preview_schedule_import(&rows).unwrap();
        assert_eq!(preview.accepted_rows, 0);
        assert_eq!(preview.skipped.len(), 5);
        assert!(
            preview
                .skipped
                .iter()
                .all(|issue| issue.message.contains("найден несколько раз"))
        );
    }

    #[test]
    fn same_time_on_another_date_of_the_same_weekday_is_not_a_conflict() {
        let mut database = database_with_aliases();
        let rows = fixture_rows();
        let first = rows.iter().find(|row| row.row == 3).cloned().unwrap();
        let mut next_week = first.clone();
        next_week.row = 3 + 1000;
        next_week.date += chrono::Duration::days(7);
        assert_eq!(
            Weekday::from_date(first.date),
            Weekday::from_date(next_week.date)
        );

        let report = database.import_schedule(&[first, next_week]).unwrap();
        assert_eq!(report.accepted_rows, 2);
        assert!(report.skipped.is_empty());
        assert_eq!(database.slots().unwrap().len(), 2);
    }

    fn conflict_source(row: u32, group: &str, teachers: &[&str]) -> SourceLesson {
        SourceLesson {
            row,
            date: chrono::NaiveDate::from_ymd_opt(2027, 2, 1).unwrap(),
            order: 1,
            departments: vec![21],
            stream: Some("10070".to_string()),
            group: group.to_string(),
            subject: "ТПД".to_string(),
            topic_number: String::new(),
            lesson_type: "л".to_string(),
            teachers: teachers.iter().map(|name| name.to_string()).collect(),
            location: None,
        }
    }

    #[test]
    fn teacher_conflict_imports_without_teacher_and_keeps_other_teachers() {
        let mut database = database_with_aliases();
        let first = conflict_source(10, "Группа-А", &["Иванов И.И."]);
        let second = conflict_source(11, "Группа-Б", &["Иванов И.И.", "Петров П.П."]);

        let report = database
            .import_schedule(&[first.clone(), second.clone()])
            .unwrap();
        assert_eq!(report.accepted_rows, 2);
        assert!(report.skipped.is_empty());
        assert_eq!(report.warnings.len(), 1);
        assert!(
            report.warnings[0]
                .message
                .contains("занятие импортировано без преподавателя")
        );

        let slots = database.slots().unwrap();
        let first_slot = slots.iter().find(|slot| slot.group_ids == vec![1]).unwrap();
        let second_slot = slots.iter().find(|slot| slot.group_ids == vec![2]).unwrap();
        let ivanov = database
            .teachers()
            .unwrap()
            .into_iter()
            .find(|teacher| teacher.name == "Иванов Иван Иванович")
            .unwrap()
            .id;
        let petrov = database
            .teachers()
            .unwrap()
            .into_iter()
            .find(|teacher| teacher.name == "Петров Пётр Петрович")
            .unwrap()
            .id;
        assert_eq!(first_slot.teacher_ids, vec![ivanov]);
        assert_eq!(second_slot.teacher_ids, vec![petrov]);
        assert!(second_slot.description.contains("Иванов Иван Иванович"));
        assert!(!second_slot.description.contains("Петров"));
        assert!(
            second_slot
                .description
                .contains("Не назначен преподаватель")
        );

        let repeated = database.import_schedule(&[first, second]).unwrap();
        assert_eq!(repeated.accepted_rows, 0);
        assert_eq!(repeated.existing_rows, 2);
        assert!(repeated.skipped.is_empty());
        assert!(repeated.warnings.is_empty());
        assert_eq!(database.slots().unwrap().len(), 2);
    }

    #[test]
    fn multiple_departments_import_without_teachers_and_put_every_name_in_comment() {
        let mut database = database_with_aliases();
        let mut row = conflict_source(20, "Группа-В", &["Неизвестный Н.Н.", "Кузнецов В.В."]);
        row.departments = vec![12, 13, 15];

        let preview = database.preview_schedule_import(&[row.clone()]).unwrap();
        assert_eq!(preview.accepted_rows, 1);
        assert!(preview.skipped.is_empty());
        assert_eq!(preview.warnings.len(), 1);
        assert!(preview.warnings[0].message.contains("12, 13, 15"));
        assert!(preview.warnings[0].message.contains("Неизвестный Н.Н."));
        assert!(preview.warnings[0].message.contains("Кузнецов В.В."));
        assert!(
            preview.warnings[0]
                .message
                .contains("записаны в комментарий")
        );

        let report = database.import_schedule(&[row.clone()]).unwrap();
        assert_eq!(report.accepted_rows, 1);
        assert!(report.skipped.is_empty());
        let slots = database.slots().unwrap();
        assert_eq!(slots.len(), 1);
        assert!(slots[0].teacher_ids.is_empty());
        assert!(slots[0].description.contains("12, 13, 15"));
        assert!(
            slots[0]
                .description
                .contains("Неизвестный Н.Н., Кузнецов В.В.")
        );

        let repeated = database.import_schedule(&[row]).unwrap();
        assert_eq!(repeated.accepted_rows, 0);
        assert_eq!(repeated.existing_rows, 1);
        assert!(repeated.warnings.is_empty());
    }
}

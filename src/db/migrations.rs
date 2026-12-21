use std::collections::HashMap;

use chrono::{Duration, Local, NaiveDate};
use rusqlite::{Connection, params};

use crate::domain::model::Weekday;

pub const SCHEMA_VERSION: i64 = 10;

#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),

    #[error(
        "Невозможно обновить расписание: в дне «{weekday}» найдено {periods} разных времён начала, а новый формат поддерживает только 5 порядков. Уменьшите число периодов в старой версии и повторите обновление."
    )]
    TooManyPeriods { weekday: String, periods: usize },
}

const SCHEMA_V1: &str = r#"
CREATE TABLE teachers (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  subject TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  color TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE slots (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
  start_minute INTEGER NOT NULL CHECK (start_minute BETWEEN 0 AND 1439),
  end_minute INTEGER NOT NULL CHECK (end_minute BETWEEN 1 AND 1440),
  kind TEXT NOT NULL CHECK (kind IN ('lesson', 'break')),
  title TEXT NOT NULL DEFAULT '',
  description TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CHECK (end_minute > start_minute)
);

CREATE TABLE slot_teachers (
  slot_id INTEGER NOT NULL REFERENCES slots(id) ON DELETE CASCADE,
  teacher_id INTEGER NOT NULL REFERENCES teachers(id) ON DELETE CASCADE,
  PRIMARY KEY (slot_id, teacher_id)
);

CREATE INDEX idx_slots_weekday_time ON slots(weekday, start_minute);
CREATE INDEX idx_slot_teachers_teacher ON slot_teachers(teacher_id);
"#;

const SCHEMA_V2: &str = r#"
CREATE TABLE subjects (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX idx_subjects_name ON subjects(name);

CREATE TABLE teacher_subjects (
  teacher_id INTEGER NOT NULL REFERENCES teachers(id) ON DELETE CASCADE,
  subject_id INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  PRIMARY KEY (teacher_id, subject_id)
);

CREATE INDEX idx_teacher_subjects_subject ON teacher_subjects(subject_id);

INSERT INTO subjects (name)
SELECT DISTINCT trim(subject)
FROM teachers
WHERE trim(subject) <> '';

INSERT INTO teacher_subjects (teacher_id, subject_id)
SELECT teachers.id, subjects.id
FROM teachers
JOIN subjects ON subjects.name = trim(teachers.subject)
WHERE trim(teachers.subject) <> '';

ALTER TABLE teachers DROP COLUMN subject;
"#;

const SCHEMA_V3: &str = r#"
CREATE TABLE positions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL CHECK (length(trim(name)) > 0),
  annual_hours INTEGER NOT NULL CHECK (annual_hours > 0),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX idx_positions_name ON positions(name);

ALTER TABLE teachers
  ADD COLUMN position_id INTEGER REFERENCES positions(id) ON DELETE SET NULL;
ALTER TABLE teachers
  ADD COLUMN rate_bp INTEGER NOT NULL DEFAULT 10000;
ALTER TABLE teachers
  ADD COLUMN planning_end_date TEXT;

CREATE INDEX idx_teachers_position ON teachers(position_id);
"#;

#[derive(Debug, Clone)]
struct LegacySlot {
    id: i64,
    weekday: i64,
    start_minute: i64,
    end_minute: i64,
    kind: String,
    title: String,
    description: String,
    created_at: String,
    updated_at: String,
}

fn migrate_to_v4(connection: &mut Connection) -> Result<(), MigrationError> {
    let legacy: Vec<LegacySlot> = {
        let mut statement = connection.prepare(
            "SELECT id, weekday, start_minute, end_minute, kind, title, description,
                    created_at, updated_at
             FROM slots",
        )?;
        statement
            .query_map([], |row| {
                Ok(LegacySlot {
                    id: row.get(0)?,
                    weekday: row.get(1)?,
                    start_minute: row.get(2)?,
                    end_minute: row.get(3)?,
                    kind: row.get(4)?,
                    title: row.get(5)?,
                    description: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?
    };

    let mut starts_by_weekday: HashMap<i64, Vec<i64>> = HashMap::new();
    for slot in &legacy {
        starts_by_weekday
            .entry(slot.weekday)
            .or_default()
            .push(slot.start_minute);
    }
    for starts in starts_by_weekday.values_mut() {
        starts.sort_unstable();
        starts.dedup();
    }
    for (weekday, starts) in &starts_by_weekday {
        if starts.len() > 5 {
            let label = Weekday::from_number(*weekday)
                .map(|weekday| weekday.long_label().to_string())
                .unwrap_or_else(|| weekday.to_string());
            return Err(MigrationError::TooManyPeriods {
                weekday: label,
                periods: starts.len(),
            });
        }
    }

    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE slot_types (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           name TEXT NOT NULL CHECK (length(trim(name)) > 0),
           counts_as_lesson INTEGER NOT NULL DEFAULT 1 CHECK (counts_as_lesson IN (0, 1)),
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE UNIQUE INDEX idx_slot_types_name ON slot_types(name);
         CREATE TABLE streams (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           name TEXT NOT NULL CHECK (length(trim(name)) > 0),
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE UNIQUE INDEX idx_streams_name ON streams(name);
         CREATE TABLE groups (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           name TEXT NOT NULL CHECK (length(trim(name)) > 0),
           stream_id INTEGER REFERENCES streams(id) ON DELETE SET NULL,
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE UNIQUE INDEX idx_groups_name ON groups(name);
         CREATE INDEX idx_groups_stream ON groups(stream_id);
         CREATE TABLE slot_groups (
           slot_id INTEGER NOT NULL REFERENCES slots(id) ON DELETE CASCADE,
           group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
           PRIMARY KEY (slot_id, group_id)
         );
         CREATE INDEX idx_slot_groups_group ON slot_groups(group_id);
         CREATE TABLE slot_controls (
           slot_id INTEGER NOT NULL REFERENCES slots(id) ON DELETE CASCADE,
           date TEXT NOT NULL,
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           PRIMARY KEY (slot_id, date)
         );
         INSERT INTO slot_types (name, counts_as_lesson) VALUES ('Занятие', 1), ('Перемена', 0);",
    )?;
    transaction.execute_batch("ALTER TABLE slots RENAME TO slots_v3;")?;

    let lesson_type: i64 = transaction.query_row(
        "SELECT id FROM slot_types WHERE name = 'Занятие'",
        [],
        |row| row.get(0),
    )?;
    let break_type: i64 = transaction.query_row(
        "SELECT id FROM slot_types WHERE name = 'Перемена'",
        [],
        |row| row.get(0),
    )?;

    transaction.execute_batch(
        "CREATE TABLE slots (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           weekday INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
           order_index INTEGER NOT NULL CHECK (order_index BETWEEN 1 AND 5),
           type_id INTEGER NOT NULL REFERENCES slot_types(id),
           duration_minutes INTEGER NOT NULL CHECK (duration_minutes BETWEEN 1 AND 1440),
           rating INTEGER CHECK (rating IS NULL OR rating BETWEEN 1 AND 5),
           title TEXT NOT NULL DEFAULT '',
           description TEXT NOT NULL DEFAULT '',
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE INDEX idx_slots_weekday_order ON slots(weekday, order_index);",
    )?;

    for slot in &legacy {
        let order_index = starts_by_weekday
            .get(&slot.weekday)
            .and_then(|starts| starts.iter().position(|start| *start == slot.start_minute))
            .map(|index| index as i64 + 1)
            .unwrap_or(1);
        let duration = (slot.end_minute - slot.start_minute).max(1);
        let type_id = if slot.kind == "break" {
            break_type
        } else {
            lesson_type
        };
        transaction.execute(
            "INSERT INTO slots (id, weekday, order_index, type_id, duration_minutes, rating,
                                title, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8, ?9)",
            params![
                slot.id,
                slot.weekday,
                order_index,
                type_id,
                duration,
                slot.title,
                slot.description,
                slot.created_at,
                slot.updated_at
            ],
        )?;
    }

    transaction.execute_batch("DROP TABLE slots_v3;")?;
    transaction.pragma_update(None, "user_version", 4)?;
    transaction.commit()?;
    Ok(())
}

pub fn migrate(connection: &mut Connection) -> Result<(), MigrationError> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;

    if version > SCHEMA_VERSION {
        return Err(MigrationError::Sqlite(
            rusqlite::Error::InvalidParameterName(format!(
                "Неподдерживаемая версия схемы БД: {version}"
            )),
        ));
    }

    if version == SCHEMA_VERSION {
        return Ok(());
    }

    if version == 0 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(SCHEMA_V1)?;
        transaction.execute_batch(SCHEMA_V2)?;
        transaction.execute_batch(SCHEMA_V3)?;
        transaction.pragma_update(None, "user_version", 3)?;
        transaction.commit()?;
    } else if version == 1 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(SCHEMA_V2)?;
        transaction.execute_batch(SCHEMA_V3)?;
        transaction.pragma_update(None, "user_version", 3)?;
        transaction.commit()?;
    } else if version == 2 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(SCHEMA_V3)?;
        transaction.pragma_update(None, "user_version", 3)?;
        transaction.commit()?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 4 {
        connection.execute_batch(
            "PRAGMA foreign_keys = OFF;
             PRAGMA legacy_alter_table = ON;",
        )?;
        let result = migrate_to_v4(connection);
        let _ = connection.execute_batch(
            "PRAGMA legacy_alter_table = OFF;
             PRAGMA foreign_keys = ON;",
        );
        result?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 5 {
        migrate_to_v5(connection)?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 6 {
        migrate_to_v6(connection)?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 7 {
        migrate_to_v7(connection)?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 8 {
        migrate_to_v8(connection)?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 9 {
        migrate_to_v9(connection)?;
    }

    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current < 10 {
        migrate_to_v10(connection)?;
    }

    Ok(())
}

fn migrate_to_v10(connection: &mut Connection) -> Result<(), MigrationError> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE subjects ADD COLUMN alias TEXT NOT NULL DEFAULT '';
         CREATE UNIQUE INDEX idx_subjects_alias ON subjects(alias) WHERE alias <> '';
         ALTER TABLE slot_types ADD COLUMN alias TEXT NOT NULL DEFAULT '';
         CREATE UNIQUE INDEX idx_slot_types_alias ON slot_types(alias) WHERE alias <> '';
         ALTER TABLE slots
           ADD COLUMN subject_id INTEGER REFERENCES subjects(id) ON DELETE SET NULL;
         CREATE INDEX idx_slots_subject ON slots(subject_id);",
    )?;
    transaction.pragma_update(None, "user_version", 10)?;
    transaction.commit()?;
    Ok(())
}

fn migrate_to_v9(connection: &mut Connection) -> Result<(), MigrationError> {
    let transaction = connection.transaction()?;
    transaction
        .execute_batch("ALTER TABLE slots ADD COLUMN topic_number TEXT NOT NULL DEFAULT '';")?;
    transaction.pragma_update(None, "user_version", 9)?;
    transaction.commit()?;
    Ok(())
}

fn migrate_to_v8(connection: &mut Connection) -> Result<(), MigrationError> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "UPDATE slots
         SET duration_minutes = MAX(1, CAST(ROUND(duration_minutes / 45.0) AS INTEGER)) * 45;",
    )?;
    transaction.pragma_update(None, "user_version", 8)?;
    transaction.commit()?;
    Ok(())
}

fn next_date_for_weekday(today: NaiveDate, weekday: Weekday) -> NaiveDate {
    let offset = (weekday.index() as i64 - Weekday::from_date(today).index() as i64).rem_euclid(7);
    today + Duration::days(offset)
}

fn migrate_to_v7(connection: &mut Connection) -> Result<(), MigrationError> {
    let today = Local::now().date_naive();
    let transaction = connection.transaction()?;
    let recurring: Vec<(i64, i64)> = {
        let mut statement =
            transaction.prepare("SELECT id, weekday FROM slots WHERE once_date IS NULL")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?
    };
    for (id, weekday_number) in recurring {
        let weekday = Weekday::from_number(weekday_number).unwrap_or(Weekday::Monday);
        let date = next_date_for_weekday(today, weekday);
        transaction.execute(
            "UPDATE slots SET once_date = ?1, weekday = ?2 WHERE id = ?3",
            params![date.format("%Y-%m-%d").to_string(), weekday.number(), id],
        )?;
    }

    let has_planning_end = transaction
        .prepare("PRAGMA table_info(teachers)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .any(|column| column == "planning_end_date");
    if has_planning_end {
        transaction.execute_batch("ALTER TABLE teachers DROP COLUMN planning_end_date;")?;
    }

    transaction.pragma_update(None, "user_version", 7)?;
    transaction.commit()?;
    Ok(())
}

fn migrate_to_v6(connection: &mut Connection) -> Result<(), MigrationError> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE locations (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           name TEXT NOT NULL CHECK (length(trim(name)) > 0),
           created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE UNIQUE INDEX idx_locations_name ON locations(name);
         ALTER TABLE slots
           ADD COLUMN location_id INTEGER REFERENCES locations(id) ON DELETE SET NULL;
         CREATE INDEX idx_slots_location ON slots(location_id);
         ALTER TABLE slots DROP COLUMN title;",
    )?;
    transaction.pragma_update(None, "user_version", 6)?;
    transaction.commit()?;
    Ok(())
}

fn migrate_to_v5(connection: &mut Connection) -> Result<(), MigrationError> {
    let transaction = connection.transaction()?;
    transaction.execute_batch("ALTER TABLE slots ADD COLUMN once_date TEXT;")?;
    transaction.pragma_update(None, "user_version", 5)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old_database(version: i64) -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        connection.execute_batch(SCHEMA_V1).unwrap();
        connection.execute_batch(SCHEMA_V2).unwrap();
        connection.execute_batch(SCHEMA_V3).unwrap();
        connection
            .pragma_update(None, "user_version", version)
            .unwrap();
        connection
    }

    #[test]
    fn migrates_fresh_database() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        migrate(&mut connection).unwrap();
        migrate(&mut connection).unwrap();

        let tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN
                 ('teachers', 'slots', 'slot_teachers', 'subjects', 'teacher_subjects',
                  'positions', 'slot_types', 'streams', 'groups', 'slot_groups', 'slot_controls', 'locations')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 12);
        let types: i64 = connection
            .query_row("SELECT COUNT(*) FROM slot_types", [], |row| row.get(0))
            .unwrap();
        assert_eq!(types, 2);
    }

    #[test]
    fn migrates_v3_slots_and_preserves_parallel_periods() {
        let mut connection = old_database(3);
        connection
            .execute(
                "INSERT INTO teachers (name, color) VALUES ('Иванов', '#2563EB')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO slots (weekday, start_minute, end_minute, kind, title)
                 VALUES (1, 540, 630, 'lesson', 'Математика')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO slot_teachers (slot_id, teacher_id) VALUES (1, 1)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO slots (weekday, start_minute, end_minute, kind, title)
                 VALUES (1, 540, 570, 'break', 'Перемена')",
                [],
            )
            .unwrap();

        migrate(&mut connection).unwrap();

        let rows: Vec<(i64, i64, i64, i64)> = connection
            .prepare(
                "SELECT weekday, order_index, duration_minutes, type_id FROM slots ORDER BY id",
            )
            .unwrap()
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].0, rows[0].1, rows[0].2), (1, 1, 90));
        assert_eq!((rows[1].0, rows[1].1, rows[1].2), (1, 1, 45));
        assert!(rows[0].3 != rows[1].3);
        let link: i64 = connection
            .query_row("SELECT COUNT(*) FROM slot_teachers", [], |row| row.get(0))
            .unwrap();
        assert_eq!(link, 1);
    }

    #[test]
    fn migrates_v1_and_v2_to_current_schema() {
        let mut v1 = Connection::open_in_memory().unwrap();
        v1.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        v1.execute_batch(SCHEMA_V1).unwrap();
        v1.execute(
            "INSERT INTO teachers (name, subject, color) VALUES ('Иванов', 'Математика', '#2563EB')",
            [],
        )
        .unwrap();
        v1.pragma_update(None, "user_version", 1).unwrap();
        migrate(&mut v1).unwrap();
        let subject: String = v1
            .query_row("SELECT name FROM subjects", [], |row| row.get(0))
            .unwrap();
        assert_eq!(subject, "Математика");
        let version: i64 = v1
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);

        let mut v2 = Connection::open_in_memory().unwrap();
        v2.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        v2.execute_batch(SCHEMA_V1).unwrap();
        v2.execute_batch(SCHEMA_V2).unwrap();
        v2.pragma_update(None, "user_version", 2).unwrap();
        migrate(&mut v2).unwrap();
        let version: i64 = v2
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let types: i64 = v2
            .query_row("SELECT COUNT(*) FROM slot_types", [], |row| row.get(0))
            .unwrap();
        assert_eq!(types, 2);
    }

    #[test]
    fn migrates_v4_with_one_off_column() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE slots (id INTEGER PRIMARY KEY, weekday INTEGER, title TEXT NOT NULL DEFAULT '', duration_minutes INTEGER NOT NULL DEFAULT 90);
                 INSERT INTO slots (id, weekday) VALUES (1, 6);
                 CREATE TABLE teachers (id INTEGER PRIMARY KEY, planning_end_date TEXT);
                 CREATE TABLE subjects (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
                 CREATE TABLE slot_types (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
            )
            .unwrap();
        connection.pragma_update(None, "user_version", 4).unwrap();

        migrate(&mut connection).unwrap();

        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let (once_date, location_id): (Option<String>, Option<i64>) = connection
            .query_row(
                "SELECT once_date, location_id FROM slots WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert!(once_date.is_some());
        assert_eq!(location_id, None);
        let has_title = connection
            .prepare("PRAGMA table_info(slots)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .iter()
            .any(|column| column == "title");
        assert!(!has_title);
        let has_planning_end = connection
            .prepare("PRAGMA table_info(teachers)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .iter()
            .any(|column| column == "planning_end_date");
        assert!(!has_planning_end);
    }

    #[test]
    fn aborts_when_more_than_five_periods_per_day() {
        let mut connection = old_database(3);
        for start in [540, 600, 660, 720, 780, 840] {
            connection
                .execute(
                    "INSERT INTO slots (weekday, start_minute, end_minute, kind) VALUES (1, ?1, ?2, 'lesson')",
                    params![start, start + 40],
                )
                .unwrap();
        }

        let error = migrate(&mut connection).unwrap_err();
        assert!(matches!(
            error,
            MigrationError::TooManyPeriods { periods: 6, .. }
        ));
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);
        let columns: Vec<String> = connection
            .prepare("PRAGMA table_info(slots)")
            .unwrap()
            .query_map([], |row| row.get(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(columns.contains(&"start_minute".to_string()));
    }

    #[test]
    fn v10_adds_aliases_subject_link_and_keeps_old_rows() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        connection
            .execute_batch(
                "CREATE TABLE subjects (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
                 INSERT INTO subjects (id, name) VALUES (1, 'Математика');
                 CREATE TABLE slot_types
                   (id INTEGER PRIMARY KEY, name TEXT NOT NULL, counts_as_lesson INTEGER NOT NULL);
                 INSERT INTO slot_types (id, name, counts_as_lesson) VALUES (1, 'Лекция', 1);
                 CREATE TABLE slots (id INTEGER PRIMARY KEY, type_id INTEGER NOT NULL);
                 INSERT INTO slots (id, type_id) VALUES (1, 1);",
            )
            .unwrap();

        migrate_to_v10(&mut connection).unwrap();

        let alias: String = connection
            .query_row("SELECT alias FROM subjects WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(alias.is_empty());
        let subject_id: Option<i64> = connection
            .query_row("SELECT subject_id FROM slots WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(subject_id, None);
        connection
            .execute("UPDATE subjects SET alias = 'мат' WHERE id = 1", [])
            .unwrap();
        assert!(
            connection
                .execute(
                    "INSERT INTO subjects (name, alias) VALUES ('Другой', 'мат')",
                    [],
                )
                .is_err()
        );
        connection
            .execute("UPDATE slots SET subject_id = 1 WHERE id = 1", [])
            .unwrap();
        connection
            .execute("DELETE FROM subjects WHERE id = 1", [])
            .unwrap();
        let subject_id: Option<i64> = connection
            .query_row("SELECT subject_id FROM slots WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(subject_id, None);
    }
}

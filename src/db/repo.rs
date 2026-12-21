use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};

use crate::db::migrations::{MigrationError, SCHEMA_VERSION, migrate};
use crate::domain::date::{format_db_date, parse_db_date};
use crate::domain::import::{ImportReport, SourceLesson};
use crate::domain::model::{
    Group, GroupId, Location, LocationId, Position, PositionId, Slot, SlotControl, SlotType,
    SlotTypeId, Stream, StreamId, Subject, SubjectId, Teacher, Weekday,
};
use crate::domain::validation::{
    SlotCandidate, ValidatedGroup, ValidatedLocation, ValidatedPosition, ValidatedSlotType,
    ValidatedStream, ValidatedSubject, ValidatedTeacher,
};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("Ошибка базы данных: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("{0}")]
    Migration(#[from] MigrationError),

    #[error("Не удалось создать каталог данных {path}: {source}")]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("Преподаватель с id {0} не найден")]
    TeacherNotFound(i64),
    #[error("Занятие с id {0} не найдено")]
    SlotNotFound(i64),
    #[error("Предмет с id {0} не найден")]
    SubjectNotFound(i64),
    #[error("Должность с id {0} не найдена")]
    PositionNotFound(i64),
    #[error("Тип занятия с id {0} не найден")]
    SlotTypeNotFound(i64),
    #[error("Поток с id {0} не найден")]
    StreamNotFound(i64),
    #[error("Группа с id {0} не найдена")]
    GroupNotFound(i64),
    #[error("Место проведения с id {0} не найдено")]
    LocationNotFound(i64),
    #[error("Тип занятия используется в расписании и не может быть удалён")]
    SlotTypeInUse(i64),
    #[error("Неподдерживаемая версия схемы БД: {0}")]
    UnsupportedSchema(i64),
    #[error("Повреждённые данные в БД: {0}")]
    CorruptData(String),
}

pub struct Database {
    connection: Connection,
    path: PathBuf,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let path = path.as_ref().to_path_buf();

        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|source| DbError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let mut connection = Connection::open(&path)?;
        configure(&connection)?;

        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if version > SCHEMA_VERSION {
            return Err(DbError::UnsupportedSchema(version));
        }

        migrate(&mut connection)?;

        Ok(Self { connection, path })
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let mut connection = Connection::open_in_memory()?;
        configure(&connection)?;
        migrate(&mut connection)?;

        Ok(Self {
            connection,
            path: PathBuf::from(":memory:"),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn teachers(&self) -> Result<Vec<Teacher>, DbError> {
        let mut subjects_by_teacher: HashMap<i64, Vec<SubjectId>> = HashMap::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT teacher_id, subject_id FROM teacher_subjects
                 ORDER BY teacher_id, subject_id",
            )?;
            let rows = statement
                .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            for row in rows {
                let (teacher_id, subject_id) = row?;
                subjects_by_teacher
                    .entry(teacher_id)
                    .or_default()
                    .push(subject_id);
            }
        }

        let mut statement = self.connection.prepare(
            "SELECT id, name, note, color, created_at, updated_at,
                    position_id, rate_bp
             FROM teachers",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, i64>(7)?,
            ))
        })?;

        let mut teachers = Vec::new();
        for row in rows {
            let (id, name, note, color, created_at, updated_at, position_id, rate_bp) = row?;

            let rate_bp = u32::try_from(rate_bp)
                .ok()
                .filter(|rate_bp| *rate_bp > 0)
                .ok_or_else(|| DbError::CorruptData("некорректная ставка".to_string()))?;

            teachers.push(Teacher {
                id,
                name,
                subject_ids: Vec::new(),
                position_id,
                rate_bp,
                note,
                color,
                created_at,
                updated_at,
            });
        }
        for teacher in &mut teachers {
            teacher.subject_ids = subjects_by_teacher.remove(&teacher.id).unwrap_or_default();
        }
        sort_by_name(&mut teachers, |teacher| &teacher.name);
        Ok(teachers)
    }

    pub fn subjects(&self) -> Result<Vec<Subject>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name, alias, created_at, updated_at FROM subjects")?;
        let mut subjects = statement
            .query_map([], |row| {
                Ok(Subject {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    alias: row.get(2)?,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        sort_by_name(&mut subjects, |subject| &subject.name);
        Ok(subjects)
    }

    pub fn positions(&self) -> Result<Vec<Position>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name, annual_hours, created_at, updated_at FROM positions")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        let mut positions = Vec::new();
        for row in rows {
            let (id, name, annual_hours, created_at, updated_at) = row?;
            let annual_hours = u32::try_from(annual_hours).map_err(|_| {
                DbError::CorruptData("некорректная норма часов должности".to_string())
            })?;
            positions.push(Position {
                id,
                name,
                annual_hours,
                created_at,
                updated_at,
            });
        }
        sort_by_name(&mut positions, |position| &position.name);
        Ok(positions)
    }

    pub fn slot_types(&self) -> Result<Vec<SlotType>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, alias, counts_as_lesson, created_at, updated_at FROM slot_types",
        )?;
        let mut types = statement
            .query_map([], |row| {
                Ok(SlotType {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    alias: row.get(2)?,
                    counts_as_lesson: row.get::<_, i64>(3)? != 0,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        sort_by_name(&mut types, |slot_type| &slot_type.name);
        Ok(types)
    }

    pub fn streams(&self) -> Result<Vec<Stream>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name, created_at, updated_at FROM streams")?;
        let mut streams = statement
            .query_map([], |row| {
                Ok(Stream {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        sort_by_name(&mut streams, |stream| &stream.name);
        Ok(streams)
    }

    pub fn groups(&self) -> Result<Vec<Group>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name, stream_id, created_at, updated_at FROM groups")?;
        let mut groups = statement
            .query_map([], |row| {
                Ok(Group {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    stream_id: row.get(2)?,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        sort_by_name(&mut groups, |group| &group.name);
        Ok(groups)
    }

    pub fn locations(&self) -> Result<Vec<Location>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, name, created_at, updated_at FROM locations")?;
        let mut locations = statement
            .query_map([], |row| {
                Ok(Location {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        sort_by_name(&mut locations, |location| &location.name);
        Ok(locations)
    }

    pub fn slots(&self) -> Result<Vec<Slot>, DbError> {
        let mut teachers: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT slot_id, teacher_id FROM slot_teachers ORDER BY slot_id, teacher_id",
            )?;
            let rows = statement
                .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            for row in rows {
                let (slot_id, teacher_id) = row?;
                teachers.entry(slot_id).or_default().push(teacher_id);
            }
        }
        let mut groups: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut statement = self
                .connection
                .prepare("SELECT slot_id, group_id FROM slot_groups ORDER BY slot_id, group_id")?;
            let rows = statement
                .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            for row in rows {
                let (slot_id, group_id) = row?;
                groups.entry(slot_id).or_default().push(group_id);
            }
        }

        let mut statement = self.connection.prepare(
            "SELECT id, weekday, order_index, type_id, duration_minutes, rating,
                    location_id, description, created_at, updated_at, once_date, topic_number,
                    subject_id
             FROM slots ORDER BY weekday, order_index, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, Option<i64>>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, Option<i64>>(12)?,
            ))
        })?;

        let mut slots = Vec::new();
        for row in rows {
            let (
                id,
                weekday,
                order_index,
                type_id,
                duration_minutes,
                rating,
                location_id,
                description,
                created_at,
                updated_at,
                once_date,
                topic_number,
                subject_id,
            ) = row?;
            let weekday = Weekday::from_number(weekday).ok_or_else(|| {
                DbError::CorruptData(format!("неизвестный день недели {weekday}"))
            })?;
            let once_date = once_date
                .map(|value| {
                    parse_db_date(&value).map_err(|_| {
                        DbError::CorruptData(format!("некорректная дата занятия: {value}"))
                    })
                })
                .transpose()?;
            let order_index = u8::try_from(order_index)
                .ok()
                .filter(|order| (1..=5).contains(order))
                .ok_or_else(|| DbError::CorruptData("некорректный порядок занятия".to_string()))?;
            let duration_minutes = u16::try_from(duration_minutes)
                .ok()
                .filter(|duration| (1..=1440).contains(duration))
                .ok_or_else(|| {
                    DbError::CorruptData("некорректная длительность занятия".to_string())
                })?;
            let rating = rating
                .map(|value| {
                    u8::try_from(value)
                        .ok()
                        .filter(|rating| (1..=5).contains(rating))
                        .ok_or_else(|| DbError::CorruptData("некорректный рейтинг".to_string()))
                })
                .transpose()?;

            slots.push(Slot {
                id,
                weekday,
                once_date,
                order_index,
                type_id,
                duration_minutes,
                rating,
                location_id,
                subject_id,
                topic_number,
                description,
                teacher_ids: teachers.remove(&id).unwrap_or_default(),
                group_ids: groups.remove(&id).unwrap_or_default(),
                created_at,
                updated_at,
            });
        }
        Ok(slots)
    }

    pub fn slot_controls(&self) -> Result<Vec<SlotControl>, DbError> {
        let mut statement = self
            .connection
            .prepare("SELECT slot_id, date FROM slot_controls ORDER BY date, slot_id")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut controls = Vec::new();
        for row in rows {
            let (slot_id, date) = row?;
            let date = parse_db_date(&date)
                .map_err(|_| DbError::CorruptData(format!("некорректная дата контроля: {date}")))?;
            controls.push(SlotControl { slot_id, date });
        }
        Ok(controls)
    }

    pub fn save_teacher(&mut self, teacher: &ValidatedTeacher) -> Result<i64, DbError> {
        let transaction = self.connection.transaction()?;
        let id = match teacher.id {
            Some(id) => {
                let changed = transaction.execute(
                    "UPDATE teachers
                     SET name = ?1, note = ?2, color = ?3,
                         position_id = ?4, rate_bp = ?5,
                         updated_at = CURRENT_TIMESTAMP
                     WHERE id = ?6",
                    params![
                        teacher.name,
                        teacher.note,
                        teacher.color,
                        teacher.position_id,
                        teacher.rate_bp,
                        id
                    ],
                )?;
                if changed == 0 {
                    return Err(DbError::TeacherNotFound(id));
                }
                id
            }
            None => {
                transaction.execute(
                    "INSERT INTO teachers (name, note, color, position_id, rate_bp)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        teacher.name,
                        teacher.note,
                        teacher.color,
                        teacher.position_id,
                        teacher.rate_bp
                    ],
                )?;
                transaction.last_insert_rowid()
            }
        };
        transaction.execute(
            "DELETE FROM teacher_subjects WHERE teacher_id = ?1",
            params![id],
        )?;
        {
            let mut statement = transaction
                .prepare("INSERT INTO teacher_subjects (teacher_id, subject_id) VALUES (?1, ?2)")?;
            for subject_id in &teacher.subject_ids {
                statement.execute(params![id, subject_id])?;
            }
        }
        transaction.commit()?;
        Ok(id)
    }

    pub fn save_subject(&mut self, subject: &ValidatedSubject) -> Result<i64, DbError> {
        match subject.id {
            Some(id) => {
                let changed = self.connection.execute(
                    "UPDATE subjects SET name = ?1, alias = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?3",
                    params![subject.name, subject.alias, id],
                )?;
                if changed == 0 {
                    return Err(DbError::SubjectNotFound(id));
                }
                Ok(id)
            }
            None => {
                self.connection.execute(
                    "INSERT INTO subjects (name, alias) VALUES (?1, ?2)",
                    params![subject.name, subject.alias],
                )?;
                Ok(self.connection.last_insert_rowid())
            }
        }
    }

    pub fn save_position(&mut self, position: &ValidatedPosition) -> Result<PositionId, DbError> {
        match position.id {
            Some(id) => {
                let changed = self.connection.execute(
                    "UPDATE positions SET name = ?1, annual_hours = ?2,
                     updated_at = CURRENT_TIMESTAMP WHERE id = ?3",
                    params![position.name, position.annual_hours, id],
                )?;
                if changed == 0 {
                    return Err(DbError::PositionNotFound(id));
                }
                Ok(id)
            }
            None => {
                self.connection.execute(
                    "INSERT INTO positions (name, annual_hours) VALUES (?1, ?2)",
                    params![position.name, position.annual_hours],
                )?;
                Ok(self.connection.last_insert_rowid())
            }
        }
    }

    pub fn save_slot_type(&mut self, slot_type: &ValidatedSlotType) -> Result<SlotTypeId, DbError> {
        match slot_type.id {
            Some(id) => {
                let changed = self.connection.execute(
                    "UPDATE slot_types SET name = ?1, alias = ?2, counts_as_lesson = ?3,
                     updated_at = CURRENT_TIMESTAMP WHERE id = ?4",
                    params![
                        slot_type.name,
                        slot_type.alias,
                        i64::from(slot_type.counts_as_lesson),
                        id
                    ],
                )?;
                if changed == 0 {
                    return Err(DbError::SlotTypeNotFound(id));
                }
                Ok(id)
            }
            None => {
                self.connection.execute(
                    "INSERT INTO slot_types (name, alias, counts_as_lesson) VALUES (?1, ?2, ?3)",
                    params![
                        slot_type.name,
                        slot_type.alias,
                        i64::from(slot_type.counts_as_lesson)
                    ],
                )?;
                Ok(self.connection.last_insert_rowid())
            }
        }
    }

    pub fn save_stream(&mut self, stream: &ValidatedStream) -> Result<StreamId, DbError> {
        match stream.id {
            Some(id) => {
                let changed = self.connection.execute(
                    "UPDATE streams SET name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                    params![stream.name, id],
                )?;
                if changed == 0 {
                    return Err(DbError::StreamNotFound(id));
                }
                Ok(id)
            }
            None => {
                self.connection.execute(
                    "INSERT INTO streams (name) VALUES (?1)",
                    params![stream.name],
                )?;
                Ok(self.connection.last_insert_rowid())
            }
        }
    }

    pub fn save_group(&mut self, group: &ValidatedGroup) -> Result<GroupId, DbError> {
        match group.id {
            Some(id) => {
                let changed = self.connection.execute(
                    "UPDATE groups SET name = ?1, stream_id = ?2,
                     updated_at = CURRENT_TIMESTAMP WHERE id = ?3",
                    params![group.name, group.stream_id, id],
                )?;
                if changed == 0 {
                    return Err(DbError::GroupNotFound(id));
                }
                Ok(id)
            }
            None => {
                self.connection.execute(
                    "INSERT INTO groups (name, stream_id) VALUES (?1, ?2)",
                    params![group.name, group.stream_id],
                )?;
                Ok(self.connection.last_insert_rowid())
            }
        }
    }

    pub fn save_location(&mut self, location: &ValidatedLocation) -> Result<LocationId, DbError> {
        match location.id {
            Some(id) => {
                let changed = self.connection.execute(
                    "UPDATE locations SET name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                    params![location.name, id],
                )?;
                if changed == 0 {
                    return Err(DbError::LocationNotFound(id));
                }
                Ok(id)
            }
            None => {
                self.connection.execute(
                    "INSERT INTO locations (name) VALUES (?1)",
                    params![location.name],
                )?;
                Ok(self.connection.last_insert_rowid())
            }
        }
    }

    pub fn delete_position(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM positions WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::PositionNotFound(id));
        }
        Ok(())
    }

    pub fn delete_subject(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM subjects WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::SubjectNotFound(id));
        }
        Ok(())
    }

    pub fn delete_slot_type(&mut self, id: i64) -> Result<(), DbError> {
        let used: i64 = self.connection.query_row(
            "SELECT COUNT(*) FROM slots WHERE type_id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        if used > 0 {
            return Err(DbError::SlotTypeInUse(id));
        }
        if self
            .connection
            .execute("DELETE FROM slot_types WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::SlotTypeNotFound(id));
        }
        Ok(())
    }

    pub fn delete_stream(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM streams WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::StreamNotFound(id));
        }
        Ok(())
    }

    pub fn delete_group(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM groups WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::GroupNotFound(id));
        }
        Ok(())
    }

    pub fn delete_location(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM locations WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::LocationNotFound(id));
        }
        Ok(())
    }

    pub fn delete_teacher(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM teachers WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::TeacherNotFound(id));
        }
        Ok(())
    }

    pub fn save_slot(&mut self, slot: &SlotCandidate) -> Result<i64, DbError> {
        let transaction = self.connection.transaction()?;
        let id = match slot.id {
            Some(id) => {
                let previous: Option<(i64, Option<String>)> = transaction
                    .query_row(
                        "SELECT weekday, once_date FROM slots WHERE id = ?1",
                        params![id],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()?;
                let Some((previous_weekday, previous_once_date)) = previous else {
                    return Err(DbError::SlotNotFound(id));
                };

                transaction.execute(
                    "UPDATE slots
                     SET weekday = ?1, order_index = ?2, type_id = ?3,
                         duration_minutes = ?4, rating = ?5, location_id = ?6,
                         description = ?7, once_date = ?8, topic_number = ?9,
                         subject_id = ?10, updated_at = CURRENT_TIMESTAMP
                     WHERE id = ?11",
                    params![
                        slot.weekday.number(),
                        slot.order_index,
                        slot.type_id,
                        slot.duration_minutes,
                        slot.rating,
                        slot.location_id,
                        slot.description,
                        slot.once_date.map(format_db_date),
                        slot.topic_number,
                        slot.subject_id,
                        id
                    ],
                )?;

                if previous_weekday != slot.weekday.number()
                    || previous_once_date != slot.once_date.map(format_db_date)
                {
                    transaction
                        .execute("DELETE FROM slot_controls WHERE slot_id = ?1", params![id])?;
                }
                id
            }
            None => {
                transaction.execute(
                    "INSERT INTO slots
                        (weekday, order_index, type_id, duration_minutes, rating, location_id,
                         description, once_date, topic_number, subject_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        slot.weekday.number(),
                        slot.order_index,
                        slot.type_id,
                        slot.duration_minutes,
                        slot.rating,
                        slot.location_id,
                        slot.description,
                        slot.once_date.map(format_db_date),
                        slot.topic_number,
                        slot.subject_id
                    ],
                )?;
                transaction.last_insert_rowid()
            }
        };

        transaction.execute("DELETE FROM slot_teachers WHERE slot_id = ?1", params![id])?;
        {
            let mut statement = transaction
                .prepare("INSERT INTO slot_teachers (slot_id, teacher_id) VALUES (?1, ?2)")?;
            for teacher_id in &slot.teacher_ids {
                statement.execute(params![id, teacher_id])?;
            }
        }
        transaction.execute("DELETE FROM slot_groups WHERE slot_id = ?1", params![id])?;
        {
            let mut statement = transaction
                .prepare("INSERT INTO slot_groups (slot_id, group_id) VALUES (?1, ?2)")?;
            for group_id in &slot.group_ids {
                statement.execute(params![id, group_id])?;
            }
        }
        transaction.commit()?;
        Ok(id)
    }

    pub fn delete_slot(&mut self, id: i64) -> Result<(), DbError> {
        if self
            .connection
            .execute("DELETE FROM slots WHERE id = ?1", params![id])?
            == 0
        {
            return Err(DbError::SlotNotFound(id));
        }
        Ok(())
    }

    pub fn delete_all_slots(&mut self) -> Result<usize, DbError> {
        let transaction = self.connection.transaction()?;
        let deleted = transaction.execute("DELETE FROM slots", [])?;
        transaction.commit()?;
        Ok(deleted)
    }

    pub fn set_slot_control(
        &mut self,
        slot_id: i64,
        date: NaiveDate,
        completed: bool,
    ) -> Result<(), DbError> {
        if completed {
            self.connection.execute(
                "INSERT OR IGNORE INTO slot_controls (slot_id, date) VALUES (?1, ?2)",
                params![slot_id, format_db_date(date)],
            )?;
        } else {
            self.connection.execute(
                "DELETE FROM slot_controls WHERE slot_id = ?1 AND date = ?2",
                params![slot_id, format_db_date(date)],
            )?;
        }
        Ok(())
    }

    pub fn preview_schedule_import(&self, rows: &[SourceLesson]) -> Result<ImportReport, DbError> {
        let catalog = crate::db::importer::ImportCatalog::load(self)?;
        crate::db::importer::run_import(&self.connection, catalog, false, rows)
    }

    pub fn import_schedule(&mut self, rows: &[SourceLesson]) -> Result<ImportReport, DbError> {
        // BEGIN вынесен отдельно, чтобы каталог и планирование читались уже
        // внутри той же транзакции, которая затем создаёт записи.
        self.connection.execute_batch("BEGIN IMMEDIATE")?;
        let result = (|| {
            let catalog = crate::db::importer::ImportCatalog::load(self)?;
            crate::db::importer::run_import(&self.connection, catalog, true, rows)
        })();
        match result {
            Ok(report) => {
                if let Err(error) = self.connection.execute_batch("COMMIT") {
                    let _ = self.connection.execute_batch("ROLLBACK");
                    return Err(error.into());
                }
                Ok(report)
            }
            Err(error) => {
                let _ = self.connection.execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }
}

fn sort_by_name<T>(items: &mut [T], name: impl Fn(&T) -> &str) {
    items.sort_by(|left, right| {
        name(left)
            .to_lowercase()
            .cmp(&name(right).to_lowercase())
            .then_with(|| name(left).cmp(name(right)))
    });
}

fn configure(connection: &Connection) -> Result<(), DbError> {
    connection.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::Weekday;
    use crate::domain::validation::{ValidatedSlotType, ValidatedTeacher};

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

    fn slot(teacher_ids: Vec<i64>) -> SlotCandidate {
        SlotCandidate {
            id: None,
            weekday: Weekday::Monday,
            once_date: None,
            order_index: 1,
            type_id: 1,
            duration_minutes: 90,
            rating: None,
            location_id: None,
            subject_id: None,
            topic_number: String::new(),
            description: "Алгебра".to_string(),
            teacher_ids,
            group_ids: Vec::new(),
        }
    }

    #[test]
    fn saves_slot_with_teachers_groups_and_clears_controls_on_day_change() {
        let mut database = Database::open_in_memory().unwrap();
        let first = database.save_teacher(&teacher("Иванов")).unwrap();
        let second = database.save_teacher(&teacher("Петров")).unwrap();
        let group = database
            .save_group(&ValidatedGroup {
                id: None,
                name: "ИС-1".to_string(),
                stream_id: None,
            })
            .unwrap();

        let mut candidate = slot(vec![first, second]);
        candidate.group_ids = vec![group];
        candidate.rating = Some(4);
        let id = database.save_slot(&candidate).unwrap();
        database
            .set_slot_control(id, NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(), true)
            .unwrap();

        let slots = database.slots().unwrap();
        assert_eq!(slots[0].teacher_ids, vec![first, second]);
        assert_eq!(slots[0].group_ids, vec![group]);
        assert_eq!(slots[0].rating, Some(4));
        assert_eq!(slots[0].duration_minutes, 90);
        assert_eq!(database.slot_controls().unwrap().len(), 1);

        candidate.id = Some(id);
        candidate.weekday = Weekday::Tuesday;
        database.save_slot(&candidate).unwrap();
        assert!(database.slot_controls().unwrap().is_empty());
    }

    #[test]
    fn dictionary_crud_and_delete_rules() {
        let mut database = Database::open_in_memory().unwrap();
        let stream = database
            .save_stream(&ValidatedStream {
                id: None,
                name: "ИТ".to_string(),
            })
            .unwrap();
        let group = database
            .save_group(&ValidatedGroup {
                id: None,
                name: "ИС-1".to_string(),
                stream_id: Some(stream),
            })
            .unwrap();
        database.delete_stream(stream).unwrap();
        assert_eq!(database.groups().unwrap()[0].stream_id, None);

        let slot_type = database
            .save_slot_type(&ValidatedSlotType {
                id: None,
                name: "Лекция".to_string(),
                alias: String::new(),
                counts_as_lesson: true,
            })
            .unwrap();
        let location = database
            .save_location(&ValidatedLocation {
                id: None,
                name: "Аудитория 101".to_string(),
            })
            .unwrap();
        let mut candidate = slot(Vec::new());
        candidate.type_id = slot_type;
        candidate.location_id = Some(location);
        database.save_slot(&candidate).unwrap();
        assert_eq!(database.slots().unwrap()[0].location_id, Some(location));
        assert!(database.delete_slot_type(slot_type).is_err());
        database.delete_location(location).unwrap();
        assert_eq!(database.slots().unwrap()[0].location_id, None);

        database.delete_group(group).unwrap();
        assert!(database.groups().unwrap().is_empty());
    }

    #[test]
    fn persists_to_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("schedule.db");
        {
            let mut database = Database::open(&path).unwrap();
            database.save_teacher(&teacher("Иванов")).unwrap();
        }
        let database = Database::open(&path).unwrap();
        assert_eq!(database.teachers().unwrap().len(), 1);
    }

    #[test]
    fn import_rolls_back_dictionaries_and_rows_after_database_error() {
        let mut database = Database::open_in_memory().unwrap();
        database
            .save_teacher(&teacher("Иванов Иван Иванович"))
            .unwrap();
        let parsed = crate::domain::import::parse_import_sheet(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import-schedule.xlsx"),
            "Расписание",
            "15",
        )
        .unwrap();
        let baseline_types = database.slot_types().unwrap().len();
        database
            .connection
            .execute_batch(
                "CREATE TRIGGER import_must_fail BEFORE INSERT ON slots
                 BEGIN SELECT RAISE(ABORT, 'искусственная ошибка импорта'); END;",
            )
            .unwrap();

        assert!(database.import_schedule(&parsed.lessons).is_err());

        assert!(database.slots().unwrap().is_empty());
        assert!(database.subjects().unwrap().is_empty());
        assert!(database.groups().unwrap().is_empty());
        assert!(database.streams().unwrap().is_empty());
        assert!(database.locations().unwrap().is_empty());
        assert_eq!(database.slot_types().unwrap().len(), baseline_types);
    }

    #[test]
    fn deleting_all_slots_keeps_dictionaries_and_removes_controls() {
        let mut database = Database::open_in_memory().unwrap();
        let teacher = database.save_teacher(&teacher("Иванов")).unwrap();
        let group = database
            .save_group(&ValidatedGroup {
                id: None,
                name: "ИС-1".to_string(),
                stream_id: None,
            })
            .unwrap();
        let mut candidate = slot(vec![teacher]);
        candidate.group_ids = vec![group];
        let slot_id = database.save_slot(&candidate).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        database.set_slot_control(slot_id, date, true).unwrap();
        database.save_slot(&slot(Vec::new())).unwrap();
        assert_eq!(database.slots().unwrap().len(), 2);
        assert_eq!(database.slot_controls().unwrap().len(), 1);

        assert_eq!(database.delete_all_slots().unwrap(), 2);

        assert!(database.slots().unwrap().is_empty());
        assert!(database.slot_controls().unwrap().is_empty());
        assert_eq!(database.teachers().unwrap().len(), 1);
        assert_eq!(database.groups().unwrap().len(), 1);
        assert_eq!(database.slot_types().unwrap().len(), 2);
        assert_eq!(database.delete_all_slots().unwrap(), 0);
    }
}

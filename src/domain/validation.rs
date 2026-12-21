use std::collections::{BTreeSet, HashSet};

use chrono::NaiveDate;

use crate::domain::date::{format_date_input, parse_date_input};
use crate::domain::import::canonical_alias;
use crate::domain::model::{
    Group, GroupId, Location, LocationId, Position, PositionId, Slot, SlotId, SlotType, SlotTypeId,
    Subject, SubjectId, Teacher, TeacherId, Weekday,
};

pub const TEACHER_NAME_MAX: usize = 120;
pub const SUBJECT_NAME_MAX: usize = 120;
pub const POSITION_NAME_MAX: usize = 120;
pub const POSITION_HOURS_MAX: u32 = 10_000;
pub const TEACHER_NOTE_MAX: usize = 500;
pub const SLOT_DESCRIPTION_MAX: usize = 2000;
pub const SLOT_TOPIC_NUMBER_MAX: usize = 40;
pub const DICTIONARY_NAME_MAX: usize = 120;
pub const ALIAS_MAX: usize = 40;
pub const SLOT_DURATION_HOURS_MAX: u16 = 32;
pub const RATE_MAX_BP: u32 = 50_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RateError {
    #[error("Укажите ставку числом, например 1 или 0,5")]
    Format,
    #[error("Ставка должна быть больше 0 и не больше 5")]
    Range,
}

pub fn parse_rate_bp(value: &str) -> Result<u32, RateError> {
    let normalized = value.trim().replace(',', ".");

    if normalized.is_empty() {
        return Err(RateError::Format);
    }

    let rate: f64 = normalized.parse().map_err(|_| RateError::Format)?;

    if !rate.is_finite() || rate <= 0.0 {
        return Err(RateError::Range);
    }

    let scaled = (rate * 10_000.0).round();

    if scaled > f64::from(RATE_MAX_BP) {
        return Err(RateError::Range);
    }

    Ok((scaled as u32).max(1))
}

pub fn format_rate_value(rate_bp: u32) -> String {
    let whole = rate_bp / 10_000;
    let fraction = rate_bp % 10_000;

    if fraction == 0 {
        whole.to_string()
    } else {
        let mut text = format!("{:04}", fraction);
        while text.ends_with('0') {
            text.pop();
        }
        format!("{whole},{text}")
    }
}

pub fn rate_label(rate_bp: u32) -> String {
    let value = format_rate_value(rate_bp);
    let whole = rate_bp / 10_000;

    if rate_bp.is_multiple_of(10_000) && whole == 1 {
        "1 ставка".to_string()
    } else {
        format!("{value} ставки")
    }
}

fn validate_name(name: &str, kind: &str) -> Result<String, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        Err(format!("Название {kind} не может быть пустым"))
    } else if name.chars().count() > DICTIONARY_NAME_MAX {
        Err(format!(
            "Название {kind} не должно быть длиннее {DICTIONARY_NAME_MAX} символов"
        ))
    } else {
        Ok(name)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PositionDraft {
    pub id: Option<PositionId>,
    pub name: String,
    pub annual_hours: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedPosition {
    pub id: Option<PositionId>,
    pub name: String,
    pub annual_hours: u32,
}

pub fn validate_position_draft(draft: &PositionDraft) -> Result<ValidatedPosition, Vec<String>> {
    let mut errors = Vec::new();
    let name = draft.name.trim().to_string();
    let hours = draft.annual_hours.trim();

    if name.is_empty() {
        errors.push("Название должности не может быть пустым".to_string());
    } else if name.chars().count() > POSITION_NAME_MAX {
        errors.push(format!(
            "Название должности не должно быть длиннее {POSITION_NAME_MAX} символов"
        ));
    }

    let annual_hours = if hours.is_empty() {
        errors.push("Укажите норму академических часов в год".to_string());
        None
    } else {
        match hours.parse::<u32>() {
            Ok(value) if (1..=POSITION_HOURS_MAX).contains(&value) => Some(value),
            _ => {
                errors.push(format!(
                    "Норма академических часов должна быть целым числом от 1 до {POSITION_HOURS_MAX}"
                ));
                None
            }
        }
    };

    if errors.is_empty() {
        Ok(ValidatedPosition {
            id: draft.id,
            name,
            annual_hours: annual_hours.unwrap_or_default(),
        })
    } else {
        Err(errors)
    }
}

#[derive(Debug, Clone, Default)]
pub struct TeacherDraft {
    pub id: Option<TeacherId>,
    pub name: String,
    pub subject_ids: Vec<SubjectId>,
    pub position_id: Option<PositionId>,
    pub rate: String,
    pub note: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedTeacher {
    pub id: Option<TeacherId>,
    pub name: String,
    pub subject_ids: Vec<SubjectId>,
    pub position_id: Option<PositionId>,
    pub rate_bp: u32,
    pub note: String,
    pub color: String,
}

pub fn validate_teacher_draft(
    draft: &TeacherDraft,
    subjects: &[Subject],
    positions: &[Position],
) -> Result<ValidatedTeacher, Vec<String>> {
    let mut errors = Vec::new();
    let name = draft.name.trim().to_string();
    let note = draft.note.trim().to_string();

    if name.is_empty() {
        errors.push("Имя преподавателя не может быть пустым".to_string());
    } else if name.chars().count() > TEACHER_NAME_MAX {
        errors.push(format!(
            "Имя преподавателя не должно быть длиннее {TEACHER_NAME_MAX} символов"
        ));
    }

    if note.chars().count() > TEACHER_NOTE_MAX {
        errors.push(format!(
            "Заметка не должна быть длиннее {TEACHER_NOTE_MAX} символов"
        ));
    }

    if !is_valid_color(&draft.color) {
        errors.push("Выберите цвет преподавателя".to_string());
    }

    let known_subjects: HashSet<SubjectId> = subjects.iter().map(|subject| subject.id).collect();
    let mut subject_ids = Vec::new();
    let mut seen = HashSet::new();

    for subject_id in &draft.subject_ids {
        if !known_subjects.contains(subject_id) {
            errors.push("Выбран неизвестный предмет".to_string());
        } else if seen.insert(*subject_id) {
            subject_ids.push(*subject_id);
        }
    }

    subject_ids.sort_unstable();

    if let Some(position_id) = draft.position_id
        && !positions.iter().any(|position| position.id == position_id)
    {
        errors.push("Выбрана неизвестная должность".to_string());
    }

    let rate_bp = match parse_rate_bp(&draft.rate) {
        Ok(rate_bp) => rate_bp,
        Err(error) => {
            errors.push(format!("Ставка: {error}"));
            10_000
        }
    };

    if errors.is_empty() {
        Ok(ValidatedTeacher {
            id: draft.id,
            name,
            subject_ids,
            position_id: draft.position_id,
            rate_bp,
            note,
            color: draft.color.trim().to_string(),
        })
    } else {
        Err(errors)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SubjectDraft {
    pub id: Option<SubjectId>,
    pub name: String,
    pub alias: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSubject {
    pub id: Option<SubjectId>,
    pub name: String,
    pub alias: String,
}

pub fn validate_subject_draft(draft: &SubjectDraft) -> Result<ValidatedSubject, Vec<String>> {
    let mut errors = Vec::new();
    let name = draft.name.trim().to_string();

    if name.is_empty() {
        errors.push("Название предмета не может быть пустым".to_string());
    } else if name.chars().count() > SUBJECT_NAME_MAX {
        errors.push(format!(
            "Название предмета не должно быть длиннее {SUBJECT_NAME_MAX} символов"
        ));
    }

    let alias = validated_alias(&draft.alias, &mut errors);

    if errors.is_empty() {
        Ok(ValidatedSubject {
            id: draft.id,
            name,
            alias: alias.unwrap_or_default(),
        })
    } else {
        Err(errors)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SlotTypeDraft {
    pub id: Option<SlotTypeId>,
    pub name: String,
    pub alias: String,
    pub counts_as_lesson: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSlotType {
    pub id: Option<SlotTypeId>,
    pub name: String,
    pub alias: String,
    pub counts_as_lesson: bool,
}

pub fn validate_slot_type_draft(draft: &SlotTypeDraft) -> Result<ValidatedSlotType, Vec<String>> {
    let mut errors = Vec::new();
    let name = validate_name(&draft.name, "типа занятия")
        .map_err(|error| {
            errors.push(error);
        })
        .ok();
    let alias = validated_alias(&draft.alias, &mut errors);
    match name {
        Some(name) if errors.is_empty() => Ok(ValidatedSlotType {
            id: draft.id,
            name,
            alias: alias.unwrap_or_default(),
            counts_as_lesson: draft.counts_as_lesson,
        }),
        _ => Err(errors),
    }
}

fn validated_alias(value: &str, errors: &mut Vec<String>) -> Option<String> {
    let alias = canonical_alias(value);
    if alias.chars().count() > ALIAS_MAX {
        errors.push(format!(
            "Сокращение для импорта не должно быть длиннее {ALIAS_MAX} символов"
        ));
        None
    } else {
        Some(alias)
    }
}

#[derive(Debug, Clone, Default)]
pub struct StreamDraft {
    pub id: Option<crate::domain::model::StreamId>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedStream {
    pub id: Option<crate::domain::model::StreamId>,
    pub name: String,
}

pub fn validate_stream_draft(draft: &StreamDraft) -> Result<ValidatedStream, Vec<String>> {
    match validate_name(&draft.name, "потока") {
        Ok(name) => Ok(ValidatedStream { id: draft.id, name }),
        Err(error) => Err(vec![error]),
    }
}

#[derive(Debug, Clone, Default)]
pub struct LocationDraft {
    pub id: Option<LocationId>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedLocation {
    pub id: Option<LocationId>,
    pub name: String,
}

pub fn validate_location_draft(draft: &LocationDraft) -> Result<ValidatedLocation, Vec<String>> {
    match validate_name(&draft.name, "места проведения") {
        Ok(name) => Ok(ValidatedLocation { id: draft.id, name }),
        Err(error) => Err(vec![error]),
    }
}

#[derive(Debug, Clone, Default)]
pub struct GroupDraft {
    pub id: Option<GroupId>,
    pub name: String,
    pub stream_id: Option<crate::domain::model::StreamId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedGroup {
    pub id: Option<GroupId>,
    pub name: String,
    pub stream_id: Option<crate::domain::model::StreamId>,
}

pub fn validate_group_draft(
    draft: &GroupDraft,
    streams: &[crate::domain::model::Stream],
) -> Result<ValidatedGroup, Vec<String>> {
    let mut errors = Vec::new();
    let name = match validate_name(&draft.name, "группы") {
        Ok(name) => Some(name),
        Err(error) => {
            errors.push(error);
            None
        }
    };

    if let Some(stream_id) = draft.stream_id
        && !streams.iter().any(|stream| stream.id == stream_id)
    {
        errors.push("Выбран неизвестный поток".to_string());
    }

    match name {
        Some(name) if errors.is_empty() => Ok(ValidatedGroup {
            id: draft.id,
            name,
            stream_id: draft.stream_id,
        }),
        _ => Err(errors),
    }
}

fn is_valid_color(color: &str) -> bool {
    let color = color.trim();
    color.len() == 7
        && color.starts_with('#')
        && color[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

#[derive(Debug, Clone)]
pub struct SlotDraft {
    pub id: Option<SlotId>,
    pub weekday: Weekday,
    pub once_date: String,
    pub order: String,
    pub type_id: Option<SlotTypeId>,
    pub duration: String,
    pub rating: String,
    pub location_id: Option<LocationId>,
    pub subject_id: Option<SubjectId>,
    pub topic_number: String,
    pub description: String,
    pub teacher_ids: Vec<TeacherId>,
    pub group_ids: Vec<GroupId>,
}

impl Default for SlotDraft {
    fn default() -> Self {
        Self {
            id: None,
            weekday: Weekday::Monday,
            once_date: String::new(),
            order: "1".to_string(),
            type_id: None,
            duration: "2".to_string(),
            rating: String::new(),
            location_id: None,
            subject_id: None,
            topic_number: String::new(),
            description: String::new(),
            teacher_ids: Vec::new(),
            group_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotCandidate {
    pub id: Option<SlotId>,
    pub weekday: Weekday,
    pub once_date: Option<NaiveDate>,
    pub order_index: u8,
    pub type_id: SlotTypeId,
    pub duration_minutes: u16,
    pub rating: Option<u8>,
    pub location_id: Option<LocationId>,
    pub subject_id: Option<SubjectId>,
    pub topic_number: String,
    pub description: String,
    pub teacher_ids: Vec<TeacherId>,
    pub group_ids: Vec<GroupId>,
}

impl SlotDraft {
    pub fn validate(
        &self,
        teachers: &[Teacher],
        groups: &[Group],
        slot_types: &[SlotType],
        locations: &[Location],
        subjects: &[Subject],
    ) -> Result<SlotCandidate, Vec<String>> {
        let mut errors = Vec::new();
        let mut weekday = self.weekday;
        let once_date = match parse_date_input(&self.once_date) {
            Ok(Some(date)) => {
                weekday = Weekday::from_date(date);
                Some(date)
            }
            Ok(None) => {
                errors.push("Укажите дату занятия".to_string());
                None
            }
            Err(error) => {
                errors.push(format!("Дата занятия: {error}"));
                None
            }
        };

        let order = match self.order.trim().parse::<u8>() {
            Ok(value) if (1..=5).contains(&value) => Some(value),
            _ => {
                errors.push("Порядок занятия должен быть числом от 1 до 5".to_string());
                None
            }
        };

        let duration = match self.duration.trim().parse::<u16>() {
            Ok(hours) if (1..=SLOT_DURATION_HOURS_MAX).contains(&hours) => {
                Some(hours.saturating_mul(45))
            }
            _ => {
                errors.push(format!(
                    "Длительность должна быть целым числом академических часов от 1 до {SLOT_DURATION_HOURS_MAX}"
                ));
                None
            }
        };

        let rating = if self.rating.trim().is_empty() {
            Some(None)
        } else {
            match self.rating.trim().parse::<u8>() {
                Ok(value) if (1..=5).contains(&value) => Some(Some(value)),
                _ => {
                    errors.push("Рейтинг должен быть числом от 1 до 5 или пустым".to_string());
                    None
                }
            }
        };

        let type_id = match self.type_id {
            Some(type_id) if slot_types.iter().any(|slot_type| slot_type.id == type_id) => {
                Some(type_id)
            }
            _ => {
                errors.push("Выберите тип занятия".to_string());
                None
            }
        };

        let topic_number = self.topic_number.trim().to_string();
        let description = self.description.trim().to_string();

        if topic_number.chars().count() > SLOT_TOPIC_NUMBER_MAX {
            errors.push(format!(
                "Номер темы не должен быть длиннее {SLOT_TOPIC_NUMBER_MAX} символов"
            ));
        }

        if let Some(location_id) = self.location_id
            && !locations.iter().any(|location| location.id == location_id)
        {
            errors.push("Выбрано неизвестное место проведения".to_string());
        }
        if let Some(subject_id) = self.subject_id
            && !subjects.iter().any(|subject| subject.id == subject_id)
        {
            errors.push("Выбрана неизвестная дисциплина".to_string());
        }

        if description.chars().count() > SLOT_DESCRIPTION_MAX {
            errors.push(format!(
                "Описание не должно быть длиннее {SLOT_DESCRIPTION_MAX} символов"
            ));
        }

        let known_teachers: HashSet<TeacherId> =
            teachers.iter().map(|teacher| teacher.id).collect();
        let mut teacher_ids = Vec::new();
        let mut seen = HashSet::new();
        for teacher_id in &self.teacher_ids {
            if !known_teachers.contains(teacher_id) {
                errors.push("Выбран неизвестный преподаватель".to_string());
            } else if seen.insert(*teacher_id) {
                teacher_ids.push(*teacher_id);
            }
        }
        teacher_ids.sort_unstable();

        let known_groups: HashSet<GroupId> = groups.iter().map(|group| group.id).collect();
        let mut group_ids = Vec::new();
        let mut seen = HashSet::new();
        for group_id in &self.group_ids {
            if !known_groups.contains(group_id) {
                errors.push("Выбрана неизвестная группа".to_string());
            } else if seen.insert(*group_id) {
                group_ids.push(*group_id);
            }
        }
        group_ids.sort_unstable();

        match (order, type_id, duration, rating) {
            (Some(order_index), Some(type_id), Some(duration_minutes), Some(rating))
                if errors.is_empty() =>
            {
                Ok(SlotCandidate {
                    id: self.id,
                    weekday,
                    once_date,
                    order_index,
                    type_id,
                    duration_minutes,
                    rating,
                    location_id: self.location_id,
                    subject_id: self.subject_id,
                    topic_number,
                    description,
                    teacher_ids,
                    group_ids,
                })
            }
            _ => Err(errors),
        }
    }
}

pub fn validate_slot_draft(
    draft: &SlotDraft,
    teachers: &[Teacher],
    groups: &[Group],
    slot_types: &[SlotType],
    locations: &[Location],
    subjects: &[Subject],
) -> Result<SlotCandidate, Vec<String>> {
    draft.validate(teachers, groups, slot_types, locations, subjects)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotConflictKind {
    Teacher(TeacherId),
    Group(GroupId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotConflict {
    pub kind: SlotConflictKind,
    pub message: String,
}

impl std::fmt::Display for SlotConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

fn occurrences_collide(candidate: &SlotCandidate, existing: &Slot) -> bool {
    match (candidate.once_date, existing.once_date) {
        (Some(candidate_date), Some(existing_date)) => candidate_date == existing_date,
        (Some(candidate_date), None) => existing.weekday == Weekday::from_date(candidate_date),
        (None, Some(existing_date)) => candidate.weekday == Weekday::from_date(existing_date),
        (None, None) => candidate.weekday == existing.weekday,
    }
}

pub fn find_conflicts(
    candidate: &SlotCandidate,
    existing: &[Slot],
    teachers: &[Teacher],
    groups: &[Group],
) -> Vec<SlotConflict> {
    let teacher_names: std::collections::HashMap<TeacherId, &str> = teachers
        .iter()
        .map(|teacher| (teacher.id, teacher.display_name()))
        .collect();
    let group_names: std::collections::HashMap<GroupId, &str> = groups
        .iter()
        .map(|group| (group.id, group.name.as_str()))
        .collect();

    let mut conflicts = Vec::new();
    let mut seen = BTreeSet::new();

    for slot in existing {
        if Some(slot.id) == candidate.id
            || slot.order_index != candidate.order_index
            || !occurrences_collide(candidate, slot)
        {
            continue;
        }

        for teacher_id in &candidate.teacher_ids {
            if slot.has_teacher(*teacher_id)
                && let Some(name) = teacher_names.get(teacher_id)
                && seen.insert((*teacher_id, slot.id))
            {
                conflicts.push(SlotConflict {
                    kind: SlotConflictKind::Teacher(*teacher_id),
                    message: format_teacher_conflict(name, candidate),
                });
            }
        }

        for group_id in &candidate.group_ids {
            if slot.has_group(*group_id)
                && let Some(name) = group_names.get(group_id)
                && seen.insert((-*group_id, slot.id))
            {
                conflicts.push(SlotConflict {
                    kind: SlotConflictKind::Group(*group_id),
                    message: format_group_conflict(name, candidate),
                });
            }
        }
    }

    conflicts
}

fn format_teacher_conflict(name: &str, candidate: &SlotCandidate) -> String {
    match candidate.once_date {
        Some(date) => format!(
            "{name}: порядок {} на {} уже занят другим занятием",
            candidate.order_index,
            format_date_input(date)
        ),
        None => format!(
            "{name}: порядок {} в повторяющемся дне недели «{}» уже занят другим занятием",
            candidate.order_index,
            candidate.weekday.short_label()
        ),
    }
}

fn format_group_conflict(name: &str, candidate: &SlotCandidate) -> String {
    match candidate.once_date {
        Some(date) => format!(
            "Группа {name}: порядок {} на {} уже занят другим занятием",
            candidate.order_index,
            format_date_input(date)
        ),
        None => format!(
            "Группа {name}: порядок {} в повторяющемся дне недели «{}» уже занят другим занятием",
            candidate.order_index,
            candidate.weekday.short_label()
        ),
    }
}

pub fn validation_message(errors: &[String]) -> String {
    errors.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teacher(id: i64, name: &str) -> Teacher {
        Teacher {
            id,
            name: name.to_string(),
            subject_ids: Vec::new(),
            position_id: None,
            rate_bp: 10_000,
            note: String::new(),
            color: "#2563EB".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn group(id: i64, name: &str) -> Group {
        Group {
            id,
            name: name.to_string(),
            stream_id: None,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn location(id: i64) -> Location {
        Location {
            id,
            name: "Аудитория 101".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn slot_type(id: i64) -> SlotType {
        SlotType {
            id,
            name: "Занятие".to_string(),
            alias: String::new(),
            counts_as_lesson: true,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn slot(id: i64, weekday: Weekday, order: u8, teachers: Vec<i64>) -> Slot {
        Slot {
            id,
            weekday,
            once_date: None,
            order_index: order,
            type_id: 1,
            duration_minutes: 90,
            rating: None,
            location_id: Some(1),
            subject_id: None,
            topic_number: String::new(),
            description: String::new(),
            teacher_ids: teachers,
            group_ids: Vec::new(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn validates_slot_order_duration_and_rating() {
        let types = vec![slot_type(1)];
        let draft = SlotDraft {
            type_id: Some(1),
            order: "6".into(),
            duration: "0".into(),
            rating: "9".into(),
            ..SlotDraft::default()
        };
        let errors = draft.validate(&[], &[], &types, &[], &[]).unwrap_err();
        assert!(errors.iter().any(|error| error.contains("Порядок")));
        assert!(errors.iter().any(|error| error.contains("Длительность")));
        assert!(errors.iter().any(|error| error.contains("Рейтинг")));

        let valid = SlotDraft {
            type_id: Some(1),
            rating: "5".into(),
            once_date: "01.12.2026".into(),
            ..SlotDraft::default()
        };
        let candidate = valid.validate(&[], &[], &types, &[], &[]).unwrap();
        assert_eq!(candidate.order_index, 1);
        assert_eq!(candidate.rating, Some(5));
        assert_eq!(candidate.duration_minutes, 90);
    }

    #[test]
    fn validates_known_slot_location() {
        let draft = SlotDraft {
            type_id: Some(1),
            location_id: Some(9),
            once_date: "01.12.2026".into(),
            ..SlotDraft::default()
        };
        let errors = draft
            .validate(&[], &[], &[slot_type(1)], &[location(1)], &[])
            .unwrap_err();
        assert!(errors.iter().any(|error| error.contains("место")));

        let draft = SlotDraft {
            type_id: Some(1),
            location_id: Some(1),
            once_date: "01.12.2026".into(),
            ..SlotDraft::default()
        };
        let candidate = draft
            .validate(&[], &[], &[slot_type(1)], &[location(1)], &[])
            .unwrap();
        assert_eq!(candidate.location_id, Some(1));
    }

    #[test]
    fn resolves_teacher_and_group_conflicts() {
        let teachers = vec![teacher(1, "Иванов"), teacher(2, "Петров")];
        let groups = vec![group(5, "ИС-1")];
        let mut first = slot(10, Weekday::Monday, 1, vec![1]);
        first.group_ids = vec![5];
        let existing = vec![
            first,
            slot(11, Weekday::Monday, 2, vec![1]),
            slot(12, Weekday::Tuesday, 1, vec![2]),
        ];
        let draft = SlotDraft {
            type_id: Some(1),
            weekday: Weekday::Monday,
            once_date: "07.12.2026".into(),
            order: "1".into(),
            teacher_ids: vec![1, 2],
            group_ids: vec![5],
            ..SlotDraft::default()
        };
        let candidate = draft
            .validate(&teachers, &groups, &[slot_type(1)], &[], &[])
            .unwrap();
        let conflicts = find_conflicts(&candidate, &existing, &teachers, &groups);
        assert_eq!(conflicts.len(), 2);
        assert!(
            conflicts
                .iter()
                .any(|conflict| conflict.message.contains("Иванов"))
        );
        assert!(
            conflicts
                .iter()
                .any(|conflict| conflict.message.contains("ИС-1"))
        );
        assert!(
            conflicts
                .iter()
                .all(|conflict| conflict.message.contains("07.12.2026"))
        );
        assert!(
            conflicts
                .iter()
                .all(|conflict| !conflict.message.contains("день «"))
        );
    }

    #[test]
    fn editing_slot_ignores_itself() {
        let teachers = vec![teacher(1, "Иванов")];
        let groups = vec![group(5, "ИС-1")];
        let existing = vec![slot(10, Weekday::Monday, 1, vec![1])];
        let draft = SlotDraft {
            id: Some(10),
            type_id: Some(1),
            once_date: "07.12.2026".into(),
            teacher_ids: vec![1],
            ..SlotDraft::default()
        };
        let candidate = draft
            .validate(&teachers, &groups, &[slot_type(1)], &[], &[])
            .unwrap();
        assert!(find_conflicts(&candidate, &existing, &teachers, &groups).is_empty());
    }

    #[test]
    fn one_off_slot_uses_its_date_and_conflicts_only_on_that_date() {
        let teachers = vec![teacher(1, "Иванов")];
        let groups = vec![group(5, "ИС-1")];
        let types = vec![slot_type(1)];
        let recurring = slot(10, Weekday::Saturday, 1, vec![1]);

        let draft = SlotDraft {
            type_id: Some(1),
            weekday: Weekday::Monday,
            once_date: "19.12.2026".into(),
            teacher_ids: vec![1],
            ..SlotDraft::default()
        };
        let candidate = draft
            .validate(&teachers, &groups, &types, &[location(1)], &[])
            .unwrap();
        assert_eq!(candidate.weekday, Weekday::Saturday);
        assert_eq!(candidate.once_date, NaiveDate::from_ymd_opt(2026, 12, 19));
        assert_eq!(
            find_conflicts(
                &candidate,
                std::slice::from_ref(&recurring),
                &teachers,
                &groups
            )
            .len(),
            1
        );

        let another_draft = SlotDraft {
            id: Some(11),
            once_date: "26.12.2026".into(),
            ..draft
        };
        let another = another_draft
            .validate(&teachers, &groups, &types, &[location(1)], &[])
            .unwrap();
        let first_one_off = Slot {
            id: 11,
            weekday: Weekday::Saturday,
            once_date: Some(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()),
            order_index: 1,
            type_id: 1,
            duration_minutes: 90,
            rating: None,
            location_id: Some(1),
            subject_id: None,
            topic_number: String::new(),
            description: String::new(),
            teacher_ids: vec![1],
            group_ids: Vec::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        assert!(find_conflicts(&another, &[first_one_off], &teachers, &groups).is_empty());
    }

    #[test]
    fn validates_slot_type_and_group() {
        let slot_type = validate_slot_type_draft(&SlotTypeDraft {
            name: "  Лекция ".into(),
            counts_as_lesson: true,
            ..SlotTypeDraft::default()
        })
        .unwrap();
        assert_eq!(slot_type.name, "Лекция");
        assert!(validate_slot_type_draft(&SlotTypeDraft::default()).is_err());

        let group = validate_group_draft(
            &GroupDraft {
                name: "ИС-1".into(),
                stream_id: Some(3),
                ..GroupDraft::default()
            },
            &[],
        );
        assert!(group.is_err());
    }
}

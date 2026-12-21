//! Расчет аудиторной нагрузки по датированным занятиям.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;

use crate::domain::model::{Location, LocationId, Slot, SlotType, SlotTypeId, Teacher, TeacherId};
use crate::domain::workload::slot_counts_as_lesson;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPeriod {
    from: NaiveDate,
    to: NaiveDate,
}

impl ReportPeriod {
    /// Создает допустимый включительный период.
    pub fn new(from: NaiveDate, to: NaiveDate) -> Option<Self> {
        (from <= to).then_some(Self { from, to })
    }

    pub fn from(self) -> NaiveDate {
        self.from
    }

    pub fn to(self) -> NaiveDate {
        self.to
    }

    fn contains(self, date: NaiveDate) -> bool {
        self.from <= date && date <= self.to
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeacherScope {
    All,
    Only(TeacherId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditoriumDetail {
    pub slot_type_id: SlotTypeId,
    pub location_id: Option<LocationId>,
    pub lessons: u64,
    pub minutes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeacherAuditoriumLoad {
    pub teacher_id: TeacherId,
    pub details: Vec<AuditoriumDetail>,
    pub total_lessons: u64,
    pub total_minutes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuditoriumReport {
    pub teachers: Vec<TeacherAuditoriumLoad>,
}

impl AuditoriumReport {
    pub fn is_empty(&self) -> bool {
        self.teachers.is_empty()
    }
}

/// Суммирует занятия выбранных преподавателей по типу и месту.
///
/// Каждое занятие полностью учитывается у каждого назначенного преподавателя.
/// Число групп и продолжительность не умножают количество занятий.
pub fn auditorium_report(
    period: ReportPeriod,
    scope: TeacherScope,
    teachers: &[Teacher],
    slots: &[Slot],
    slot_types: &[SlotType],
    locations: &[Location],
) -> AuditoriumReport {
    let teachers_by_id: HashMap<TeacherId, &Teacher> = teachers
        .iter()
        .map(|teacher| (teacher.id, teacher))
        .collect();
    let mut totals: BTreeMap<(TeacherId, SlotTypeId, Option<LocationId>), (u64, u64)> =
        BTreeMap::new();

    for slot in slots {
        let Some(date) = slot.once_date else {
            continue;
        };
        if !period.contains(date) || !slot_counts_as_lesson(slot, slot_types) {
            continue;
        }

        for teacher_id in &slot.teacher_ids {
            if !teachers_by_id.contains_key(teacher_id)
                || matches!(scope, TeacherScope::Only(selected) if selected != *teacher_id)
            {
                continue;
            }

            let (lessons, minutes) = totals
                .entry((*teacher_id, slot.type_id, slot.location_id))
                .or_default();
            *lessons = lessons.saturating_add(1);
            *minutes = minutes.saturating_add(u64::from(slot.duration_minutes));
        }
    }

    let type_names: HashMap<SlotTypeId, String> = slot_types
        .iter()
        .map(|slot_type| (slot_type.id, slot_type.name.to_lowercase()))
        .collect();
    let location_names: HashMap<LocationId, String> = locations
        .iter()
        .map(|location| (location.id, location.name.to_lowercase()))
        .collect();
    let mut by_teacher: BTreeMap<TeacherId, Vec<AuditoriumDetail>> = BTreeMap::new();

    for ((teacher_id, slot_type_id, location_id), (lessons, minutes)) in totals {
        by_teacher
            .entry(teacher_id)
            .or_default()
            .push(AuditoriumDetail {
                slot_type_id,
                location_id,
                lessons,
                minutes,
            });
    }

    let mut rows: Vec<TeacherAuditoriumLoad> = by_teacher
        .into_iter()
        .filter_map(|(teacher_id, mut details)| {
            details.sort_by(|left, right| {
                let left_type = type_names
                    .get(&left.slot_type_id)
                    .map(String::as_str)
                    .unwrap_or("");
                let right_type = type_names
                    .get(&right.slot_type_id)
                    .map(String::as_str)
                    .unwrap_or("");

                left_type
                    .cmp(right_type)
                    .then_with(|| match (left.location_id, right.location_id) {
                        (Some(left_id), Some(right_id)) => location_names
                            .get(&left_id)
                            .map(String::as_str)
                            .unwrap_or("")
                            .cmp(
                                location_names
                                    .get(&right_id)
                                    .map(String::as_str)
                                    .unwrap_or(""),
                            ),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    })
                    .then_with(|| left.slot_type_id.cmp(&right.slot_type_id))
                    .then_with(|| left.location_id.cmp(&right.location_id))
            });

            let total_lessons = details
                .iter()
                .fold(0_u64, |sum, detail| sum.saturating_add(detail.lessons));
            let total_minutes = details
                .iter()
                .fold(0_u64, |sum, detail| sum.saturating_add(detail.minutes));

            teachers_by_id
                .get(&teacher_id)
                .map(|_teacher| TeacherAuditoriumLoad {
                    teacher_id,
                    details,
                    total_lessons,
                    total_minutes,
                })
        })
        .collect();

    // Имена важнее внутренних идентификаторов: порядок должен быть понятен
    // пользователю и совпадать с остальными списками преподавателей.
    rows.sort_by_key(|row| {
        (
            teachers_by_id
                .get(&row.teacher_id)
                .map(|teacher| teacher.display_name().to_lowercase())
                .unwrap_or_default(),
            row.teacher_id,
        )
    });

    AuditoriumReport { teachers: rows }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::Weekday;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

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

    fn slot_type(id: i64, name: &str, counts_as_lesson: bool) -> SlotType {
        SlotType {
            id,
            name: name.to_string(),
            alias: String::new(),
            counts_as_lesson,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn location(id: i64, name: &str) -> Location {
        Location {
            id,
            name: name.to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn slot(
        id: i64,
        date: NaiveDate,
        type_id: i64,
        location_id: Option<i64>,
        duration_minutes: u16,
        teacher_ids: Vec<i64>,
    ) -> Slot {
        Slot {
            id,
            weekday: Weekday::from_date(date),
            once_date: Some(date),
            order_index: 1,
            type_id,
            duration_minutes,
            rating: None,
            location_id,
            subject_id: None,
            topic_number: String::new(),
            description: String::new(),
            teacher_ids,
            group_ids: vec![1, 2],
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn period() -> ReportPeriod {
        ReportPeriod::new(date(2026, 12, 1), date(2026, 12, 31)).unwrap()
    }

    #[test]
    fn groups_lessons_by_type_and_location_and_sums_teacher_totals() {
        let teachers = vec![teacher(1, "Иванов")];
        let types = vec![
            slot_type(1, "Лекция", true),
            slot_type(2, "Практика", true),
            slot_type(3, "Перемена", false),
        ];
        let locations = vec![location(10, "Аудитория 101"), location(11, "Аудитория 202")];
        let slots = vec![
            slot(1, date(2026, 12, 1), 1, Some(10), 90, vec![1]),
            slot(2, date(2026, 12, 2), 1, Some(10), 45, vec![1]),
            slot(3, date(2026, 12, 3), 1, None, 90, vec![1]),
            slot(4, date(2026, 12, 4), 2, Some(10), 45, vec![1]),
            slot(5, date(2026, 12, 5), 3, Some(11), 90, vec![1]),
            slot(6, date(2026, 12, 6), 2, Some(11), 90, vec![1]),
        ];

        let report = auditorium_report(
            period(),
            TeacherScope::All,
            &teachers,
            &slots,
            &types,
            &locations,
        );

        assert_eq!(report.teachers.len(), 1);
        let row = &report.teachers[0];
        assert_eq!(row.total_lessons, 5);
        assert_eq!(row.total_minutes, 360);
        assert_eq!(
            row.details,
            vec![
                AuditoriumDetail {
                    slot_type_id: 1,
                    location_id: Some(10),
                    lessons: 2,
                    minutes: 135,
                },
                AuditoriumDetail {
                    slot_type_id: 1,
                    location_id: None,
                    lessons: 1,
                    minutes: 90,
                },
                AuditoriumDetail {
                    slot_type_id: 2,
                    location_id: Some(10),
                    lessons: 1,
                    minutes: 45,
                },
                AuditoriumDetail {
                    slot_type_id: 2,
                    location_id: Some(11),
                    lessons: 1,
                    minutes: 90,
                },
            ]
        );
        assert_eq!(
            row.details.iter().map(|detail| detail.minutes).sum::<u64>(),
            row.total_minutes
        );
    }

    #[test]
    fn includes_period_boundaries_and_excludes_days_outside_period() {
        let teachers = vec![teacher(1, "Иванов")];
        let types = vec![slot_type(1, "Занятие", true)];
        let slots = vec![
            slot(1, date(2026, 11, 30), 1, None, 45, vec![1]),
            slot(2, date(2026, 12, 1), 1, None, 45, vec![1]),
            slot(3, date(2026, 12, 31), 1, None, 45, vec![1]),
            slot(4, date(2027, 1, 1), 1, None, 45, vec![1]),
        ];

        let report = auditorium_report(period(), TeacherScope::All, &teachers, &slots, &types, &[]);

        assert_eq!(report.teachers[0].total_lessons, 2);
        assert_eq!(report.teachers[0].total_minutes, 90);
    }

    #[test]
    fn shared_lesson_is_credited_in_full_to_each_teacher_once() {
        let teachers = vec![teacher(1, "Иванов"), teacher(2, "Петров")];
        let types = vec![slot_type(1, "Занятие", true)];
        let slots = vec![slot(1, date(2026, 12, 1), 1, None, 90, vec![1, 2])];

        let all = auditorium_report(period(), TeacherScope::All, &teachers, &slots, &types, &[]);
        assert_eq!(all.teachers.len(), 2);
        assert!(all.teachers.iter().all(|row| {
            row.total_lessons == 1 && row.total_minutes == 90 && row.details.len() == 1
        }));

        let only_second = auditorium_report(
            period(),
            TeacherScope::Only(2),
            &teachers,
            &slots,
            &types,
            &[],
        );
        assert_eq!(only_second.teachers.len(), 1);
        assert_eq!(only_second.teachers[0].teacher_id, 2);
    }

    #[test]
    fn returns_empty_report_when_nothing_matches() {
        let teachers = vec![teacher(1, "Иванов")];
        let types = vec![slot_type(1, "Перемена", false)];
        let slots = vec![slot(1, date(2026, 12, 1), 1, None, 45, vec![1])];

        let report = auditorium_report(period(), TeacherScope::All, &teachers, &slots, &types, &[]);
        assert!(report.is_empty());

        let missing_teacher = auditorium_report(
            period(),
            TeacherScope::Only(99),
            &teachers,
            &[],
            &types,
            &[],
        );
        assert!(missing_teacher.is_empty());
    }

    #[test]
    fn orders_teachers_by_name_and_locations_without_a_place_last() {
        let teachers = vec![teacher(2, "яковлев"), teacher(1, "Анна")];
        let types = vec![slot_type(1, "Лекция", true), slot_type(2, "Практика", true)];
        let locations = vec![location(10, "Аудитория 101"), location(11, "Аудитория 202")];
        let slots = vec![
            slot(1, date(2026, 12, 1), 1, Some(11), 45, vec![1]),
            slot(2, date(2026, 12, 1), 1, Some(10), 45, vec![1]),
            slot(3, date(2026, 12, 1), 1, None, 45, vec![1]),
            slot(4, date(2026, 12, 1), 2, Some(10), 45, vec![1]),
            slot(5, date(2026, 12, 1), 1, Some(10), 45, vec![2]),
        ];

        let report = auditorium_report(
            period(),
            TeacherScope::All,
            &teachers,
            &slots,
            &types,
            &locations,
        );

        assert_eq!(report.teachers[0].teacher_id, 1);
        assert_eq!(report.teachers[1].teacher_id, 2);
        let details = &report.teachers[0].details;
        assert_eq!(details[0].slot_type_id, 1);
        assert_eq!(details[0].location_id, Some(10));
        assert_eq!(details[1].location_id, Some(11));
        assert_eq!(details[2].location_id, None);
        assert_eq!(details[3].slot_type_id, 2);
    }
}

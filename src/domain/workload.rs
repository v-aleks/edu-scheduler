use std::collections::BTreeSet;

use chrono::{Duration, NaiveDate};

use crate::domain::model::{Position, Slot, SlotType, Teacher, TeacherId, Weekday};
use crate::domain::week_start;

/// Один академический час равен 45 минутам.
pub const ACADEMIC_HOUR_MINUTES: u32 = 45;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeacherWorkload {
    pub teacher_id: TeacherId,
    pub weekly_minutes: u32,
    pub annual_minutes: u32,
    pub annual_lessons: u32,
    pub weekend_lesson_days: u32,
    pub target_minutes: Option<u32>,
}

pub fn annual_target_minutes(teacher: &Teacher, position: Option<&Position>) -> Option<u32> {
    position.map(|position| {
        let minutes = u64::from(position.annual_hours)
            .saturating_mul(u64::from(ACADEMIC_HOUR_MINUTES))
            .saturating_mul(u64::from(teacher.rate_bp));

        u32::try_from((minutes + 5_000) / 10_000).unwrap_or(u32::MAX)
    })
}

pub fn slot_counts_as_lesson(slot: &Slot, slot_types: &[SlotType]) -> bool {
    slot_types
        .iter()
        .find(|slot_type| slot_type.id == slot.type_id)
        .is_none_or(|slot_type| slot_type.counts_as_lesson)
}

pub fn teacher_workload(
    teacher: &Teacher,
    position: Option<&Position>,
    slots: &[Slot],
    slot_types: &[SlotType],
    year: i32,
    today: NaiveDate,
) -> TeacherWorkload {
    let year_start = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(today);
    let year_end = NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or(year_start);

    let week = week_start(today);
    let week_end = week + Duration::days(6);
    let mut weekly_minutes = 0_u32;
    let mut annual_minutes = 0_u32;
    let mut annual_lessons = 0_u32;
    let mut weekend_dates = BTreeSet::new();

    for slot in slots {
        if !slot_counts_as_lesson(slot, slot_types) || !slot.has_teacher(teacher.id) {
            continue;
        }
        let Some(date) = slot.once_date else {
            continue;
        };

        if (week..=week_end).contains(&date) {
            weekly_minutes = weekly_minutes.saturating_add(u32::from(slot.duration_minutes));
        }

        if date >= year_start && date <= year_end {
            annual_lessons = annual_lessons.saturating_add(1);
            annual_minutes = annual_minutes.saturating_add(u32::from(slot.duration_minutes));
            if Weekday::from_date(date).is_weekend() {
                weekend_dates.insert(date);
            }
        }
    }

    TeacherWorkload {
        teacher_id: teacher.id,
        weekly_minutes,
        annual_minutes,
        annual_lessons,
        weekend_lesson_days: u32::try_from(weekend_dates.len()).unwrap_or(u32::MAX),
        target_minutes: annual_target_minutes(teacher, position),
    }
}

pub fn last_control_date(
    teacher: &Teacher,
    slots: &[Slot],
    controls: &[crate::domain::model::SlotControl],
    today: NaiveDate,
) -> Option<NaiveDate> {
    controls
        .iter()
        .filter(|control| control.date <= today)
        .filter(|control| {
            slots.iter().any(|slot| {
                slot.id == control.slot_id
                    && slot.has_teacher(teacher.id)
                    && slot.occurs_on(control.date)
            })
        })
        .map(|control| control.date)
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::{SlotControl, SlotId};

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn teacher(id: i64) -> Teacher {
        Teacher {
            id,
            name: format!("Преподаватель {id}"),
            subject_ids: Vec::new(),
            position_id: None,
            rate_bp: 10_000,
            note: String::new(),
            color: "#2563EB".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn position(annual_hours: u32) -> Position {
        Position {
            id: 1,
            name: "Преподаватель".to_string(),
            annual_hours,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn slot_type(id: i64, counts: bool) -> SlotType {
        SlotType {
            id,
            name: "Тип".to_string(),
            alias: String::new(),
            counts_as_lesson: counts,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn slot(id: SlotId, date: NaiveDate, order: u8, teachers: Vec<i64>, type_id: i64) -> Slot {
        Slot {
            id,
            weekday: Weekday::from_date(date),
            once_date: Some(date),
            order_index: order,
            type_id,
            duration_minutes: 90,
            rating: None,
            location_id: None,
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
    fn annual_target_uses_position_and_rate() {
        let mut t = teacher(1);
        t.rate_bp = 5_000;
        assert_eq!(
            annual_target_minutes(&t, Some(&position(720))),
            Some(16_200)
        );
        assert_eq!(annual_target_minutes(&t, None), None);
    }

    #[test]
    fn workload_counts_dated_lessons_once_and_unique_weekend_days() {
        let types = vec![slot_type(1, true), slot_type(2, false)];
        let t = teacher(1);
        let slots = vec![
            slot(1, date(2026, 12, 19), 1, vec![1], 1),
            slot(2, date(2026, 12, 19), 2, vec![1], 1),
            slot(3, date(2026, 12, 20), 1, vec![1], 1),
            slot(4, date(2026, 12, 21), 1, vec![1], 1),
            slot(5, date(2026, 12, 19), 3, vec![1], 2),
            slot(6, date(2026, 12, 26), 1, vec![1], 1),
        ];

        let workload = teacher_workload(&t, None, &slots, &types, 2026, date(2026, 12, 16));
        assert_eq!(workload.annual_lessons, 5);
        assert_eq!(workload.annual_minutes, 450);
        assert_eq!(workload.weekend_lesson_days, 3);
        assert_eq!(workload.weekly_minutes, 270);

        let next_week = teacher_workload(&t, None, &slots, &types, 2026, date(2026, 12, 24));
        assert_eq!(next_week.weekly_minutes, 180);
        assert_eq!(next_week.annual_lessons, 5);
    }

    #[test]
    fn other_year_is_not_counted() {
        let types = vec![slot_type(1, true)];
        let t = teacher(1);
        let slots = vec![slot(1, date(2026, 12, 19), 1, vec![1], 1)];
        let workload = teacher_workload(&t, None, &slots, &types, 2025, date(2026, 1, 1));
        assert_eq!(workload.annual_lessons, 0);
        assert_eq!(workload.weekend_lesson_days, 0);
    }

    #[test]
    fn finds_last_control_only_for_slot_date() {
        let t = teacher(1);
        let slots = vec![slot(1, date(2026, 11, 9), 1, vec![1], 1)];
        let controls = vec![
            SlotControl {
                slot_id: 1,
                date: date(2026, 11, 2),
            },
            SlotControl {
                slot_id: 1,
                date: date(2026, 11, 9),
            },
        ];
        assert_eq!(
            last_control_date(&t, &slots, &controls, date(2026, 11, 16)),
            Some(date(2026, 11, 9))
        );
        assert_eq!(
            last_control_date(&t, &slots, &controls, date(2026, 11, 6)),
            None
        );
    }
}

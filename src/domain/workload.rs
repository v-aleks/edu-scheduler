use std::collections::BTreeSet;

use chrono::{Datelike, Duration, NaiveDate};

use crate::domain::model::{Position, Slot, SlotType, Teacher, TeacherId, Weekday};
use crate::domain::week_start;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeacherWorkload {
    pub teacher_id: TeacherId,
    pub weekly_minutes: u32,
    pub annual_minutes: u32,
    pub annual_lessons: u32,
    pub weekend_lesson_days: u32,
    pub target_minutes: Option<u32>,
    pub is_finished: bool,
    pub planning_end_date: Option<NaiveDate>,
}

pub fn occurrences_on_weekday(start: NaiveDate, end: NaiveDate, weekday: Weekday) -> u32 {
    if end < start {
        return 0;
    }

    let offset =
        (weekday.index() as i64 - i64::from(start.weekday().num_days_from_monday())).rem_euclid(7);
    let first = start + Duration::days(offset);

    if first > end {
        return 0;
    }

    let days = (end - first).num_days();
    u32::try_from(days / 7 + 1).unwrap_or(u32::MAX)
}

fn first_occurrence(start: NaiveDate, weekday: Weekday) -> NaiveDate {
    let offset =
        (weekday.index() as i64 - i64::from(start.weekday().num_days_from_monday())).rem_euclid(7);
    start + Duration::days(offset)
}

pub fn annual_target_minutes(teacher: &Teacher, position: Option<&Position>) -> Option<u32> {
    position.map(|position| {
        let minutes = u64::from(position.annual_hours)
            .saturating_mul(60)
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
    let end = teacher
        .planning_end_date
        .map(|date| date.min(year_end))
        .unwrap_or(year_end);

    let week = week_start(today);
    let mut weekly_minutes = 0_u32;
    let mut annual_minutes = 0_u32;
    let mut annual_lessons = 0_u32;
    let mut weekend_dates = BTreeSet::new();

    for slot in slots {
        if !slot_counts_as_lesson(slot, slot_types) || !slot.has_teacher(teacher.id) {
            continue;
        }

        if let Some(once_date) = slot.once_date {
            let week_end = week + Duration::days(6);
            if (week..=week_end).contains(&once_date) && teacher.is_active_on(once_date) {
                weekly_minutes = weekly_minutes.saturating_add(u32::from(slot.duration_minutes));
            }

            if once_date >= year_start && once_date <= end && teacher.is_active_on(once_date) {
                annual_lessons = annual_lessons.saturating_add(1);
                annual_minutes = annual_minutes.saturating_add(u32::from(slot.duration_minutes));
                if Weekday::from_date(once_date).is_weekend() {
                    weekend_dates.insert(once_date);
                }
            }
            continue;
        }

        let slot_date = week + Duration::days(slot.weekday.index() as i64);
        if teacher.is_active_on(slot_date) {
            weekly_minutes = weekly_minutes.saturating_add(u32::from(slot.duration_minutes));
        }

        let count = occurrences_on_weekday(year_start, end, slot.weekday);
        if count > 0 {
            annual_lessons = annual_lessons.saturating_add(count);
            annual_minutes = annual_minutes
                .saturating_add(u32::from(slot.duration_minutes).saturating_mul(count));

            if slot.weekday.is_weekend() {
                let mut date = first_occurrence(year_start, slot.weekday);
                while date <= end {
                    if teacher.is_active_on(date) {
                        weekend_dates.insert(date);
                    }
                    date += Duration::days(7);
                }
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
        is_finished: teacher.planning_end_date.is_some_and(|date| date < today),
        planning_end_date: teacher.planning_end_date,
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
                    && teacher.is_active_on(control.date)
            })
        })
        .map(|control| control.date)
        .max()
}

pub fn teacher_active_on(teacher: &Teacher, date: NaiveDate) -> bool {
    teacher.is_active_on(date)
}

pub fn slot_visible_on(
    slot: &Slot,
    date: NaiveDate,
    teachers: &[Teacher],
    filter: Option<TeacherId>,
) -> bool {
    if slot.weekday != Weekday::from_date(date) {
        return false;
    }

    if let Some(teacher_id) = filter {
        let Some(teacher) = teachers.iter().find(|teacher| teacher.id == teacher_id) else {
            return false;
        };
        return slot.has_teacher(teacher_id) && teacher.is_active_on(date);
    }

    slot.teacher_ids.iter().any(|teacher_id| {
        teachers
            .iter()
            .find(|teacher| teacher.id == *teacher_id)
            .is_none_or(|teacher| teacher.is_active_on(date))
    })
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
            planning_end_date: None,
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
            counts_as_lesson: counts,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn slot(id: SlotId, weekday: Weekday, order: u8, teachers: Vec<i64>, type_id: i64) -> Slot {
        Slot {
            id,
            weekday,
            once_date: None,
            order_index: order,
            type_id,
            duration_minutes: 90,
            rating: None,
            title: "Занятие".to_string(),
            description: String::new(),
            teacher_ids: teachers,
            group_ids: Vec::new(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn counts_weekday_occurrences() {
        assert_eq!(
            occurrences_on_weekday(date(2026, 1, 1), date(2026, 12, 31), Weekday::Monday),
            52
        );
        assert_eq!(
            occurrences_on_weekday(date(2024, 1, 1), date(2024, 12, 31), Weekday::Monday),
            53
        );
        assert_eq!(
            occurrences_on_weekday(date(2026, 11, 20), date(2026, 11, 20), Weekday::Friday),
            1
        );
        assert_eq!(
            occurrences_on_weekday(date(2026, 11, 20), date(2026, 11, 20), Weekday::Monday),
            0
        );
    }

    #[test]
    fn annual_target_uses_position_and_rate() {
        let mut t = teacher(1);
        t.rate_bp = 5_000;
        assert_eq!(
            annual_target_minutes(&t, Some(&position(720))),
            Some(21_600)
        );
        assert_eq!(annual_target_minutes(&t, None), None);
    }

    #[test]
    fn workload_uses_slot_type_and_counts_weekend_days_once() {
        let types = vec![slot_type(1, true), slot_type(2, false)];
        let mut t = teacher(1);
        t.planning_end_date = Some(date(2026, 6, 30));
        let slots = vec![
            slot(1, Weekday::Saturday, 1, vec![1], 1),
            slot(2, Weekday::Saturday, 2, vec![1], 1),
            slot(3, Weekday::Sunday, 1, vec![1], 1),
            slot(4, Weekday::Monday, 1, vec![1], 1),
            slot(5, Weekday::Saturday, 3, vec![1], 2),
        ];

        let workload = teacher_workload(&t, None, &slots, &types, 2026, date(2026, 12, 31));
        // 26 Saturdays and 26 Sundays in the first half of 2026.
        assert_eq!(workload.weekend_lesson_days, 52);
        assert_eq!(workload.annual_lessons, 26 * 3 + 26);
        assert_eq!(workload.annual_minutes, 90 * (26 * 3 + 26));
    }

    #[test]
    fn breaks_are_not_counted() {
        let types = vec![slot_type(2, false)];
        let t = teacher(1);
        let slots = vec![slot(1, Weekday::Sunday, 1, vec![1], 2)];
        let workload = teacher_workload(&t, None, &slots, &types, 2026, date(2026, 1, 1));
        assert_eq!(workload.weekend_lesson_days, 0);
        assert_eq!(workload.annual_minutes, 0);
    }

    #[test]
    fn one_off_lesson_counts_once_and_only_in_its_week() {
        let types = vec![slot_type(1, true)];
        let t = teacher(1);
        let mut lesson = slot(1, Weekday::Saturday, 1, vec![1], 1);
        lesson.once_date = Some(date(2026, 12, 19));
        let workload = teacher_workload(&t, None, &[lesson], &types, 2026, date(2026, 12, 16));
        assert_eq!(workload.annual_lessons, 1);
        assert_eq!(workload.annual_minutes, 90);
        assert_eq!(workload.weekend_lesson_days, 1);
        assert_eq!(workload.weekly_minutes, 90);

        let other_week = teacher_workload(
            &t,
            None,
            &[{
                let mut lesson = slot(1, Weekday::Saturday, 1, vec![1], 1);
                lesson.once_date = Some(date(2026, 12, 19));
                lesson
            }],
            &types,
            2026,
            date(2026, 12, 23),
        );
        assert_eq!(other_week.weekly_minutes, 0);
        assert_eq!(other_week.annual_lessons, 1);
    }

    #[test]
    fn finds_last_control_only_for_current_occurrences() {
        let t = teacher(1);
        let slots = vec![slot(1, Weekday::Monday, 1, vec![1], 1)];
        let controls = vec![
            SlotControl {
                slot_id: 1,
                date: date(2026, 11, 2),
            },
            SlotControl {
                slot_id: 1,
                date: date(2026, 11, 9),
            },
            SlotControl {
                slot_id: 99,
                date: date(2026, 11, 10),
            },
        ];
        assert_eq!(
            last_control_date(&t, &slots, &controls, date(2026, 11, 16)),
            Some(date(2026, 11, 9))
        );
        assert_eq!(
            last_control_date(&t, &slots, &controls, date(2026, 11, 6)),
            Some(date(2026, 11, 2))
        );
    }
}

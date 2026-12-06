use chrono::{Datelike, Duration, NaiveDate};

use crate::domain::model::{Position, Slot, SlotKind, Teacher, TeacherId, Weekday};
use crate::domain::week_start;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeacherWorkload {
    pub teacher_id: TeacherId,
    pub weekly_minutes: u32,
    pub annual_minutes: u32,
    pub annual_lessons: u32,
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

pub fn annual_target_minutes(teacher: &Teacher, position: Option<&Position>) -> Option<u32> {
    position.map(|position| {
        let minutes = u64::from(position.annual_hours)
            .saturating_mul(60)
            .saturating_mul(u64::from(teacher.rate_bp));

        u32::try_from((minutes + 5_000) / 10_000).unwrap_or(u32::MAX)
    })
}

pub fn teacher_workload(
    teacher: &Teacher,
    position: Option<&Position>,
    slots: &[Slot],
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

    for slot in slots {
        if slot.kind != SlotKind::Lesson || !slot.has_teacher(teacher.id) {
            continue;
        }

        let slot_date = week + Duration::days(slot.weekday.index() as i64);

        if teacher.is_active_on(slot_date) {
            weekly_minutes = weekly_minutes.saturating_add(u32::from(slot.duration_minutes()));
        }

        let count = occurrences_on_weekday(year_start, end, slot.weekday);

        if count > 0 {
            annual_lessons = annual_lessons.saturating_add(count);
            annual_minutes = annual_minutes
                .saturating_add(u32::from(slot.duration_minutes()).saturating_mul(count));
        }
    }

    TeacherWorkload {
        teacher_id: teacher.id,
        weekly_minutes,
        annual_minutes,
        annual_lessons,
        target_minutes: annual_target_minutes(teacher, position),
        is_finished: teacher.planning_end_date.is_some_and(|date| date < today),
        planning_end_date: teacher.planning_end_date,
    }
}

pub fn teacher_active_on(teacher: &Teacher, date: NaiveDate) -> bool {
    teacher.is_active_on(date)
}

pub fn active_teacher_ids(slot: &Slot, date: NaiveDate, teachers: &[Teacher]) -> Vec<TeacherId> {
    slot.teacher_ids
        .iter()
        .copied()
        .filter(|teacher_id| {
            teachers
                .iter()
                .find(|teacher| teacher.id == *teacher_id)
                .is_none_or(|teacher| teacher.is_active_on(date))
        })
        .collect()
}

pub fn slot_active_on(slot: &Slot, date: NaiveDate, teachers: &[Teacher]) -> bool {
    if slot.teacher_ids.is_empty() {
        return true;
    }

    !active_teacher_ids(slot, date, teachers).is_empty()
}

pub fn slot_visible_on(
    slot: &Slot,
    date: NaiveDate,
    teachers: &[Teacher],
    filter: Option<TeacherId>,
) -> bool {
    if let Some(teacher_id) = filter {
        let Some(teacher) = teachers.iter().find(|teacher| teacher.id == teacher_id) else {
            return false;
        };

        return slot.has_teacher(teacher_id) && teacher.is_active_on(date);
    }

    if slot.teacher_ids.is_empty() {
        return true;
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
    use crate::domain::model::SlotId;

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

    fn slot(
        id: SlotId,
        weekday: Weekday,
        start: u16,
        end: u16,
        teachers: Vec<i64>,
        kind: SlotKind,
    ) -> Slot {
        Slot {
            id,
            weekday,
            start_minute: start,
            end_minute: end,
            kind,
            title: String::new(),
            description: String::new(),
            teacher_ids: teachers,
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
        let mut teacher = teacher(1);
        teacher.rate_bp = 5_000;

        assert_eq!(
            annual_target_minutes(&teacher, Some(&position(720))),
            Some(21_600)
        );
        assert_eq!(annual_target_minutes(&teacher, None), None);
    }

    #[test]
    fn workload_respects_end_date_and_rate() {
        let mut teacher = teacher(1);
        teacher.rate_bp = 5_000;
        teacher.planning_end_date = Some(date(2026, 6, 30));

        let slots = vec![
            slot(1, Weekday::Monday, 540, 630, vec![1], SlotKind::Lesson),
            slot(2, Weekday::Monday, 660, 690, vec![1], SlotKind::Break),
        ];

        let workload = teacher_workload(
            &teacher,
            Some(&position(720)),
            &slots,
            2026,
            date(2026, 11, 16),
        );

        // 26 понедельников с 01.01.2026 по 30.06.2026, 90 минут каждый.
        assert_eq!(workload.annual_lessons, 26);
        assert_eq!(workload.annual_minutes, 26 * 90);
        assert_eq!(workload.target_minutes, Some(21_600));
        assert_eq!(workload.weekly_minutes, 0);
        assert!(workload.is_finished);
    }

    #[test]
    fn slot_visibility_handles_end_dates_and_filter() {
        let mut ended = teacher(1);
        ended.planning_end_date = Some(date(2026, 6, 30));
        let active = teacher(2);
        let teachers = vec![ended, active];

        let multi = slot(1, Weekday::Monday, 540, 630, vec![1, 2], SlotKind::Lesson);
        let only_ended = slot(2, Weekday::Monday, 540, 630, vec![1], SlotKind::Lesson);
        let orphan = slot(3, Weekday::Monday, 540, 630, vec![], SlotKind::Lesson);

        assert!(slot_visible_on(&multi, date(2026, 7, 1), &teachers, None));
        assert!(!slot_visible_on(
            &only_ended,
            date(2026, 7, 1),
            &teachers,
            None
        ));
        assert!(slot_visible_on(&orphan, date(2026, 7, 1), &teachers, None));
        assert!(!slot_visible_on(
            &multi,
            date(2026, 7, 1),
            &teachers,
            Some(1)
        ));
        assert!(slot_visible_on(
            &multi,
            date(2026, 7, 1),
            &teachers,
            Some(2)
        ));
        assert_eq!(
            active_teacher_ids(&multi, date(2026, 7, 1), &teachers),
            vec![2]
        );
        assert!(!slot_active_on(&only_ended, date(2026, 7, 1), &teachers));
    }
}

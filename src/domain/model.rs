use chrono::{Datelike, NaiveDate};

pub type TeacherId = i64;
pub type SlotId = i64;
pub type SubjectId = i64;
pub type PositionId = i64;
pub type SlotTypeId = i64;
pub type GroupId = i64;
pub type StreamId = i64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub id: SubjectId,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub id: PositionId,
    pub name: String,
    pub annual_hours: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotType {
    pub id: SlotTypeId,
    pub name: String,
    pub counts_as_lesson: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub id: StreamId,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub stream_id: Option<StreamId>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teacher {
    pub id: TeacherId,
    pub name: String,
    pub subject_ids: Vec<SubjectId>,
    pub position_id: Option<PositionId>,
    pub rate_bp: u32,
    pub planning_end_date: Option<NaiveDate>,
    pub note: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Teacher {
    pub fn display_name(&self) -> &str {
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            "Без имени"
        } else {
            trimmed
        }
    }

    pub fn is_active_on(&self, date: NaiveDate) -> bool {
        self.planning_end_date.is_none_or(|end| date <= end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday = 1,
    Tuesday = 2,
    Wednesday = 3,
    Thursday = 4,
    Friday = 5,
    Saturday = 6,
    Sunday = 7,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    pub const fn number(self) -> i64 {
        self as i64
    }

    pub fn from_number(number: i64) -> Option<Self> {
        match number {
            1 => Some(Weekday::Monday),
            2 => Some(Weekday::Tuesday),
            3 => Some(Weekday::Wednesday),
            4 => Some(Weekday::Thursday),
            5 => Some(Weekday::Friday),
            6 => Some(Weekday::Saturday),
            7 => Some(Weekday::Sunday),
            _ => None,
        }
    }

    pub const fn index(self) -> usize {
        (self as usize) - 1
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Weekday::Monday => "Пн",
            Weekday::Tuesday => "Вт",
            Weekday::Wednesday => "Ср",
            Weekday::Thursday => "Чт",
            Weekday::Friday => "Пт",
            Weekday::Saturday => "Сб",
            Weekday::Sunday => "Вс",
        }
    }

    pub const fn long_label(self) -> &'static str {
        match self {
            Weekday::Monday => "Понедельник",
            Weekday::Tuesday => "Вторник",
            Weekday::Wednesday => "Среда",
            Weekday::Thursday => "Четверг",
            Weekday::Friday => "Пятница",
            Weekday::Saturday => "Суббота",
            Weekday::Sunday => "Воскресенье",
        }
    }

    pub fn from_chrono(weekday: chrono::Weekday) -> Self {
        match weekday {
            chrono::Weekday::Mon => Weekday::Monday,
            chrono::Weekday::Tue => Weekday::Tuesday,
            chrono::Weekday::Wed => Weekday::Wednesday,
            chrono::Weekday::Thu => Weekday::Thursday,
            chrono::Weekday::Fri => Weekday::Friday,
            chrono::Weekday::Sat => Weekday::Saturday,
            chrono::Weekday::Sun => Weekday::Sunday,
        }
    }

    pub fn from_date(date: chrono::NaiveDate) -> Self {
        Self::from_chrono(date.weekday())
    }

    pub const fn is_weekend(self) -> bool {
        matches!(self, Weekday::Saturday | Weekday::Sunday)
    }
}

impl std::fmt::Display for SlotType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl std::fmt::Display for Weekday {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.long_label())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub id: SlotId,
    pub weekday: Weekday,
    pub once_date: Option<NaiveDate>,
    pub order_index: u8,
    pub type_id: SlotTypeId,
    pub duration_minutes: u16,
    pub rating: Option<u8>,
    pub title: String,
    pub description: String,
    pub teacher_ids: Vec<TeacherId>,
    pub group_ids: Vec<GroupId>,
    pub created_at: String,
    pub updated_at: String,
}

impl Slot {
    pub fn display_title(&self) -> &str {
        let title = self.title.trim();
        if title.is_empty() {
            "Занятие"
        } else {
            title
        }
    }

    pub fn has_teacher(&self, teacher_id: TeacherId) -> bool {
        self.teacher_ids.contains(&teacher_id)
    }

    pub fn has_group(&self, group_id: GroupId) -> bool {
        self.group_ids.contains(&group_id)
    }

    pub fn is_recurring(&self) -> bool {
        self.once_date.is_none()
    }

    /// A regular slot occurs every week on its weekday. A one-off slot occurs
    /// only on its concrete date and is therefore outside the weekly schedule.
    pub fn occurs_on(&self, date: NaiveDate) -> bool {
        match self.once_date {
            Some(once) => once == date,
            None => self.weekday == Weekday::from_date(date),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotControl {
    pub slot_id: SlotId,
    pub date: NaiveDate,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_numbers_roundtrip() {
        for weekday in Weekday::ALL {
            assert_eq!(Weekday::from_number(weekday.number()), Some(weekday));
        }
        assert_eq!(Weekday::from_number(0), None);
        assert_eq!(Weekday::from_number(8), None);
    }

    #[test]
    fn weekend_days() {
        assert!(Weekday::Saturday.is_weekend());
        assert!(Weekday::Sunday.is_weekend());
        assert!(!Weekday::Monday.is_weekend());
    }

    #[test]
    fn display_title_falls_back_to_default() {
        let slot = Slot {
            id: 1,
            weekday: Weekday::Monday,
            once_date: None,
            order_index: 1,
            type_id: 1,
            duration_minutes: 90,
            rating: None,
            title: "  ".to_string(),
            description: String::new(),
            teacher_ids: Vec::new(),
            group_ids: Vec::new(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        assert_eq!(slot.display_title(), "Занятие");
    }
}

//! Доменная модель, валидация, нагрузка и работа с датами.

pub mod date;
pub mod model;
pub mod validation;
pub mod workload;

pub use date::{
    DateError, format_date_input, format_month, format_week_range, month_grid, parse_date_input,
    week_dates, week_start,
};
pub use model::{
    Position, PositionId, Slot, SlotId, SlotKind, Subject, SubjectId, Teacher, TeacherId, Weekday,
};
pub use validation::{
    PositionDraft, SlotConflict, SlotDraft, TeacherDraft, ValidatedPosition, ValidatedTeacher,
    find_conflicts, format_rate_value, format_time, overlaps, parse_rate_bp, parse_time,
    rate_label, validate_position_draft, validate_slot_draft, validate_teacher_draft,
};
pub use workload::{
    TeacherWorkload, active_teacher_ids, annual_target_minutes, occurrences_on_weekday,
    slot_active_on, slot_visible_on, teacher_active_on, teacher_workload,
};

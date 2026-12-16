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
    Group, GroupId, Position, PositionId, Slot, SlotId, SlotType, SlotTypeId, Stream, StreamId,
    Subject, SubjectId, Teacher, TeacherId, Weekday,
};
pub use validation::{
    GroupDraft, PositionDraft, SlotConflict, SlotDraft, SlotTypeDraft, StreamDraft, SubjectDraft,
    TeacherDraft, ValidatedGroup, ValidatedPosition, ValidatedSlotType, ValidatedStream,
    ValidatedSubject, ValidatedTeacher, find_conflicts, format_rate_value, parse_rate_bp,
    rate_label, validate_group_draft, validate_position_draft, validate_slot_draft,
    validate_slot_type_draft, validate_stream_draft, validate_subject_draft,
    validate_teacher_draft,
};
pub use workload::{
    TeacherWorkload, annual_target_minutes, occurrences_on_weekday, slot_visible_on,
    teacher_active_on, teacher_workload,
};

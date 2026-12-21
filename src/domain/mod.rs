//! Доменная модель, валидация, нагрузка и работа с датами.

pub mod date;
pub mod import;
pub mod model;
pub mod report;
pub mod validation;
pub mod workload;

pub use date::{
    DateError, format_date_input, format_month, format_week_range, month_bounds, month_grid,
    parse_date_input, week_dates, week_start,
};
pub use model::{
    Group, GroupId, Location, LocationId, Position, PositionId, Slot, SlotId, SlotType, SlotTypeId,
    Stream, StreamId, Subject, SubjectId, Teacher, TeacherId, Weekday,
};
pub use report::{
    AuditoriumDetail, AuditoriumReport, ReportPeriod, TeacherAuditoriumLoad, TeacherScope,
    auditorium_report,
};
pub use validation::{
    GroupDraft, LocationDraft, PositionDraft, SlotConflict, SlotConflictKind, SlotDraft,
    SlotTypeDraft, StreamDraft, SubjectDraft, TeacherDraft, ValidatedGroup, ValidatedLocation,
    ValidatedPosition, ValidatedSlotType, ValidatedStream, ValidatedSubject, ValidatedTeacher,
    find_conflicts, format_rate_value, parse_rate_bp, rate_label, validate_group_draft,
    validate_location_draft, validate_position_draft, validate_slot_draft,
    validate_slot_type_draft, validate_stream_draft, validate_subject_draft,
    validate_teacher_draft,
};
pub use workload::{
    ACADEMIC_HOUR_MINUTES, TeacherWorkload, annual_target_minutes, teacher_workload,
};

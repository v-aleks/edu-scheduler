//! Состояние приложения и логика обновления.

mod message;
mod state;
mod update;

pub use message::{
    ExportFormMessage, GroupFormMessage, ImportFormMessage, LocationFormMessage, Message,
    PositionFormMessage, SlotFormMessage, SlotTypeFormMessage, StreamFormMessage,
    SubjectFormMessage, TeacherFormMessage,
};
pub use state::{
    App, AuditoriumQuery, Banner, CalendarView, ConfirmDeleteAllSlots, ConfirmDeletePosition,
    ConfirmDeleteSubject, ConfirmDeleteTeacher, DayPanel, DictionaryTab, ExportEditor, GroupEditor,
    ImportEditor, LessonTeacherChoice, LessonTeacherFilter, LocationChoice, LocationEditor, Modal,
    PositionChoice, PositionEditor, ReportTeacherChoice, ReportsState, Screen, SlotEditor,
    SlotTypeEditor, StreamChoice, StreamEditor, SubjectChoice, SubjectEditor, TEACHER_COLORS,
    TeacherEditor,
};

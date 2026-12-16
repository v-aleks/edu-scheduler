//! Состояние приложения и логика обновления.

mod message;
mod state;
mod update;

pub use message::{
    ExportFormMessage, GroupFormMessage, LocationFormMessage, Message, PositionFormMessage,
    SlotFormMessage, SlotTypeFormMessage, StreamFormMessage, SubjectFormMessage,
    TeacherFormMessage,
};
pub use state::{
    App, Banner, CalendarView, ConfirmDeletePosition, ConfirmDeleteSubject, ConfirmDeleteTeacher,
    DayPanel, DictionaryTab, ExportEditor, GroupEditor, LocationChoice, LocationEditor, Modal,
    PositionChoice, PositionEditor, Screen, SlotEditor, SlotTypeEditor, StreamChoice, StreamEditor,
    SubjectEditor, TEACHER_COLORS, TeacherEditor,
};

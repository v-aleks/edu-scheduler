//! Состояние приложения и логика обновления.

mod message;
mod state;
mod update;

pub use message::{
    Message, PositionFormMessage, SlotFormMessage, SubjectFormMessage, TeacherFormMessage,
};
pub use state::{
    App, Banner, CalendarView, ConfirmDeletePosition, ConfirmDeleteSubject, ConfirmDeleteTeacher,
    Modal, PositionChoice, PositionEditor, Screen, SlotEditor, SubjectEditor, TEACHER_COLORS,
    TeacherEditor, TeacherFilter, TimeField,
};

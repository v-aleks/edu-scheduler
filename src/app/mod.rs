//! Состояние приложения и логика обновления.

mod message;
mod state;
mod update;

pub use message::{
    GroupFormMessage, Message, PositionFormMessage, SlotFormMessage, SlotTypeFormMessage,
    StreamFormMessage, SubjectFormMessage, TeacherFormMessage,
};
pub use state::{
    App, Banner, CalendarView, ConfirmDeletePosition, ConfirmDeleteSubject, ConfirmDeleteTeacher,
    DayPanel, DictionaryTab, GroupEditor, Modal, PositionChoice, PositionEditor, Screen,
    SlotEditor, SlotTypeEditor, StreamChoice, StreamEditor, SubjectEditor, TEACHER_COLORS,
    TeacherEditor,
};

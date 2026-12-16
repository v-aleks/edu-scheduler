use chrono::NaiveDate;

use crate::app::state::{
    CalendarView, DictionaryTab, LocationChoice, PositionChoice, StreamChoice,
};
use crate::domain::model::{
    GroupId, LocationId, PositionId, SlotId, SlotTypeId, StreamId, SubjectId, TeacherId, Weekday,
};

#[derive(Debug, Clone)]
pub enum Message {
    Previous,
    Next,
    Today,
    SetView(CalendarView),
    ShowCalendar,
    ShowWorkload,
    ShowDictionaries(DictionaryTab),
    SetWorkloadYear(i32),
    OpenNewSlot,
    OpenNewSlotFor {
        weekday: Weekday,
        teacher_id: TeacherId,
        date: NaiveDate,
    },
    OpenSlot(SlotId),
    OpenDayCell {
        teacher_id: TeacherId,
        date: NaiveDate,
    },
    ToggleControl {
        slot_id: SlotId,
        date: NaiveDate,
    },
    OpenNewTeacher,
    EditTeacher(TeacherId),
    AskDeleteTeacher(TeacherId),
    DeleteTeacher(TeacherId),
    OpenNewSubject,
    EditSubject(SubjectId),
    AskDeleteSubject(SubjectId),
    DeleteSubject(SubjectId),
    OpenNewPosition,
    EditPosition(PositionId),
    AskDeletePosition(PositionId),
    DeletePosition(PositionId),
    OpenNewSlotType,
    EditSlotType(SlotTypeId),
    AskDeleteSlotType(SlotTypeId),
    DeleteSlotType(SlotTypeId),
    OpenNewGroup,
    EditGroup(GroupId),
    AskDeleteGroup(GroupId),
    DeleteGroup(GroupId),
    OpenNewStream,
    EditStream(StreamId),
    AskDeleteStream(StreamId),
    DeleteStream(StreamId),
    OpenExport,
    OpenNewLocation,
    EditLocation(LocationId),
    AskDeleteLocation(LocationId),
    DeleteLocation(LocationId),
    CloseModal,
    DismissBanner,
    TeacherSearch(String),
    SubjectSearch(String),
    SlotForm(SlotFormMessage),
    TeacherForm(TeacherFormMessage),
    SubjectForm(SubjectFormMessage),
    PositionForm(PositionFormMessage),
    SlotTypeForm(SlotTypeFormMessage),
    GroupForm(GroupFormMessage),
    StreamForm(StreamFormMessage),
    LocationForm(LocationFormMessage),
    ExportForm(ExportFormMessage),
    RetryStartup,
    Quit,
    ScreenshotTick,
    ScreenshotSaved(Result<(), String>),
    Event(iced::Event),
}

#[derive(Debug, Clone)]
pub enum SlotFormMessage {
    Weekday(Weekday),
    OnceDate(String),
    Order(String),
    Type(SlotTypeId),
    Duration(String),
    Rating(String),
    Location(LocationChoice),
    TopicNumber(String),
    Description(String),
    ToggleTeacher(TeacherId),
    ToggleGroup(GroupId),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum TeacherFormMessage {
    Name(String),
    Note(String),
    Color(String),
    ToggleSubject(SubjectId),
    Position(PositionChoice),
    Rate(String),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum SubjectFormMessage {
    Name(String),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum PositionFormMessage {
    Name(String),
    AnnualHours(String),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum SlotTypeFormMessage {
    Name(String),
    CountsAsLesson(bool),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum GroupFormMessage {
    Name(String),
    Stream(StreamChoice),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum StreamFormMessage {
    Name(String),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum LocationFormMessage {
    Name(String),
    Save,
    Cancel,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Debug, Clone)]
pub enum ExportFormMessage {
    Path(String),
    Save,
    Cancel,
}

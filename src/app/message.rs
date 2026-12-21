use chrono::NaiveDate;
use std::path::PathBuf;

use crate::app::state::{
    CalendarView, DictionaryTab, LessonTeacherFilter, LocationChoice, PositionChoice, StreamChoice,
    SubjectChoice,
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
    ShowReports,
    ShowDictionaries(DictionaryTab),
    SetWorkloadYear(i32),
    SelectReportTeacher(Option<TeacherId>),
    ReportFromDate(String),
    ReportToDate(String),
    ApplyReportFilter,
    ResetReportFilter,
    OpenNewSlot,
    OpenNewSlotFor {
        weekday: Weekday,
        teacher_id: Option<TeacherId>,
        date: NaiveDate,
    },
    OpenSlot(SlotId),
    OpenDayCell {
        teacher_id: Option<TeacherId>,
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
    OpenImport,
    OpenNewLocation,
    EditLocation(LocationId),
    AskDeleteLocation(LocationId),
    DeleteLocation(LocationId),
    AskDeleteAllSlots,
    DeleteAllSlots,
    CloseModal,
    DismissBanner,
    TeacherSearch(String),
    SubjectSearch(String),
    SetLessonTeacherFilter(LessonTeacherFilter),
    SlotForm(SlotFormMessage),
    TeacherForm(TeacherFormMessage),
    SubjectForm(SubjectFormMessage),
    PositionForm(PositionFormMessage),
    SlotTypeForm(SlotTypeFormMessage),
    GroupForm(GroupFormMessage),
    StreamForm(StreamFormMessage),
    LocationForm(LocationFormMessage),
    ExportForm(ExportFormMessage),
    ImportForm(ImportFormMessage),
    ImportFilePicked(Option<PathBuf>),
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
    Subject(SubjectChoice),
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
    Alias(String),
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
    Alias(String),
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

#[derive(Debug, Clone)]
pub enum ImportFormMessage {
    Path(String),
    Department(String),
    Sheet(String),
    LoadFile,
    ChooseFile,
    Check,
    Import,
    Cancel,
}

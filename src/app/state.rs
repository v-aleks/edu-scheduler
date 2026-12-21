use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{Datelike, Local, NaiveDate};

use crate::db::Database;
use crate::domain::date::{format_date_input, month_bounds, month_grid, week_dates};
use crate::domain::import::{ImportReport, ParsedImport};
use crate::domain::model::{
    Group, GroupId, Location, LocationId, Position, PositionId, Slot, SlotControl, SlotId,
    SlotType, SlotTypeId, Stream, StreamId, Subject, SubjectId, Teacher, TeacherId, Weekday,
};
use crate::domain::report::{ReportPeriod, TeacherScope};
use crate::domain::validation::{
    GroupDraft, LocationDraft, PositionDraft, SlotDraft, SlotTypeDraft, StreamDraft, SubjectDraft,
    TeacherDraft, ValidatedSubject, format_rate_value, validate_subject_draft,
};
use crate::domain::workload::{TeacherWorkload, last_control_date};

pub const TEACHER_COLORS: [&str; 10] = [
    "#2563EB", "#0891B2", "#059669", "#D97706", "#EA580C", "#DC2626", "#DB2777", "#7C3AED",
    "#4F46E5", "#475569",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Calendar,
    Workload,
    Reports,
    Dictionaries(DictionaryTab),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditoriumQuery {
    pub period: ReportPeriod,
    pub teacher_scope: TeacherScope,
}

#[derive(Debug, Clone)]
pub struct ReportsState {
    pub teacher_id: Option<TeacherId>,
    pub from_date: String,
    pub to_date: String,
    pub error: Option<String>,
    pub applied: AuditoriumQuery,
}

impl ReportsState {
    fn current_month(today: NaiveDate) -> Self {
        let (from, to) = month_bounds(today);
        Self {
            teacher_id: None,
            from_date: format_date_input(from),
            to_date: format_date_input(to),
            error: None,
            applied: AuditoriumQuery {
                period: ReportPeriod::new(from, to).expect("month bounds are ordered"),
                teacher_scope: TeacherScope::All,
            },
        }
    }

    pub(crate) fn reset_to_month(&mut self, today: NaiveDate) {
        let fresh = Self::current_month(today);
        self.teacher_id = fresh.teacher_id;
        self.from_date = fresh.from_date;
        self.to_date = fresh.to_date;
        self.error = None;
        self.applied = fresh.applied;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportTeacherChoice {
    pub id: Option<TeacherId>,
    pub label: String,
}

impl ReportTeacherChoice {
    pub fn all() -> Self {
        Self {
            id: None,
            label: "Все преподаватели".to_string(),
        }
    }

    pub fn teacher(teacher: &Teacher) -> Self {
        Self {
            id: Some(teacher.id),
            label: teacher.display_name().to_string(),
        }
    }
}

impl std::fmt::Display for ReportTeacherChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LessonTeacherFilter {
    All,
    Unassigned,
    Teacher(TeacherId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonTeacherChoice {
    pub filter: LessonTeacherFilter,
    pub label: String,
}

impl std::fmt::Display for LessonTeacherChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictionaryTab {
    Teachers,
    Subjects,
    Positions,
    SlotTypes,
    Groups,
    Streams,
    Locations,
    Slots,
}

impl DictionaryTab {
    pub const ALL: [DictionaryTab; 8] = [
        DictionaryTab::Teachers,
        DictionaryTab::Subjects,
        DictionaryTab::Positions,
        DictionaryTab::SlotTypes,
        DictionaryTab::Groups,
        DictionaryTab::Streams,
        DictionaryTab::Locations,
        DictionaryTab::Slots,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            DictionaryTab::Teachers => "Преподаватели",
            DictionaryTab::Subjects => "Предметы",
            DictionaryTab::Positions => "Должности",
            DictionaryTab::SlotTypes => "Типы занятий",
            DictionaryTab::Groups => "Группы",
            DictionaryTab::Streams => "Потоки",
            DictionaryTab::Locations => "Места проведения",
            DictionaryTab::Slots => "Занятия",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarView {
    Week,
    Month,
}

#[derive(Debug, Clone)]
pub struct Banner {
    pub text: String,
}

pub enum Modal {
    Slot(SlotEditor),
    Teacher(TeacherEditor),
    Subject(SubjectEditor),
    Position(PositionEditor),
    SlotType(SlotTypeEditor),
    Group(GroupEditor),
    Stream(StreamEditor),
    Location(LocationEditor),
    Export(ExportEditor),
    Import(ImportEditor),
    Day(DayPanel),
    ConfirmDeleteTeacher(ConfirmDeleteTeacher),
    ConfirmDeleteSubject(ConfirmDeleteSubject),
    ConfirmDeletePosition(ConfirmDeletePosition),
    ConfirmDeleteAllSlots(ConfirmDeleteAllSlots),
}

#[derive(Debug, Clone, Copy)]
pub struct DayPanel {
    pub teacher_id: Option<TeacherId>,
    pub date: NaiveDate,
}

pub struct SlotEditor {
    pub id: Option<SlotId>,
    pub weekday: Weekday,
    pub once_date: String,
    pub order: String,
    pub type_id: Option<SlotTypeId>,
    pub duration: String,
    pub rating: String,
    pub location_id: Option<LocationId>,
    pub subject_id: Option<SubjectId>,
    pub topic_number: String,
    pub description: String,
    pub selected_teachers: BTreeSet<TeacherId>,
    pub selected_groups: BTreeSet<GroupId>,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct TeacherEditor {
    pub id: Option<TeacherId>,
    pub name: String,
    pub selected_subjects: BTreeSet<SubjectId>,
    pub position_id: Option<PositionId>,
    pub rate: String,
    pub note: String,
    pub color: String,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct SubjectEditor {
    pub id: Option<SubjectId>,
    pub name: String,
    pub alias: String,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct PositionEditor {
    pub id: Option<PositionId>,
    pub name: String,
    pub annual_hours: String,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct SlotTypeEditor {
    pub id: Option<SlotTypeId>,
    pub name: String,
    pub alias: String,
    pub counts_as_lesson: bool,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct GroupEditor {
    pub id: Option<GroupId>,
    pub name: String,
    pub stream_id: Option<StreamId>,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct StreamEditor {
    pub id: Option<StreamId>,
    pub name: String,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct ExportEditor {
    pub path: String,
    pub error: Option<String>,
}

pub struct ImportEditor {
    pub path: String,
    pub department: String,
    pub sheet_names: Vec<String>,
    pub sheet: Option<String>,
    pub parsed: Option<ParsedImport>,
    pub report: Option<ImportReport>,
    pub imported: bool,
    pub error: Option<String>,
}

pub struct LocationEditor {
    pub id: Option<LocationId>,
    pub name: String,
    pub error: Option<String>,
    pub confirm_delete: bool,
}

pub struct ConfirmDeleteTeacher {
    pub id: TeacherId,
    pub name: String,
    pub assigned_slots: usize,
}

pub struct ConfirmDeleteSubject {
    pub id: SubjectId,
    pub name: String,
    pub linked_teachers: usize,
}

pub struct ConfirmDeletePosition {
    pub id: PositionId,
    pub name: String,
    pub linked_teachers: usize,
}

pub struct ConfirmDeleteAllSlots {
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionChoice {
    pub id: Option<PositionId>,
    pub label: String,
}

impl PositionChoice {
    pub fn none() -> Self {
        Self {
            id: None,
            label: "Без должности".to_string(),
        }
    }

    pub fn position(position: &Position) -> Self {
        Self {
            id: Some(position.id),
            label: position.name.clone(),
        }
    }
}

impl std::fmt::Display for PositionChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamChoice {
    pub id: Option<StreamId>,
    pub label: String,
}

impl StreamChoice {
    pub fn none() -> Self {
        Self {
            id: None,
            label: "Без потока".to_string(),
        }
    }

    pub fn stream(stream: &Stream) -> Self {
        Self {
            id: Some(stream.id),
            label: stream.name.clone(),
        }
    }
}

impl std::fmt::Display for StreamChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationChoice {
    pub id: Option<LocationId>,
    pub label: String,
}

impl LocationChoice {
    pub fn none() -> Self {
        Self {
            id: None,
            label: "Без места проведения".to_string(),
        }
    }

    pub fn location(location: &Location) -> Self {
        Self {
            id: Some(location.id),
            label: location.name.clone(),
        }
    }
}

impl std::fmt::Display for LocationChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectChoice {
    pub id: Option<SubjectId>,
    pub label: String,
}

impl SubjectChoice {
    pub fn none() -> Self {
        Self {
            id: None,
            label: "Без дисциплины".to_string(),
        }
    }

    pub fn subject(subject: &Subject) -> Self {
        Self {
            id: Some(subject.id),
            label: subject.name.clone(),
        }
    }
}

impl std::fmt::Display for SubjectChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub struct App {
    pub(crate) db: Option<Database>,
    pub(crate) db_path: PathBuf,
    pub(crate) startup_error: Option<String>,
    pub(crate) teachers: Vec<Teacher>,
    pub(crate) subjects: Vec<Subject>,
    pub(crate) positions: Vec<Position>,
    pub(crate) slot_types: Vec<SlotType>,
    pub(crate) streams: Vec<Stream>,
    pub(crate) groups: Vec<Group>,
    pub(crate) locations: Vec<Location>,
    pub(crate) slots: Vec<Slot>,
    pub(crate) controls: Vec<SlotControl>,
    pub(crate) workload_year: i32,
    pub(crate) report: ReportsState,
    pub(crate) anchor: NaiveDate,
    pub(crate) view: CalendarView,
    pub(crate) screen: Screen,
    pub(crate) modal: Option<Modal>,
    pub(crate) banner: Option<Banner>,
    pub(crate) teacher_search: String,
    pub(crate) subject_search: String,
    pub(crate) lesson_teacher_filter: LessonTeacherFilter,
    pub(crate) screenshot_path: Option<PathBuf>,
    pub(crate) screenshot_requested: bool,
}

impl App {
    pub fn boot(db_path: PathBuf) -> (Self, iced::Task<crate::app::Message>) {
        Self::boot_with_options(db_path, None)
    }

    pub fn boot_with_options(
        db_path: PathBuf,
        screenshot_path: Option<PathBuf>,
    ) -> (Self, iced::Task<crate::app::Message>) {
        let mut app = match Database::open(&db_path) {
            Ok(database) => Self::with_database(database, db_path),
            Err(error) => Self::failed(db_path, error.to_string()),
        };
        app.screenshot_path = screenshot_path;
        let focus_task = if app.startup_error.is_none() {
            crate::ui::schedule::focus_current_week_task(&app)
        } else {
            iced::Task::none()
        };

        (app, focus_task)
    }

    pub(crate) fn with_database(database: Database, db_path: PathBuf) -> Self {
        let now = Local::now().date_naive();
        let mut app = Self {
            db: Some(database),
            db_path,
            startup_error: None,
            teachers: Vec::new(),
            subjects: Vec::new(),
            positions: Vec::new(),
            slot_types: Vec::new(),
            streams: Vec::new(),
            groups: Vec::new(),
            locations: Vec::new(),
            slots: Vec::new(),
            controls: Vec::new(),
            workload_year: now.year(),
            report: ReportsState::current_month(now),
            anchor: now,
            view: CalendarView::Month,
            screen: Screen::Calendar,
            modal: None,
            banner: None,
            teacher_search: String::new(),
            subject_search: String::new(),
            lesson_teacher_filter: LessonTeacherFilter::All,
            screenshot_path: None,
            screenshot_requested: false,
        };

        if let Err(error) = app.reload() {
            app.startup_error = Some(error);
            app.db = None;
        }
        app
    }

    fn failed(db_path: PathBuf, error: String) -> Self {
        let now = Local::now().date_naive();
        Self {
            db: None,
            db_path,
            startup_error: Some(error),
            teachers: Vec::new(),
            subjects: Vec::new(),
            positions: Vec::new(),
            slot_types: Vec::new(),
            streams: Vec::new(),
            groups: Vec::new(),
            locations: Vec::new(),
            slots: Vec::new(),
            controls: Vec::new(),
            workload_year: now.year(),
            report: ReportsState::current_month(now),
            anchor: now,
            view: CalendarView::Month,
            screen: Screen::Calendar,
            modal: None,
            banner: None,
            teacher_search: String::new(),
            subject_search: String::new(),
            lesson_teacher_filter: LessonTeacherFilter::All,
            screenshot_path: None,
            screenshot_requested: false,
        }
    }

    pub fn retry_boot(&mut self) {
        match Database::open(&self.db_path) {
            Ok(database) => {
                self.db = Some(database);
                self.startup_error = None;
                if let Err(error) = self.reload() {
                    self.startup_error = Some(error);
                    self.db = None;
                }
            }
            Err(error) => {
                self.startup_error = Some(error.to_string());
                self.db = None;
            }
        }
    }

    pub(crate) fn reload(&mut self) -> Result<(), String> {
        let database = self
            .db
            .as_ref()
            .ok_or_else(|| "База данных недоступна".to_string())?;
        self.teachers = database.teachers().map_err(|e| e.to_string())?;
        self.subjects = database.subjects().map_err(|e| e.to_string())?;
        self.positions = database.positions().map_err(|e| e.to_string())?;
        self.slot_types = database.slot_types().map_err(|e| e.to_string())?;
        self.streams = database.streams().map_err(|e| e.to_string())?;
        self.groups = database.groups().map_err(|e| e.to_string())?;
        self.locations = database.locations().map_err(|e| e.to_string())?;
        self.slots = database.slots().map_err(|e| e.to_string())?;
        self.controls = database.slot_controls().map_err(|e| e.to_string())?;
        self.reconcile_report_teacher();
        self.reconcile_lesson_teacher_filter();
        Ok(())
    }

    pub(crate) fn set_banner(&mut self, text: impl Into<String>) {
        self.banner = Some(Banner { text: text.into() });
    }

    fn reconcile_report_teacher(&mut self) {
        let draft_missing = self
            .report
            .teacher_id
            .is_some_and(|id| self.teacher(id).is_none());
        let applied_missing = matches!(
            self.report.applied.teacher_scope,
            TeacherScope::Only(id) if self.teacher(id).is_none()
        );

        if draft_missing || applied_missing {
            self.report.teacher_id = None;
            self.report.applied.teacher_scope = TeacherScope::All;
            self.set_banner("Преподаватель удален. В отчете выбраны все преподаватели.");
        }
    }

    fn reconcile_lesson_teacher_filter(&mut self) {
        if let LessonTeacherFilter::Teacher(id) = self.lesson_teacher_filter
            && self.teacher(id).is_none()
        {
            self.lesson_teacher_filter = LessonTeacherFilter::All;
        }
    }

    pub(crate) fn today(&self) -> NaiveDate {
        Local::now().date_naive()
    }

    pub(crate) fn calendar_dates(&self) -> Vec<NaiveDate> {
        match self.view {
            CalendarView::Week => week_dates(self.anchor).to_vec(),
            CalendarView::Month => {
                let grid = month_grid(self.anchor);
                let month = self.anchor.month();
                let mut dates = Vec::new();
                for week in grid {
                    for date in week {
                        if date.month() == month {
                            dates.push(date);
                        }
                    }
                }
                dates
            }
        }
    }

    pub(crate) fn teacher(&self, id: TeacherId) -> Option<&Teacher> {
        self.teachers.iter().find(|teacher| teacher.id == id)
    }
    pub(crate) fn subject(&self, id: SubjectId) -> Option<&Subject> {
        self.subjects.iter().find(|subject| subject.id == id)
    }
    pub(crate) fn position(&self, id: PositionId) -> Option<&Position> {
        self.positions.iter().find(|position| position.id == id)
    }
    pub(crate) fn slot_type(&self, id: SlotTypeId) -> Option<&SlotType> {
        self.slot_types.iter().find(|slot_type| slot_type.id == id)
    }
    pub(crate) fn stream(&self, id: StreamId) -> Option<&Stream> {
        self.streams.iter().find(|stream| stream.id == id)
    }
    pub(crate) fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }
    pub(crate) fn location(&self, id: LocationId) -> Option<&Location> {
        self.locations.iter().find(|location| location.id == id)
    }

    pub(crate) fn slot_group_label(&self, slot: &Slot) -> String {
        let names: Vec<&str> = slot
            .group_ids
            .iter()
            .filter_map(|id| self.group(*id).map(|group| group.name.as_str()))
            .collect();
        if names.is_empty() {
            "Без группы".to_string()
        } else {
            names.join(", ")
        }
    }

    pub(crate) fn location_choices(&self) -> Vec<LocationChoice> {
        let mut choices = vec![LocationChoice::none()];
        choices.extend(self.locations.iter().map(LocationChoice::location));
        choices
    }

    pub(crate) fn subject_choices(&self) -> Vec<SubjectChoice> {
        let mut choices = vec![SubjectChoice::none()];
        choices.extend(self.subjects.iter().map(SubjectChoice::subject));
        choices
    }

    pub(crate) fn current_subject_choice(&self, id: Option<SubjectId>) -> SubjectChoice {
        id.and_then(|id| self.subject(id))
            .map(SubjectChoice::subject)
            .unwrap_or_else(SubjectChoice::none)
    }

    pub(crate) fn report_teacher_choices(&self) -> Vec<ReportTeacherChoice> {
        let mut choices = vec![ReportTeacherChoice::all()];
        choices.extend(self.teachers.iter().map(ReportTeacherChoice::teacher));
        choices
    }

    pub(crate) fn current_report_teacher_choice(&self) -> ReportTeacherChoice {
        self.report
            .teacher_id
            .and_then(|id| self.teacher(id))
            .map(ReportTeacherChoice::teacher)
            .unwrap_or_else(ReportTeacherChoice::all)
    }

    pub(crate) fn lesson_teacher_filter_choices(&self) -> Vec<LessonTeacherChoice> {
        let mut choices = vec![
            LessonTeacherChoice {
                filter: LessonTeacherFilter::All,
                label: "Все преподаватели".to_string(),
            },
            LessonTeacherChoice {
                filter: LessonTeacherFilter::Unassigned,
                label: "Не назначен".to_string(),
            },
        ];
        choices.extend(self.teachers.iter().map(|teacher| LessonTeacherChoice {
            filter: LessonTeacherFilter::Teacher(teacher.id),
            label: teacher.display_name().to_string(),
        }));
        choices
    }

    pub(crate) fn current_lesson_teacher_choice(&self) -> LessonTeacherChoice {
        self.lesson_teacher_filter_choices()
            .into_iter()
            .find(|choice| choice.filter == self.lesson_teacher_filter)
            .unwrap_or_else(|| LessonTeacherChoice {
                filter: LessonTeacherFilter::All,
                label: "Все преподаватели".to_string(),
            })
    }

    pub(crate) fn filtered_slots(&self) -> Vec<&Slot> {
        self.slots
            .iter()
            .filter(|slot| match self.lesson_teacher_filter {
                LessonTeacherFilter::All => true,
                LessonTeacherFilter::Unassigned => slot.teacher_ids.is_empty(),
                LessonTeacherFilter::Teacher(teacher_id) => slot.has_teacher(teacher_id),
            })
            .collect()
    }

    pub(crate) fn current_location_choice(&self, id: Option<LocationId>) -> LocationChoice {
        id.and_then(|id| self.location(id))
            .map(LocationChoice::location)
            .unwrap_or_else(LocationChoice::none)
    }

    pub(crate) fn teacher_subject_names(&self, teacher: &Teacher) -> Vec<&str> {
        let mut names: Vec<&str> = teacher
            .subject_ids
            .iter()
            .filter_map(|id| self.subject(*id).map(|subject| subject.name.as_str()))
            .collect();
        names.sort_unstable_by_key(|name| name.to_lowercase());
        names
    }

    pub(crate) fn teacher_label(&self, teacher: &Teacher) -> String {
        let subjects = self.teacher_subject_names(teacher);
        if subjects.is_empty() {
            teacher.display_name().to_string()
        } else {
            format!("{} · {}", teacher.display_name(), subjects.join(", "))
        }
    }

    pub(crate) fn subject_teacher_count(&self, id: SubjectId) -> usize {
        self.teachers
            .iter()
            .filter(|teacher| teacher.subject_ids.contains(&id))
            .count()
    }

    pub(crate) fn subject_teacher_names(&self, id: SubjectId) -> Vec<&str> {
        self.teachers
            .iter()
            .filter(|teacher| teacher.subject_ids.contains(&id))
            .map(Teacher::display_name)
            .collect()
    }

    pub(crate) fn subject_name_exists(&self, name: &str, excluding: Option<SubjectId>) -> bool {
        let name = name.trim().to_lowercase();
        self.subjects
            .iter()
            .any(|s| Some(s.id) != excluding && s.name.trim().to_lowercase() == name)
    }

    pub(crate) fn subject_alias_exists(&self, alias: &str, excluding: Option<SubjectId>) -> bool {
        let alias = crate::domain::import::canonical_alias(alias);
        !alias.is_empty()
            && self
                .subjects
                .iter()
                .any(|subject| Some(subject.id) != excluding && subject.alias == alias)
    }

    pub(crate) fn position_teacher_count(&self, id: PositionId) -> usize {
        self.teachers
            .iter()
            .filter(|teacher| teacher.position_id == Some(id))
            .count()
    }

    pub(crate) fn position_name_exists(&self, name: &str, excluding: Option<PositionId>) -> bool {
        let name = name.trim().to_lowercase();
        self.positions
            .iter()
            .any(|p| Some(p.id) != excluding && p.name.trim().to_lowercase() == name)
    }

    pub(crate) fn position_choices(&self) -> Vec<PositionChoice> {
        let mut choices = vec![PositionChoice::none()];
        choices.extend(self.positions.iter().map(PositionChoice::position));
        choices
    }

    pub(crate) fn current_position_choice(&self, id: Option<PositionId>) -> PositionChoice {
        id.and_then(|id| self.position(id))
            .map(PositionChoice::position)
            .unwrap_or_else(PositionChoice::none)
    }

    pub(crate) fn stream_choices(&self) -> Vec<StreamChoice> {
        let mut choices = vec![StreamChoice::none()];
        choices.extend(self.streams.iter().map(StreamChoice::stream));
        choices
    }

    pub(crate) fn current_stream_choice(&self, id: Option<StreamId>) -> StreamChoice {
        id.and_then(|id| self.stream(id))
            .map(StreamChoice::stream)
            .unwrap_or_else(StreamChoice::none)
    }

    pub(crate) fn slot_type_usage(&self, id: SlotTypeId) -> usize {
        self.slots.iter().filter(|s| s.type_id == id).count()
    }

    pub(crate) fn slot_type_name_exists(&self, name: &str, excluding: Option<SlotTypeId>) -> bool {
        let name = name.trim().to_lowercase();
        self.slot_types
            .iter()
            .any(|t| Some(t.id) != excluding && t.name.trim().to_lowercase() == name)
    }

    pub(crate) fn slot_type_alias_exists(
        &self,
        alias: &str,
        excluding: Option<SlotTypeId>,
    ) -> bool {
        let alias = crate::domain::import::canonical_alias(alias);
        !alias.is_empty()
            && self
                .slot_types
                .iter()
                .any(|slot_type| Some(slot_type.id) != excluding && slot_type.alias == alias)
    }

    pub(crate) fn stream_name_exists(&self, name: &str, excluding: Option<StreamId>) -> bool {
        let name = name.trim().to_lowercase();
        self.streams
            .iter()
            .any(|s| Some(s.id) != excluding && s.name.trim().to_lowercase() == name)
    }

    pub(crate) fn group_name_exists(&self, name: &str, excluding: Option<GroupId>) -> bool {
        let name = name.trim().to_lowercase();
        self.groups
            .iter()
            .any(|g| Some(g.id) != excluding && g.name.trim().to_lowercase() == name)
    }

    pub(crate) fn group_usage(&self, id: GroupId) -> usize {
        self.slots.iter().filter(|s| s.has_group(id)).count()
    }

    pub(crate) fn location_name_exists(&self, name: &str, excluding: Option<LocationId>) -> bool {
        let name = name.trim().to_lowercase();
        self.locations
            .iter()
            .any(|l| Some(l.id) != excluding && l.name.trim().to_lowercase() == name)
    }

    pub(crate) fn location_usage(&self, id: LocationId) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.location_id == Some(id))
            .count()
    }

    pub(crate) fn stream_group_count(&self, id: StreamId) -> usize {
        self.groups
            .iter()
            .filter(|group| group.stream_id == Some(id))
            .count()
    }

    pub(crate) fn slot_count_for_teacher(&self, id: TeacherId) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.has_teacher(id))
            .count()
    }

    pub(crate) fn teacher_workload(&self, teacher: &Teacher) -> TeacherWorkload {
        let position = teacher.position_id.and_then(|id| self.position(id));
        crate::domain::workload::teacher_workload(
            teacher,
            position,
            &self.slots,
            &self.slot_types,
            self.workload_year,
            Local::now().date_naive(),
        )
    }

    pub(crate) fn workload_totals(&self) -> (u32, u32) {
        self.teachers.iter().fold((0, 0), |(plan, fact), teacher| {
            let workload = self.teacher_workload(teacher);
            (
                plan + workload.target_minutes.unwrap_or(0),
                fact + workload.annual_minutes,
            )
        })
    }

    pub(crate) fn last_control_date(&self, teacher: &Teacher) -> Option<NaiveDate> {
        last_control_date(teacher, &self.slots, &self.controls, self.today())
    }

    pub(crate) fn slot_control_completed(&self, slot_id: SlotId, date: NaiveDate) -> bool {
        self.controls
            .iter()
            .any(|control| control.slot_id == slot_id && control.date == date)
    }

    /// Slots of a teacher on a concrete date, ordered by the slot order.
    pub(crate) fn day_slots(&self, teacher_id: TeacherId, date: NaiveDate) -> Vec<&Slot> {
        if self.teacher(teacher_id).is_none() {
            return Vec::new();
        }
        let mut slots: Vec<&Slot> = self
            .slots
            .iter()
            .filter(|slot| slot.occurs_on(date) && slot.has_teacher(teacher_id))
            .collect();
        slots.sort_by_key(|slot| (slot.order_index, slot.id));
        slots
    }

    /// Занятия на дату, у которых не выбран ни один преподаватель.
    pub(crate) fn unassigned_day_slots(&self, date: NaiveDate) -> Vec<&Slot> {
        let mut slots: Vec<&Slot> = self
            .slots
            .iter()
            .filter(|slot| slot.occurs_on(date) && slot.teacher_ids.is_empty())
            .collect();
        slots.sort_by_key(|slot| (slot.order_index, slot.id));
        slots
    }

    pub(crate) fn unassigned_slot_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.teacher_ids.is_empty())
            .count()
    }

    pub(crate) fn first_free_order_on(&self, date: NaiveDate, teacher_id: TeacherId) -> Option<u8> {
        (1..=5).find(|order| {
            !self.slots.iter().any(|slot| {
                slot.occurs_on(date) && slot.order_index == *order && slot.has_teacher(teacher_id)
            })
        })
    }

    fn first_free_unassigned_order_on(&self, date: NaiveDate) -> Option<u8> {
        (1..=5).find(|order| {
            !self.slots.iter().any(|slot| {
                slot.occurs_on(date) && slot.order_index == *order && slot.teacher_ids.is_empty()
            })
        })
    }

    pub(crate) fn open_new_slot(
        &mut self,
        prefill: Option<(Weekday, Option<TeacherId>, Option<NaiveDate>)>,
    ) {
        let (_, teacher_id, date) =
            prefill.unwrap_or((Weekday::from_date(self.anchor), None, None));
        let explicit_date = date.is_some();
        let order_date = date.unwrap_or(self.anchor);
        let weekday = Weekday::from_date(order_date);
        let order = match teacher_id {
            Some(teacher_id) => match self.first_free_order_on(order_date, teacher_id) {
                Some(order) => order.to_string(),
                None => {
                    self.set_banner("У преподавателя уже заняты все пять порядков в этот день");
                    return;
                }
            },
            None if explicit_date => match self.first_free_unassigned_order_on(order_date) {
                Some(order) => order.to_string(),
                None => {
                    self.set_banner("Все пять порядков занятий без преподавателя уже заняты");
                    return;
                }
            },
            None => "1".to_string(),
        };
        let type_id = self
            .slot_types
            .iter()
            .find(|slot_type| slot_type.counts_as_lesson)
            .or_else(|| self.slot_types.first())
            .map(|slot_type| slot_type.id);
        let mut selected_teachers = BTreeSet::new();
        if let Some(teacher_id) = teacher_id {
            selected_teachers.insert(teacher_id);
        }
        self.modal = Some(Modal::Slot(SlotEditor {
            id: None,
            weekday,
            once_date: format_date_input(order_date),
            order,
            type_id,
            duration: "2".to_string(),
            rating: String::new(),
            location_id: None,
            subject_id: None,
            topic_number: String::new(),
            description: String::new(),
            selected_teachers,
            selected_groups: BTreeSet::new(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_slot(&mut self, id: SlotId) {
        let Some(slot) = self.slots.iter().find(|slot| slot.id == id) else {
            self.set_banner("Занятие больше не существует");
            return;
        };
        self.modal = Some(Modal::Slot(SlotEditor {
            id: Some(slot.id),
            weekday: slot.weekday,
            once_date: slot
                .once_date
                .map(format_date_input)
                .unwrap_or_else(|| format_date_input(self.anchor)),
            order: slot.order_index.to_string(),
            type_id: Some(slot.type_id),
            duration: ((slot.duration_minutes + 22) / 45).max(1).to_string(),
            rating: slot.rating.map(|r| r.to_string()).unwrap_or_default(),
            location_id: slot.location_id,
            subject_id: slot.subject_id,
            topic_number: slot.topic_number.clone(),
            description: slot.description.clone(),
            selected_teachers: slot.teacher_ids.iter().copied().collect(),
            selected_groups: slot.group_ids.iter().copied().collect(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_new_teacher(&mut self) {
        let color = TEACHER_COLORS
            .iter()
            .find(|color| {
                !self
                    .teachers
                    .iter()
                    .any(|teacher| teacher.color.eq_ignore_ascii_case(color))
            })
            .copied()
            .unwrap_or(TEACHER_COLORS[0])
            .to_string();
        self.modal = Some(Modal::Teacher(TeacherEditor {
            id: None,
            name: String::new(),
            selected_subjects: BTreeSet::new(),
            position_id: None,
            rate: "1".to_string(),
            note: String::new(),
            color,
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_teacher(&mut self, id: TeacherId) {
        let Some(teacher) = self.teacher(id) else {
            self.set_banner("Преподаватель больше не существует");
            return;
        };
        self.modal = Some(Modal::Teacher(TeacherEditor {
            id: Some(teacher.id),
            name: teacher.name.clone(),
            selected_subjects: teacher.subject_ids.iter().copied().collect(),
            position_id: teacher.position_id,
            rate: format_rate_value(teacher.rate_bp),
            note: teacher.note.clone(),
            color: teacher.color.clone(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn ask_delete_teacher(&mut self, id: TeacherId) {
        let Some(teacher) = self.teacher(id) else {
            self.set_banner("Преподаватель больше не существует");
            return;
        };
        self.modal = Some(Modal::ConfirmDeleteTeacher(ConfirmDeleteTeacher {
            id,
            name: teacher.display_name().to_string(),
            assigned_slots: self.slots.iter().filter(|s| s.has_teacher(id)).count(),
        }));
    }

    pub(crate) fn open_new_subject(&mut self) {
        self.modal = Some(Modal::Subject(SubjectEditor {
            id: None,
            name: String::new(),
            alias: String::new(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_subject(&mut self, id: SubjectId) {
        let Some(subject) = self.subject(id) else {
            self.set_banner("Предмет больше не существует");
            return;
        };
        self.modal = Some(Modal::Subject(SubjectEditor {
            id: Some(subject.id),
            name: subject.name.clone(),
            alias: subject.alias.clone(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn ask_delete_subject(&mut self, id: SubjectId) {
        let Some(subject) = self.subject(id) else {
            self.set_banner("Предмет больше не существует");
            return;
        };
        self.modal = Some(Modal::ConfirmDeleteSubject(ConfirmDeleteSubject {
            id,
            name: subject.name.clone(),
            linked_teachers: self.subject_teacher_count(id),
        }));
    }

    pub(crate) fn open_new_position(&mut self) {
        self.modal = Some(Modal::Position(PositionEditor {
            id: None,
            name: String::new(),
            annual_hours: String::new(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_position(&mut self, id: PositionId) {
        let Some(position) = self.position(id) else {
            self.set_banner("Должность больше не существует");
            return;
        };
        self.modal = Some(Modal::Position(PositionEditor {
            id: Some(position.id),
            name: position.name.clone(),
            annual_hours: position.annual_hours.to_string(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn ask_delete_position(&mut self, id: PositionId) {
        let Some(position) = self.position(id) else {
            self.set_banner("Должность больше не существует");
            return;
        };
        self.modal = Some(Modal::ConfirmDeletePosition(ConfirmDeletePosition {
            id,
            name: position.name.clone(),
            linked_teachers: self.position_teacher_count(id),
        }));
    }

    pub(crate) fn open_new_slot_type(&mut self) {
        self.modal = Some(Modal::SlotType(SlotTypeEditor {
            id: None,
            name: String::new(),
            alias: String::new(),
            counts_as_lesson: true,
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_slot_type(&mut self, id: SlotTypeId) {
        let Some(slot_type) = self.slot_type(id) else {
            self.set_banner("Тип занятия больше не существует");
            return;
        };
        self.modal = Some(Modal::SlotType(SlotTypeEditor {
            id: Some(slot_type.id),
            name: slot_type.name.clone(),
            alias: slot_type.alias.clone(),
            counts_as_lesson: slot_type.counts_as_lesson,
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_new_stream(&mut self) {
        self.modal = Some(Modal::Stream(StreamEditor {
            id: None,
            name: String::new(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_stream(&mut self, id: StreamId) {
        let Some(stream) = self.stream(id) else {
            self.set_banner("Поток больше не существует");
            return;
        };
        self.modal = Some(Modal::Stream(StreamEditor {
            id: Some(stream.id),
            name: stream.name.clone(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_export(&mut self) {
        let directory = directories::UserDirs::new()
            .and_then(|dirs| dirs.download_dir().map(PathBuf::from))
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let filename = format!("raspisanie-{}.xlsx", Local::now().format("%Y-%m-%d"));
        self.modal = Some(Modal::Export(ExportEditor {
            path: directory.join(filename).display().to_string(),
            error: None,
        }));
    }

    pub(crate) fn open_import(&mut self) {
        self.modal = Some(Modal::Import(ImportEditor {
            path: String::new(),
            department: String::new(),
            sheet_names: Vec::new(),
            sheet: None,
            parsed: None,
            report: None,
            imported: false,
            error: None,
        }));
    }

    pub(crate) fn open_new_location(&mut self) {
        self.modal = Some(Modal::Location(LocationEditor {
            id: None,
            name: String::new(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_location(&mut self, id: LocationId) {
        let Some(location) = self.location(id) else {
            self.set_banner("Место проведения больше не существует");
            return;
        };
        self.modal = Some(Modal::Location(LocationEditor {
            id: Some(location.id),
            name: location.name.clone(),
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_new_group(&mut self) {
        self.modal = Some(Modal::Group(GroupEditor {
            id: None,
            name: String::new(),
            stream_id: None,
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn open_group(&mut self, id: GroupId) {
        let Some(group) = self.group(id) else {
            self.set_banner("Группа больше не существует");
            return;
        };
        self.modal = Some(Modal::Group(GroupEditor {
            id: Some(group.id),
            name: group.name.clone(),
            stream_id: group.stream_id,
            error: None,
            confirm_delete: false,
        }));
    }

    pub(crate) fn position_draft(editor: &PositionEditor) -> PositionDraft {
        PositionDraft {
            id: editor.id,
            name: editor.name.clone(),
            annual_hours: editor.annual_hours.clone(),
        }
    }

    pub(crate) fn slot_draft(editor: &SlotEditor) -> SlotDraft {
        SlotDraft {
            id: editor.id,
            weekday: editor.weekday,
            once_date: editor.once_date.clone(),
            order: editor.order.clone(),
            type_id: editor.type_id,
            duration: editor.duration.clone(),
            rating: editor.rating.clone(),
            location_id: editor.location_id,
            subject_id: editor.subject_id,
            topic_number: editor.topic_number.clone(),
            description: editor.description.clone(),
            teacher_ids: editor.selected_teachers.iter().copied().collect(),
            group_ids: editor.selected_groups.iter().copied().collect(),
        }
    }

    pub(crate) fn teacher_draft(editor: &TeacherEditor) -> TeacherDraft {
        TeacherDraft {
            id: editor.id,
            name: editor.name.clone(),
            subject_ids: editor.selected_subjects.iter().copied().collect(),
            position_id: editor.position_id,
            rate: editor.rate.clone(),
            note: editor.note.clone(),
            color: editor.color.clone(),
        }
    }

    pub(crate) fn subject_draft(editor: &SubjectEditor) -> Result<ValidatedSubject, Vec<String>> {
        validate_subject_draft(&SubjectDraft {
            id: editor.id,
            name: editor.name.clone(),
            alias: editor.alias.clone(),
        })
    }

    pub(crate) fn slot_type_draft(editor: &SlotTypeEditor) -> SlotTypeDraft {
        SlotTypeDraft {
            id: editor.id,
            name: editor.name.clone(),
            alias: editor.alias.clone(),
            counts_as_lesson: editor.counts_as_lesson,
        }
    }

    pub(crate) fn group_draft(editor: &GroupEditor) -> GroupDraft {
        GroupDraft {
            id: editor.id,
            name: editor.name.clone(),
            stream_id: editor.stream_id,
        }
    }

    pub(crate) fn stream_draft(editor: &StreamEditor) -> StreamDraft {
        StreamDraft {
            id: editor.id,
            name: editor.name.clone(),
        }
    }

    pub(crate) fn location_draft(editor: &LocationEditor) -> LocationDraft {
        LocationDraft {
            id: editor.id,
            name: editor.name.clone(),
        }
    }
}

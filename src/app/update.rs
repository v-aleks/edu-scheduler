use chrono::NaiveDate;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Subscription, Task};
use std::path::PathBuf;
use std::time::Duration;

use crate::domain::date::{parse_date_input, shift_month};
use crate::domain::import::{import_sheet_names, parse_import_sheet};
use crate::domain::report::{ReportPeriod, TeacherScope};
use crate::domain::validation::{
    find_conflicts, validate_group_draft, validate_location_draft, validate_position_draft,
    validate_slot_type_draft, validate_stream_draft, validate_teacher_draft, validation_message,
};

use super::App;
use super::message::{
    ExportFormMessage, GroupFormMessage, ImportFormMessage, LocationFormMessage, Message,
    PositionFormMessage, SlotFormMessage, SlotTypeFormMessage, StreamFormMessage,
    SubjectFormMessage, TeacherFormMessage,
};
use super::state::{AuditoriumQuery, CalendarView, LessonTeacherFilter, Modal, Screen};

impl App {
    pub fn subscription(&self) -> Subscription<Message> {
        let events = iced::event::listen().map(Message::Event);
        let screenshot_due = self.screenshot_path.is_some() && !self.screenshot_requested;
        if screenshot_due {
            Subscription::batch([
                events,
                iced::time::every(Duration::from_millis(4000)).map(|_| Message::ScreenshotTick),
            ])
        } else {
            events
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let focus_schedule = matches!(
            &message,
            Message::SetView(CalendarView::Month)
                | Message::ShowCalendar
                | Message::Today
                | Message::Previous
                | Message::Next
        );

        match message {
            Message::Previous => {
                self.anchor = match self.view {
                    CalendarView::Week => self.anchor - chrono::Duration::days(7),
                    CalendarView::Month => shift_month(self.anchor, -1),
                };
            }
            Message::Next => {
                self.anchor = match self.view {
                    CalendarView::Week => self.anchor + chrono::Duration::days(7),
                    CalendarView::Month => shift_month(self.anchor, 1),
                };
            }
            Message::Today => self.anchor = self.today(),
            Message::SetView(view) => self.view = view,
            Message::ShowCalendar => {
                self.screen = Screen::Calendar;
                self.modal = None;
            }
            Message::ShowWorkload => {
                self.screen = Screen::Workload;
                self.modal = None;
            }
            Message::ShowReports => {
                self.screen = Screen::Reports;
                self.modal = None;
            }
            Message::ShowDictionaries(tab) => {
                self.screen = Screen::Dictionaries(tab);
                self.modal = None;
            }
            Message::SetWorkloadYear(year) => self.workload_year = year.clamp(1900, 2200),
            Message::SelectReportTeacher(id) => {
                self.report.teacher_id = id.filter(|id| self.teacher(*id).is_some());
                self.report.error = None;
            }
            Message::ReportFromDate(value) => {
                self.report.from_date = value;
                self.report.error = None;
            }
            Message::ReportToDate(value) => {
                self.report.to_date = value;
                self.report.error = None;
            }
            Message::ApplyReportFilter => self.apply_report_filter(),
            Message::ResetReportFilter => {
                let today = self.today();
                self.report.reset_to_month(today);
            }
            Message::OpenNewSlot => self.open_new_slot(None),
            Message::OpenNewSlotFor {
                weekday,
                teacher_id,
                date,
            } => self.open_new_slot(Some((weekday, teacher_id, Some(date)))),
            Message::OpenSlot(id) => self.open_slot(id),
            Message::OpenDayCell { teacher_id, date } => {
                if teacher_id.is_some_and(|teacher_id| self.teacher(teacher_id).is_none()) {
                    self.set_banner("Преподаватель больше не существует");
                } else {
                    self.modal = Some(Modal::Day(super::state::DayPanel { teacher_id, date }));
                }
            }
            Message::ToggleControl { slot_id, date } => self.toggle_control(slot_id, date),
            Message::OpenNewTeacher => self.open_new_teacher(),
            Message::EditTeacher(id) => self.open_teacher(id),
            Message::AskDeleteTeacher(id) => self.ask_delete_teacher(id),
            Message::DeleteTeacher(id) => self.delete_teacher(id),
            Message::OpenNewSubject => self.open_new_subject(),
            Message::EditSubject(id) => self.open_subject(id),
            Message::AskDeleteSubject(id) => self.ask_delete_subject(id),
            Message::DeleteSubject(id) => self.delete_subject(id),
            Message::OpenNewPosition => self.open_new_position(),
            Message::EditPosition(id) => self.open_position(id),
            Message::AskDeletePosition(id) => self.ask_delete_position(id),
            Message::DeletePosition(id) => self.delete_position(id),
            Message::OpenNewSlotType => self.open_new_slot_type(),
            Message::EditSlotType(id) => self.open_slot_type(id),
            Message::AskDeleteSlotType(id) => self.ask_delete_slot_type(id),
            Message::DeleteSlotType(id) => self.delete_slot_type(id),
            Message::OpenNewGroup => self.open_new_group(),
            Message::EditGroup(id) => self.open_group(id),
            Message::AskDeleteGroup(id) => self.ask_delete_group(id),
            Message::DeleteGroup(id) => self.delete_group(id),
            Message::OpenNewStream => self.open_new_stream(),
            Message::EditStream(id) => self.open_stream(id),
            Message::AskDeleteStream(id) => self.ask_delete_stream(id),
            Message::DeleteStream(id) => self.delete_stream(id),
            Message::OpenExport => self.open_export(),
            Message::OpenImport => self.open_import(),
            Message::OpenNewLocation => self.open_new_location(),
            Message::EditLocation(id) => self.open_location(id),
            Message::AskDeleteLocation(id) => self.ask_delete_location(id),
            Message::DeleteLocation(id) => self.delete_location(id),
            Message::AskDeleteAllSlots => self.ask_delete_all_slots(),
            Message::DeleteAllSlots => self.delete_all_slots(),
            Message::CloseModal => self.modal = None,
            Message::DismissBanner => self.banner = None,
            Message::TeacherSearch(value) => self.teacher_search = value,
            Message::SubjectSearch(value) => self.subject_search = value,
            Message::SetLessonTeacherFilter(filter) => {
                self.lesson_teacher_filter = match filter {
                    LessonTeacherFilter::Teacher(id) if self.teacher(id).is_none() => {
                        LessonTeacherFilter::All
                    }
                    filter => filter,
                };
            }
            Message::SlotForm(form_message) => self.update_slot_form(form_message),
            Message::TeacherForm(form_message) => self.update_teacher_form(form_message),
            Message::SubjectForm(form_message) => self.update_subject_form(form_message),
            Message::PositionForm(form_message) => self.update_position_form(form_message),
            Message::SlotTypeForm(form_message) => self.update_slot_type_form(form_message),
            Message::GroupForm(form_message) => self.update_group_form(form_message),
            Message::StreamForm(form_message) => self.update_stream_form(form_message),
            Message::LocationForm(form_message) => self.update_location_form(form_message),
            Message::ExportForm(form_message) => self.update_export_form(form_message),
            Message::ImportFilePicked(path) => self.set_import_file(path),
            Message::ImportForm(form_message) => {
                if let Some(task) = self.update_import_form(form_message) {
                    return task;
                }
            }
            Message::RetryStartup => self.retry_boot(),
            Message::Quit => return iced::exit(),
            Message::ScreenshotTick => {
                if !self.screenshot_requested
                    && let Some(path) = self.screenshot_path.clone()
                {
                    self.screenshot_requested = true;
                    return iced::window::oldest()
                        .and_then(iced::window::screenshot)
                        .map(move |screenshot| {
                            Message::ScreenshotSaved(
                                save_screenshot(&path, &screenshot)
                                    .map_err(|error| error.to_string()),
                            )
                        });
                }
            }
            Message::ScreenshotSaved(result) => {
                self.screenshot_path = None;
                match result {
                    Ok(()) => println!("Скриншот сохранён"),
                    Err(error) => eprintln!("Не удалось сохранить скриншот: {error}"),
                }
                return iced::exit();
            }
            Message::Event(event) => return self.handle_event(event),
        }

        if focus_schedule {
            crate::ui::schedule::focus_current_week_task(self)
        } else {
            Task::none()
        }
    }

    fn handle_event(&mut self, event: iced::Event) -> Task<Message> {
        let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event
        else {
            return Task::none();
        };
        match key {
            Key::Named(Named::Escape) => {
                if self.modal.is_some() {
                    self.modal = None;
                } else if self.banner.is_some() {
                    self.banner = None;
                }
            }
            Key::Character(character)
                if is_command(&modifiers)
                    && character.eq_ignore_ascii_case("n")
                    && self.startup_error.is_none()
                    && self.modal.is_none() =>
            {
                self.screen = Screen::Calendar;
                self.open_new_slot(None);
            }
            Key::Character(character)
                if is_command(&modifiers) && character.eq_ignore_ascii_case("q") =>
            {
                return iced::exit();
            }
            _ => {}
        }
        Task::none()
    }

    fn apply_report_filter(&mut self) {
        let mut errors = Vec::new();
        let from = match parse_date_input(&self.report.from_date) {
            Ok(Some(date)) => Some(date),
            Ok(None) => {
                errors.push("Укажите дату начала периода.".to_string());
                None
            }
            Err(error) => {
                errors.push(format!("Дата начала: {error}."));
                None
            }
        };
        let to = match parse_date_input(&self.report.to_date) {
            Ok(Some(date)) => Some(date),
            Ok(None) => {
                errors.push("Укажите дату окончания периода.".to_string());
                None
            }
            Err(error) => {
                errors.push(format!("Дата окончания: {error}."));
                None
            }
        };

        if let (Some(from), Some(to)) = (from, to)
            && from > to
        {
            errors.push("Дата начала не может быть позже даты окончания.".to_string());
        }
        if let Some(id) = self.report.teacher_id
            && self.teacher(id).is_none()
        {
            errors.push("Выбранный преподаватель больше не существует.".to_string());
        }

        if !errors.is_empty() {
            self.report.error = Some(errors.join(" "));
            return;
        }

        let Some(period) = from
            .zip(to)
            .and_then(|(from, to)| ReportPeriod::new(from, to))
        else {
            return;
        };
        let teacher_scope = self
            .report
            .teacher_id
            .map(TeacherScope::Only)
            .unwrap_or(TeacherScope::All);
        self.report.error = None;
        self.report.applied = AuditoriumQuery {
            period,
            teacher_scope,
        };
    }

    fn toggle_control(&mut self, slot_id: i64, date: NaiveDate) {
        let Some(slot) = self.slots.iter().find(|slot| slot.id == slot_id) else {
            self.set_banner("Занятие больше не существует");
            return;
        };
        if !slot.occurs_on(date) {
            self.set_banner("Занятие не проводится в выбранный день");
            return;
        }
        if date > self.today() {
            self.set_banner("Нельзя отметить контроль будущей датой");
            return;
        }
        let completed = !self.slot_control_completed(slot_id, date);
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.set_slot_control(slot_id, date, completed) {
            Ok(()) => {
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => self.set_banner(error.to_string()),
        }
    }

    fn update_slot_form(&mut self, message: SlotFormMessage) {
        let Some(Modal::Slot(editor)) = &mut self.modal else {
            return;
        };
        match message {
            SlotFormMessage::Weekday(value) => {
                editor.weekday = value;
                editor.error = None;
            }
            SlotFormMessage::OnceDate(value) => {
                editor.once_date = value;
                editor.weekday = crate::domain::date::parse_date_input(&editor.once_date)
                    .ok()
                    .flatten()
                    .map(crate::domain::model::Weekday::from_date)
                    .unwrap_or(editor.weekday);
                editor.error = None;
            }
            SlotFormMessage::Order(value) => {
                editor.order = value;
                editor.error = None;
            }
            SlotFormMessage::Type(value) => {
                editor.type_id = Some(value);
                editor.error = None;
            }
            SlotFormMessage::Duration(value) => {
                editor.duration = value;
                editor.error = None;
            }
            SlotFormMessage::Rating(value) => {
                editor.rating = value;
                editor.error = None;
            }
            SlotFormMessage::Location(choice) => {
                editor.location_id = choice.id;
                editor.error = None;
            }
            SlotFormMessage::Subject(choice) => {
                editor.subject_id = choice.id;
                editor.error = None;
            }
            SlotFormMessage::TopicNumber(value) => {
                editor.topic_number = value;
                editor.error = None;
            }
            SlotFormMessage::Description(value) => {
                editor.description = value;
                editor.error = None;
            }
            SlotFormMessage::ToggleTeacher(id) => {
                if !editor.selected_teachers.remove(&id) {
                    editor.selected_teachers.insert(id);
                }
                editor.error = None;
            }
            SlotFormMessage::ToggleGroup(id) => {
                if !editor.selected_groups.remove(&id) {
                    editor.selected_groups.insert(id);
                }
                editor.error = None;
            }
            SlotFormMessage::Save => self.save_slot(),
            SlotFormMessage::Cancel => self.modal = None,
            SlotFormMessage::RequestDelete => editor.confirm_delete = true,
            SlotFormMessage::ConfirmDelete => self.delete_current_slot(),
            SlotFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_slot(&mut self) {
        let Some(Modal::Slot(mut editor)) = self.modal.take() else {
            return;
        };
        let draft = App::slot_draft(&editor);
        let candidate = match draft.validate(
            &self.teachers,
            &self.groups,
            &self.slot_types,
            &self.locations,
            &self.subjects,
        ) {
            Ok(candidate) => candidate,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Slot(editor));
                return;
            }
        };
        let conflicts = find_conflicts(&candidate, &self.slots, &self.teachers, &self.groups);
        if !conflicts.is_empty() {
            let message = conflicts
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            editor.error = Some(message);
            self.modal = Some(Modal::Slot(editor));
            return;
        }
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Slot(editor));
            return;
        };
        match database.save_slot(&candidate) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Slot(editor));
            }
        }
    }

    fn delete_current_slot(&mut self) {
        let Some(Modal::Slot(editor)) = &self.modal else {
            return;
        };
        let Some(id) = editor.id else {
            self.modal = None;
            return;
        };
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_slot(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                if let Some(Modal::Slot(editor)) = &mut self.modal {
                    editor.error = Some(error.to_string());
                    editor.confirm_delete = false;
                }
            }
        }
    }

    fn ask_delete_all_slots(&mut self) {
        if self.slots.is_empty() {
            self.set_banner("В расписании нет занятий для удаления");
            return;
        }
        self.modal = Some(Modal::ConfirmDeleteAllSlots(
            super::state::ConfirmDeleteAllSlots {
                count: self.slots.len(),
            },
        ));
    }

    fn delete_all_slots(&mut self) {
        let Some(Modal::ConfirmDeleteAllSlots(_)) = &self.modal else {
            return;
        };
        let Some(database) = self.db.as_mut() else {
            self.modal = None;
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_all_slots() {
            Ok(deleted) => {
                self.modal = None;
                self.lesson_teacher_filter = LessonTeacherFilter::All;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                } else {
                    self.set_banner(format!("Удалено занятий: {deleted}"));
                }
            }
            Err(error) => {
                self.modal = None;
                self.set_banner(format!("Не удалось удалить занятия: {error}"));
            }
        }
    }

    fn update_teacher_form(&mut self, message: TeacherFormMessage) {
        let Some(Modal::Teacher(editor)) = &mut self.modal else {
            return;
        };
        match message {
            TeacherFormMessage::Name(value) => editor.name = value,
            TeacherFormMessage::ToggleSubject(id) => {
                if !editor.selected_subjects.remove(&id) {
                    editor.selected_subjects.insert(id);
                }
            }
            TeacherFormMessage::Note(value) => editor.note = value,
            TeacherFormMessage::Position(choice) => editor.position_id = choice.id,
            TeacherFormMessage::Rate(value) => editor.rate = value,
            TeacherFormMessage::Color(color) => editor.color = color,
            TeacherFormMessage::Save => {
                self.save_teacher();
                return;
            }
            TeacherFormMessage::Cancel => {
                self.modal = None;
                return;
            }
            TeacherFormMessage::RequestDelete => {
                editor.confirm_delete = true;
                return;
            }
            TeacherFormMessage::ConfirmDelete => {
                self.delete_current_teacher();
                return;
            }
            TeacherFormMessage::CancelDelete => {
                editor.confirm_delete = false;
                return;
            }
        }
        editor.error = None;
    }

    fn save_teacher(&mut self) {
        let Some(Modal::Teacher(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match validate_teacher_draft(
            &App::teacher_draft(&editor),
            &self.subjects,
            &self.positions,
        ) {
            Ok(teacher) => teacher,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Teacher(editor));
                return;
            }
        };
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Teacher(editor));
            return;
        };
        match database.save_teacher(&validated) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Teacher(editor));
            }
        }
    }

    fn delete_current_teacher(&mut self) {
        let Some(Modal::Teacher(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_teacher(id);
        } else {
            self.modal = None;
        }
    }

    fn update_subject_form(&mut self, message: SubjectFormMessage) {
        let Some(Modal::Subject(editor)) = &mut self.modal else {
            return;
        };
        match message {
            SubjectFormMessage::Name(value) => {
                editor.name = value;
                editor.error = None;
            }
            SubjectFormMessage::Alias(value) => {
                editor.alias = value;
                editor.error = None;
            }
            SubjectFormMessage::Save => self.save_subject(),
            SubjectFormMessage::Cancel => self.modal = None,
            SubjectFormMessage::RequestDelete => editor.confirm_delete = true,
            SubjectFormMessage::ConfirmDelete => self.delete_current_subject(),
            SubjectFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_subject(&mut self) {
        let Some(Modal::Subject(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match App::subject_draft(&editor) {
            Ok(subject) => subject,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Subject(editor));
                return;
            }
        };
        if self.subject_name_exists(&validated.name, validated.id) {
            editor.error = Some("Предмет с таким названием уже существует".to_string());
            self.modal = Some(Modal::Subject(editor));
            return;
        }
        if self.subject_alias_exists(&validated.alias, validated.id) {
            editor.error = Some("Предмет с таким сокращением уже существует".to_string());
            self.modal = Some(Modal::Subject(editor));
            return;
        }
        self.persist_subject(validated, editor);
    }

    fn persist_subject(
        &mut self,
        valid: crate::domain::validation::ValidatedSubject,
        mut editor: super::state::SubjectEditor,
    ) {
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Subject(editor));
            return;
        };
        match database.save_subject(&valid) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Subject(editor));
            }
        }
    }

    fn delete_current_subject(&mut self) {
        let Some(Modal::Subject(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_subject(id);
        } else {
            self.modal = None;
        }
    }

    fn delete_subject(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_subject(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.set_banner(error.to_string());
                self.modal = None;
            }
        }
    }

    fn update_position_form(&mut self, message: PositionFormMessage) {
        let Some(Modal::Position(editor)) = &mut self.modal else {
            return;
        };
        match message {
            PositionFormMessage::Name(value) => {
                editor.name = value;
                editor.error = None;
            }
            PositionFormMessage::AnnualHours(value) => {
                editor.annual_hours = value;
                editor.error = None;
            }
            PositionFormMessage::Save => self.save_position(),
            PositionFormMessage::Cancel => self.modal = None,
            PositionFormMessage::RequestDelete => editor.confirm_delete = true,
            PositionFormMessage::ConfirmDelete => self.delete_current_position(),
            PositionFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_position(&mut self) {
        let Some(Modal::Position(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match validate_position_draft(&App::position_draft(&editor)) {
            Ok(position) => position,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Position(editor));
                return;
            }
        };
        if self.position_name_exists(&validated.name, validated.id) {
            editor.error = Some("Должность с таким названием уже существует".to_string());
            self.modal = Some(Modal::Position(editor));
            return;
        }
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Position(editor));
            return;
        };
        match database.save_position(&validated) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Position(editor));
            }
        }
    }

    fn delete_current_position(&mut self) {
        let Some(Modal::Position(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_position(id);
        } else {
            self.modal = None;
        }
    }

    fn delete_position(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_position(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.set_banner(error.to_string());
                self.modal = None;
            }
        }
    }

    fn update_slot_type_form(&mut self, message: SlotTypeFormMessage) {
        let Some(Modal::SlotType(editor)) = &mut self.modal else {
            return;
        };
        match message {
            SlotTypeFormMessage::Name(value) => {
                editor.name = value;
                editor.error = None;
            }
            SlotTypeFormMessage::Alias(value) => {
                editor.alias = value;
                editor.error = None;
            }
            SlotTypeFormMessage::CountsAsLesson(value) => {
                editor.counts_as_lesson = value;
                editor.error = None;
            }
            SlotTypeFormMessage::Save => self.save_slot_type(),
            SlotTypeFormMessage::Cancel => self.modal = None,
            SlotTypeFormMessage::RequestDelete => editor.confirm_delete = true,
            SlotTypeFormMessage::ConfirmDelete => self.delete_current_slot_type(),
            SlotTypeFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_slot_type(&mut self) {
        let Some(Modal::SlotType(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match validate_slot_type_draft(&App::slot_type_draft(&editor)) {
            Ok(value) => value,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::SlotType(editor));
                return;
            }
        };
        if self.slot_type_name_exists(&validated.name, validated.id) {
            editor.error = Some("Тип занятия с таким названием уже существует".to_string());
            self.modal = Some(Modal::SlotType(editor));
            return;
        }
        if self.slot_type_alias_exists(&validated.alias, validated.id) {
            editor.error = Some("Тип занятия с таким сокращением уже существует".to_string());
            self.modal = Some(Modal::SlotType(editor));
            return;
        }
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::SlotType(editor));
            return;
        };
        match database.save_slot_type(&validated) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::SlotType(editor));
            }
        }
    }

    fn delete_current_slot_type(&mut self) {
        let Some(Modal::SlotType(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_slot_type(id);
        } else {
            self.modal = None;
        }
    }

    fn delete_slot_type(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_slot_type(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.modal = None;
                self.set_banner(error.to_string());
            }
        }
    }

    fn ask_delete_slot_type(&mut self, id: i64) {
        let Some(slot_type) = self.slot_type(id) else {
            self.set_banner("Тип занятия больше не существует");
            return;
        };
        if self.slot_type_usage(id) > 0 {
            self.set_banner(format!(
                "Тип «{}» используется в расписании и не может быть удалён",
                slot_type.name
            ));
            return;
        }
        self.open_slot_type(id);
        if let Some(Modal::SlotType(editor)) = &mut self.modal {
            editor.confirm_delete = true;
        }
    }

    fn update_group_form(&mut self, message: GroupFormMessage) {
        let Some(Modal::Group(editor)) = &mut self.modal else {
            return;
        };
        match message {
            GroupFormMessage::Name(value) => {
                editor.name = value;
                editor.error = None;
            }
            GroupFormMessage::Stream(choice) => {
                editor.stream_id = choice.id;
                editor.error = None;
            }
            GroupFormMessage::Save => self.save_group(),
            GroupFormMessage::Cancel => self.modal = None,
            GroupFormMessage::RequestDelete => editor.confirm_delete = true,
            GroupFormMessage::ConfirmDelete => self.delete_current_group(),
            GroupFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_group(&mut self) {
        let Some(Modal::Group(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match validate_group_draft(&App::group_draft(&editor), &self.streams) {
            Ok(value) => value,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Group(editor));
                return;
            }
        };
        if self.group_name_exists(&validated.name, validated.id) {
            editor.error = Some("Группа с таким названием уже существует".to_string());
            self.modal = Some(Modal::Group(editor));
            return;
        }
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Group(editor));
            return;
        };
        match database.save_group(&validated) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Group(editor));
            }
        }
    }

    fn delete_current_group(&mut self) {
        let Some(Modal::Group(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_group(id);
        } else {
            self.modal = None;
        }
    }

    fn ask_delete_group(&mut self, id: i64) {
        let Some(group_name) = self.group(id).map(|group| group.name.clone()) else {
            self.set_banner("Группа больше не существует");
            return;
        };
        let usage = self.group_usage(id);
        self.open_group(id);
        if let Some(Modal::Group(editor)) = &mut self.modal {
            editor.confirm_delete = true;
            editor.error = Some(format!(
                "Удалить группу «{}»? Она будет снята с занятий (всего {usage}).",
                group_name
            ));
        }
    }

    fn delete_group(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_group(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.modal = None;
                self.set_banner(error.to_string());
            }
        }
    }

    fn update_stream_form(&mut self, message: StreamFormMessage) {
        let Some(Modal::Stream(editor)) = &mut self.modal else {
            return;
        };
        match message {
            StreamFormMessage::Name(value) => {
                editor.name = value;
                editor.error = None;
            }
            StreamFormMessage::Save => self.save_stream(),
            StreamFormMessage::Cancel => self.modal = None,
            StreamFormMessage::RequestDelete => editor.confirm_delete = true,
            StreamFormMessage::ConfirmDelete => self.delete_current_stream(),
            StreamFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_stream(&mut self) {
        let Some(Modal::Stream(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match validate_stream_draft(&App::stream_draft(&editor)) {
            Ok(value) => value,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Stream(editor));
                return;
            }
        };
        if self.stream_name_exists(&validated.name, validated.id) {
            editor.error = Some("Поток с таким названием уже существует".to_string());
            self.modal = Some(Modal::Stream(editor));
            return;
        }
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Stream(editor));
            return;
        };
        match database.save_stream(&validated) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Stream(editor));
            }
        }
    }

    fn delete_current_stream(&mut self) {
        let Some(Modal::Stream(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_stream(id);
        } else {
            self.modal = None;
        }
    }

    fn ask_delete_stream(&mut self, id: i64) {
        let Some(stream_name) = self.stream(id).map(|stream| stream.name.clone()) else {
            self.set_banner("Поток больше не существует");
            return;
        };
        let count = self.stream_group_count(id);
        self.open_stream(id);
        if let Some(Modal::Stream(editor)) = &mut self.modal {
            editor.confirm_delete = true;
            editor.error = Some(format!(
                "Удалить поток «{}»? {} групп(ы) останутся без потока.",
                stream_name, count
            ));
        }
    }

    fn delete_stream(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_stream(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.modal = None;
                self.set_banner(error.to_string());
            }
        }
    }

    fn update_export_form(&mut self, message: ExportFormMessage) {
        let Some(Modal::Export(editor)) = &mut self.modal else {
            return;
        };
        match message {
            ExportFormMessage::Path(value) => {
                editor.path = value;
                editor.error = None;
            }
            ExportFormMessage::Save => self.save_export(),
            ExportFormMessage::Cancel => self.modal = None,
        }
    }

    fn save_export(&mut self) {
        let Some(Modal::Export(mut editor)) = self.modal.take() else {
            return;
        };
        let entered = editor.path.trim();
        if entered.is_empty() {
            editor.error = Some("Укажите путь для сохранения файла".to_string());
            self.modal = Some(Modal::Export(editor));
            return;
        }
        let mut path = std::path::PathBuf::from(entered);
        if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_none_or(|extension| !extension.eq_ignore_ascii_case("xlsx"))
        {
            path.set_extension("xlsx");
        }
        let table = crate::export::build_table(self);
        match crate::export::write_schedule_xlsx(&path, &table) {
            Ok(()) => {
                self.modal = None;
                self.set_banner(format!("Расписание выгружено: {}", path.display()));
            }
            Err(error) => {
                editor.error = Some(format!("Не удалось сохранить файл: {error}"));
                self.modal = Some(Modal::Export(editor));
            }
        }
    }

    fn update_import_form(&mut self, message: ImportFormMessage) -> Option<Task<Message>> {
        if !matches!(self.modal, Some(Modal::Import(_))) {
            return None;
        }
        match message {
            ImportFormMessage::ChooseFile => Some(Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("Книга Excel", &["xlsx", "xls"])
                        .pick_file()
                        .await
                        .map(|file| file.path().to_path_buf())
                },
                Message::ImportFilePicked,
            )),
            ImportFormMessage::Cancel => {
                self.modal = None;
                None
            }
            ImportFormMessage::LoadFile => {
                let Some(Modal::Import(editor)) = &self.modal else {
                    return None;
                };
                let path = editor.path.trim().to_string();
                if path.is_empty() {
                    self.set_import_error("Укажите путь к книге .xlsx или .xls");
                } else {
                    self.load_import_file(PathBuf::from(path));
                }
                None
            }
            ImportFormMessage::Path(value) => {
                let Some(Modal::Import(editor)) = &mut self.modal else {
                    return None;
                };
                if editor.path != value {
                    editor.path = value;
                    editor.sheet_names.clear();
                    editor.sheet = None;
                }
                editor.parsed = None;
                editor.report = None;
                editor.imported = false;
                editor.error = None;
                None
            }
            ImportFormMessage::Department(value) => {
                let Some(Modal::Import(editor)) = &mut self.modal else {
                    return None;
                };
                editor.department = value;
                editor.parsed = None;
                editor.report = None;
                editor.imported = false;
                editor.error = None;
                None
            }
            ImportFormMessage::Sheet(value) => {
                let Some(Modal::Import(editor)) = &mut self.modal else {
                    return None;
                };
                editor.sheet = Some(value);
                editor.parsed = None;
                editor.report = None;
                editor.imported = false;
                editor.error = None;
                None
            }
            ImportFormMessage::Check => {
                self.check_import();
                None
            }
            ImportFormMessage::Import => {
                self.commit_import();
                None
            }
        }
    }

    fn set_import_error(&mut self, message: impl Into<String>) {
        if let Some(Modal::Import(editor)) = &mut self.modal {
            editor.error = Some(message.into());
            editor.parsed = None;
            editor.report = None;
            editor.imported = false;
        }
    }

    fn load_import_file(&mut self, path: PathBuf) {
        let Some(Modal::Import(editor)) = &mut self.modal else {
            return;
        };
        editor.path = path.display().to_string();
        editor.sheet_names.clear();
        editor.sheet = None;
        editor.parsed = None;
        editor.report = None;
        editor.imported = false;
        editor.error = None;

        match import_sheet_names(&path) {
            Ok(names) => {
                editor.sheet = names.first().cloned();
                editor.sheet_names = names;
            }
            Err(error) => editor.error = Some(error.to_string()),
        }
    }

    fn set_import_file(&mut self, path: Option<PathBuf>) {
        if let Some(path) = path {
            self.load_import_file(path);
        }
    }

    fn check_import(&mut self) {
        let Some(Modal::Import(editor)) = &self.modal else {
            return;
        };
        let Some(sheet) = editor.sheet.clone() else {
            self.set_import_error("Сначала выберите лист книги");
            return;
        };
        let path = PathBuf::from(editor.path.trim());
        let department = editor.department.clone();
        let parsed = match parse_import_sheet(&path, &sheet, &department) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.set_import_error(error.to_string());
                return;
            }
        };
        let Some(database) = self.db.as_ref() else {
            self.set_import_error("База данных недоступна");
            return;
        };
        match database.preview_schedule_import(&parsed.lessons) {
            Ok(report) => {
                if let Some(Modal::Import(editor)) = &mut self.modal {
                    editor.parsed = Some(parsed);
                    editor.report = Some(report);
                    editor.imported = false;
                    editor.error = None;
                }
            }
            Err(error) => self.set_import_error(error.to_string()),
        }
    }

    fn commit_import(&mut self) {
        let Some(Modal::Import(editor)) = &self.modal else {
            return;
        };
        if !editor.imported && editor.report.is_some() {
            let Some(rows) = editor.parsed.as_ref().map(|parsed| parsed.lessons.clone()) else {
                self.set_import_error("Сначала выполните проверку файла");
                return;
            };
            let result = match self.db.as_mut() {
                Some(database) => database.import_schedule(&rows),
                None => {
                    self.set_import_error("База данных недоступна");
                    return;
                }
            };
            match result {
                Ok(report) => {
                    if let Some(Modal::Import(editor)) = &mut self.modal {
                        editor.report = Some(report);
                        editor.imported = true;
                        editor.error = None;
                    }
                    if let Err(error) = self.reload()
                        && let Some(Modal::Import(editor)) = &mut self.modal
                    {
                        editor.error = Some(error);
                    }
                }
                Err(error) => self.set_import_error(error.to_string()),
            }
        }
    }

    fn update_location_form(&mut self, message: LocationFormMessage) {
        let Some(Modal::Location(editor)) = &mut self.modal else {
            return;
        };
        match message {
            LocationFormMessage::Name(value) => {
                editor.name = value;
                editor.error = None;
            }
            LocationFormMessage::Save => self.save_location(),
            LocationFormMessage::Cancel => self.modal = None,
            LocationFormMessage::RequestDelete => editor.confirm_delete = true,
            LocationFormMessage::ConfirmDelete => self.delete_current_location(),
            LocationFormMessage::CancelDelete => editor.confirm_delete = false,
        }
    }

    fn save_location(&mut self) {
        let Some(Modal::Location(mut editor)) = self.modal.take() else {
            return;
        };
        let validated = match validate_location_draft(&App::location_draft(&editor)) {
            Ok(value) => value,
            Err(errors) => {
                editor.error = Some(validation_message(&errors));
                self.modal = Some(Modal::Location(editor));
                return;
            }
        };
        if self.location_name_exists(&validated.name, validated.id) {
            editor.error = Some("Место проведения с таким названием уже существует".to_string());
            self.modal = Some(Modal::Location(editor));
            return;
        }
        let Some(database) = self.db.as_mut() else {
            editor.error = Some("База данных недоступна".to_string());
            self.modal = Some(Modal::Location(editor));
            return;
        };
        match database.save_location(&validated) {
            Ok(_) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                editor.error = Some(error.to_string());
                self.modal = Some(Modal::Location(editor));
            }
        }
    }

    fn delete_current_location(&mut self) {
        let Some(Modal::Location(editor)) = &self.modal else {
            return;
        };
        if let Some(id) = editor.id {
            self.delete_location(id);
        } else {
            self.modal = None;
        }
    }

    fn ask_delete_location(&mut self, id: i64) {
        let Some(name) = self.location(id).map(|location| location.name.clone()) else {
            self.set_banner("Место проведения больше не существует");
            return;
        };
        let usage = self.location_usage(id);
        self.open_location(id);
        if let Some(Modal::Location(editor)) = &mut self.modal {
            editor.confirm_delete = true;
            editor.error = Some(format!(
                "Удалить место «{name}»? Оно будет снято с занятий (всего {usage})."
            ));
        }
    }

    fn delete_location(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_location(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.modal = None;
                self.set_banner(error.to_string());
            }
        }
    }

    fn delete_teacher(&mut self, id: i64) {
        let Some(database) = self.db.as_mut() else {
            self.set_banner("База данных недоступна");
            return;
        };
        match database.delete_teacher(id) {
            Ok(()) => {
                self.modal = None;
                if let Err(error) = self.reload() {
                    self.set_banner(error);
                }
            }
            Err(error) => {
                self.set_banner(error.to_string());
                self.modal = None;
            }
        }
    }
}

fn is_command(modifiers: &Modifiers) -> bool {
    modifiers.command() || modifiers.control()
}

fn save_screenshot(
    path: &std::path::Path,
    screenshot: &iced::window::Screenshot,
) -> Result<(), String> {
    let image = image::RgbaImage::from_raw(
        screenshot.size.width,
        screenshot.size.height,
        screenshot.rgba.to_vec(),
    )
    .ok_or_else(|| "некорректный размер изображения".to_string())?;
    image.save(path).map_err(|error| error.to_string())
}

#[cfg(test)]
#[allow(unused_must_use)]
mod tests {
    use super::*;
    use crate::app::state::{DictionaryTab, Modal};
    use crate::db::Database;
    use crate::domain::model::{SlotId, TeacherId, Weekday};
    use crate::domain::validation::{SlotCandidate, ValidatedTeacher};

    fn app() -> App {
        App::with_database(
            Database::open_in_memory().unwrap(),
            std::path::PathBuf::from(":memory:"),
        )
    }

    fn add_teacher(app: &mut App, name: &str) -> TeacherId {
        app.db
            .as_mut()
            .unwrap()
            .save_teacher(&ValidatedTeacher {
                id: None,
                name: name.to_string(),
                subject_ids: Vec::new(),
                position_id: None,
                rate_bp: 10_000,
                note: String::new(),
                color: "#2563EB".to_string(),
            })
            .unwrap()
    }

    fn add_slot(app: &mut App, date: NaiveDate, order: u8, teacher_id: TeacherId) -> SlotId {
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday: Weekday::from_date(date),
                once_date: Some(date),
                order_index: order,
                type_id: 1,
                duration_minutes: 90,
                rating: Some(4),
                location_id: None,
                subject_id: None,
                topic_number: String::new(),
                description: String::new(),
                teacher_ids: vec![teacher_id],
                group_ids: Vec::new(),
            })
            .unwrap()
    }

    #[test]
    fn starts_on_month_schedule_and_switches_sections() {
        let mut app = app();
        assert_eq!(app.view, CalendarView::Month);
        app.update(Message::SetView(CalendarView::Week));
        assert_eq!(app.view, CalendarView::Week);
        app.update(Message::ShowDictionaries(DictionaryTab::Groups));
        assert_eq!(app.screen, Screen::Dictionaries(DictionaryTab::Groups));
        app.update(Message::ShowWorkload);
        assert_eq!(app.screen, Screen::Workload);
        app.update(Message::ShowReports);
        assert_eq!(app.screen, Screen::Reports);
        app.update(Message::ShowCalendar);
        assert_eq!(app.screen, Screen::Calendar);
    }

    #[test]
    fn report_filters_apply_only_valid_periods_and_can_be_reset() {
        use crate::domain::date::{format_date_input, month_bounds};

        let mut app = app();
        let (month_from, month_to) = month_bounds(app.today());
        assert_eq!(
            app.report.applied.teacher_scope,
            crate::domain::report::TeacherScope::All
        );
        assert_eq!(app.report.applied.period.from(), month_from);
        assert_eq!(app.report.applied.period.to(), month_to);

        app.update(Message::ReportFromDate("01.01.2027".into()));
        app.update(Message::ReportToDate("31.01.2027".into()));
        app.update(Message::ApplyReportFilter);
        assert_eq!(
            app.report.applied.period.from(),
            NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
        );
        assert_eq!(
            app.report.applied.period.to(),
            NaiveDate::from_ymd_opt(2027, 1, 31).unwrap()
        );
        assert!(app.report.error.is_none());

        let applied = app.report.applied;
        app.update(Message::ReportFromDate("31.01.2027".into()));
        app.update(Message::ReportToDate("01.01.2027".into()));
        app.update(Message::ApplyReportFilter);
        assert_eq!(app.report.applied, applied);
        assert!(app.report.error.is_some());

        app.update(Message::ReportFromDate("29.02.2027".into()));
        app.update(Message::ApplyReportFilter);
        assert_eq!(app.report.applied, applied);
        assert!(app.report.error.is_some());
        app.update(Message::ReportFromDate(format_date_input(month_from)));
        assert!(app.report.error.is_none());

        app.update(Message::ResetReportFilter);
        assert_eq!(app.report.applied.teacher_scope, TeacherScope::All);
        assert_eq!(app.report.applied.period.from(), month_from);
        assert_eq!(app.report.applied.period.to(), month_to);
        assert_eq!(app.report.from_date, format_date_input(month_from));
        assert_eq!(app.report.to_date, format_date_input(month_to));
        assert!(app.report.error.is_none());
    }

    #[test]
    fn report_teacher_filter_is_applied_and_reset_after_deletion() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();

        app.update(Message::SelectReportTeacher(Some(teacher_id)));
        app.update(Message::ApplyReportFilter);
        assert_eq!(
            app.report.applied.teacher_scope,
            TeacherScope::Only(teacher_id)
        );

        app.update(Message::ShowReports);
        app.update(Message::ShowDictionaries(DictionaryTab::Teachers));
        app.update(Message::ShowReports);
        assert_eq!(
            app.report.applied.teacher_scope,
            TeacherScope::Only(teacher_id)
        );

        app.update(Message::DeleteTeacher(teacher_id));
        assert_eq!(app.report.applied.teacher_scope, TeacherScope::All);
        assert!(app.report.teacher_id.is_none());
        assert!(app.banner.is_some());
    }

    #[test]
    fn creates_and_edits_slot_through_new_form() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();

        app.update(Message::OpenNewSlot);
        app.update(Message::SlotForm(SlotFormMessage::OnceDate(
            "15.12.2026".into(),
        )));
        app.update(Message::SlotForm(SlotFormMessage::Order("2".into())));
        app.update(Message::SlotForm(SlotFormMessage::TopicNumber(
            "3.2".into(),
        )));
        app.update(Message::SlotForm(SlotFormMessage::Rating("5".into())));
        app.update(Message::SlotForm(SlotFormMessage::ToggleTeacher(
            teacher_id,
        )));
        app.update(Message::SlotForm(SlotFormMessage::Save));

        assert!(app.modal.is_none());
        assert_eq!(app.slots.len(), 1);
        assert_eq!(app.slots[0].weekday, Weekday::Tuesday);
        assert_eq!(app.slots[0].order_index, 2);
        assert_eq!(app.slots[0].topic_number, "3.2");
        assert_eq!(app.slots[0].rating, Some(5));
    }

    #[test]
    fn slot_form_saves_concrete_date_only() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();

        app.update(Message::OpenNewSlot);
        app.update(Message::SlotForm(SlotFormMessage::OnceDate(
            "19.12.2026".into(),
        )));
        app.update(Message::SlotForm(SlotFormMessage::ToggleTeacher(
            teacher_id,
        )));
        app.update(Message::SlotForm(SlotFormMessage::Save));

        assert_eq!(app.slots.len(), 1);
        assert_eq!(
            app.slots[0].once_date,
            Some(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap())
        );
        assert_eq!(app.slots[0].weekday, Weekday::Saturday);
    }

    #[test]
    fn blocks_second_slot_for_same_teacher_and_order() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();

        app.update(Message::OpenNewSlotFor {
            weekday: Weekday::Monday,
            teacher_id: Some(teacher_id),
            date: NaiveDate::from_ymd_opt(2026, 11, 16).unwrap(),
        });
        app.update(Message::SlotForm(SlotFormMessage::Save));
        assert_eq!(app.slots.len(), 1);
        let id = app.slots[0].id;

        app.update(Message::OpenSlot(id));
        app.update(Message::SlotForm(SlotFormMessage::Order("1".into())));
        app.update(Message::SlotForm(SlotFormMessage::Save));
        assert!(app.slots.len() == 1);
    }

    #[test]
    fn toggles_control_and_updates_teacher_badge() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let date = NaiveDate::from_ymd_opt(2020, 1, 6).unwrap();
        let slot_id = add_slot(&mut app, date, 1, teacher_id);
        app.reload().unwrap();
        app.update(Message::ToggleControl { slot_id, date });
        assert!(app.slot_control_completed(slot_id, date));
        assert_eq!(
            app.last_control_date(app.teacher(teacher_id).unwrap()),
            Some(date)
        );

        app.update(Message::ToggleControl { slot_id, date });
        assert!(!app.slot_control_completed(slot_id, date));
        assert_eq!(
            app.last_control_date(app.teacher(teacher_id).unwrap()),
            None
        );
    }

    #[test]
    fn rejects_future_control() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let today = app.today();
        let slot_id = add_slot(&mut app, today, 1, teacher_id);
        app.reload().unwrap();
        let future = today + chrono::Duration::days(14);

        app.update(Message::ToggleControl {
            slot_id,
            date: future,
        });
        assert!(app.controls.is_empty());
        assert!(app.banner.is_some());
    }

    #[test]
    fn day_panel_returns_slots_ordered_and_only_for_active_teacher() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
        add_slot(&mut app, date, 2, teacher_id);
        add_slot(&mut app, date, 1, teacher_id);
        app.reload().unwrap();

        let slots = app.day_slots(teacher_id, date);
        assert_eq!(
            slots
                .iter()
                .map(|slot| slot.order_index)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert!(
            app.day_slots(teacher_id, date + chrono::Duration::days(1))
                .is_empty()
        );
    }

    #[test]
    fn exports_schedule_to_xlsx_through_modal() {
        let mut app = app();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("schedule-export");
        app.update(Message::OpenExport);
        app.update(Message::ExportForm(crate::app::ExportFormMessage::Path(
            path.display().to_string(),
        )));
        app.update(Message::ExportForm(crate::app::ExportFormMessage::Save));

        assert!(app.modal.is_none());
        let file = path.with_extension("xlsx");
        let bytes = std::fs::read(&file).unwrap();
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert!(
            app.banner
                .as_ref()
                .is_some_and(|banner| banner.text.contains("выгружено"))
        );
    }

    #[test]
    fn non_repeating_slot_appears_only_on_its_date() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let date = app.today() + chrono::Duration::days(1);
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday: Weekday::from_date(date),
                once_date: Some(date),
                order_index: 1,
                type_id: 1,
                duration_minutes: 90,
                rating: None,
                location_id: None,
                subject_id: None,
                topic_number: String::new(),
                description: String::new(),
                teacher_ids: vec![teacher_id],
                group_ids: Vec::new(),
            })
            .unwrap();
        app.reload().unwrap();

        assert_eq!(app.day_slots(teacher_id, date).len(), 1);
        assert!(
            app.day_slots(teacher_id, date + chrono::Duration::days(7))
                .is_empty()
        );
        app.update(Message::ToggleControl {
            slot_id: app.slots[0].id,
            date,
        });
        assert!(app.controls.is_empty());
        assert!(app.banner.is_some());
    }

    #[test]
    fn dictionary_crud_forms() {
        let mut app = app();
        app.update(Message::OpenNewSlotType);
        app.update(Message::SlotTypeForm(SlotTypeFormMessage::Name(
            "Лекция".into(),
        )));
        app.update(Message::SlotTypeForm(SlotTypeFormMessage::Alias(
            " Л ".into(),
        )));
        app.update(Message::SlotTypeForm(SlotTypeFormMessage::Save));
        assert!(
            app.slot_types
                .iter()
                .any(|item| item.name == "Лекция" && item.alias == "л")
        );

        app.update(Message::OpenNewStream);
        app.update(Message::StreamForm(StreamFormMessage::Name("ИТ".into())));
        app.update(Message::StreamForm(StreamFormMessage::Save));
        let stream_id = app.streams[0].id;

        app.update(Message::OpenNewGroup);
        app.update(Message::GroupForm(GroupFormMessage::Name("ИС-1".into())));
        app.update(Message::GroupForm(GroupFormMessage::Stream(
            crate::app::StreamChoice {
                id: Some(stream_id),
                label: "ИТ".into(),
            },
        )));
        app.update(Message::GroupForm(GroupFormMessage::Save));
        assert_eq!(app.groups.len(), 1);
        assert_eq!(app.groups[0].stream_id, Some(stream_id));

        app.update(Message::OpenNewLocation);
        app.update(Message::LocationForm(LocationFormMessage::Name(
            "Аудитория 101".into(),
        )));
        app.update(Message::LocationForm(LocationFormMessage::Save));
        assert_eq!(app.locations.len(), 1);
        let location_id = app.locations[0].id;

        app.update(Message::AskDeleteLocation(location_id));
        assert!(matches!(app.modal, Some(Modal::Location(_))));
        app.update(Message::LocationForm(LocationFormMessage::ConfirmDelete));
        assert!(app.locations.is_empty());

        app.update(Message::AskDeleteGroup(app.groups[0].id));
        assert!(matches!(app.modal, Some(Modal::Group(_))));
        app.update(Message::GroupForm(GroupFormMessage::ConfirmDelete));
        assert!(app.groups.is_empty());
    }

    #[test]
    fn import_form_previews_and_commits_fixture() {
        let mut app = app();
        for name in [
            "Иванов Иван Иванович",
            "Петров Пётр Петрович",
            "Сидоров Сергей Сергеевич",
        ] {
            add_teacher(&mut app, name);
        }
        app.db
            .as_mut()
            .unwrap()
            .save_subject(&crate::domain::validation::ValidatedSubject {
                id: None,
                name: "Теория проектирования".into(),
                alias: "тпд".into(),
            })
            .unwrap();
        app.db
            .as_mut()
            .unwrap()
            .save_slot_type(&crate::domain::validation::ValidatedSlotType {
                id: None,
                name: "Лекция".into(),
                alias: "л".into(),
                counts_as_lesson: true,
            })
            .unwrap();
        app.reload().unwrap();

        app.update(Message::OpenImport);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/import-schedule.xlsx")
            .display()
            .to_string();
        app.update(Message::ImportForm(ImportFormMessage::Path(path)));
        app.update(Message::ImportForm(ImportFormMessage::LoadFile));
        app.update(Message::ImportForm(ImportFormMessage::Department(
            "15".into(),
        )));
        app.update(Message::ImportForm(ImportFormMessage::Check));

        let Some(Modal::Import(editor)) = &app.modal else {
            panic!("import modal is open");
        };
        assert_eq!(editor.sheet.as_deref(), Some("Расписание"));
        assert_eq!(editor.sheet_names.len(), 2);
        assert_eq!(editor.parsed.as_ref().unwrap().matched_rows, 8);
        assert_eq!(editor.report.as_ref().unwrap().accepted_rows, 5);
        assert_eq!(app.slots.len(), 0);

        app.update(Message::ImportForm(ImportFormMessage::Import));
        let Some(Modal::Import(editor)) = &app.modal else {
            panic!("import report stays open");
        };
        assert!(editor.imported);
        assert_eq!(editor.report.as_ref().unwrap().accepted_rows, 5);
        assert!(editor.error.is_none());
        assert_eq!(app.slots.len(), 5);
        assert_eq!(app.subjects.len(), 2);
        assert_eq!(app.teachers.len(), 3);
        assert!(app.slots.iter().all(|slot| slot.subject_id.is_some()));
    }

    #[test]
    fn unassigned_slots_open_their_day_panel_and_are_created_without_a_teacher() {
        let mut app = app();
        let date = NaiveDate::from_ymd_opt(2027, 1, 11).unwrap();
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday: Weekday::from_date(date),
                once_date: Some(date),
                order_index: 1,
                type_id: 1,
                duration_minutes: 90,
                rating: None,
                location_id: None,
                subject_id: None,
                topic_number: String::new(),
                description: String::new(),
                teacher_ids: Vec::new(),
                group_ids: Vec::new(),
            })
            .unwrap();
        app.reload().unwrap();

        assert_eq!(app.unassigned_slot_count(), 1);
        assert_eq!(app.unassigned_day_slots(date).len(), 1);
        assert!(app.teachers.is_empty());

        app.update(Message::OpenDayCell {
            teacher_id: None,
            date,
        });
        let Some(Modal::Day(panel)) = &app.modal else {
            panic!("unassigned day panel is open");
        };
        assert_eq!(panel.teacher_id, None);

        app.update(Message::OpenNewSlotFor {
            weekday: Weekday::from_date(date),
            teacher_id: None,
            date,
        });
        let Some(Modal::Slot(editor)) = &app.modal else {
            panic!("slot form is open");
        };
        assert_eq!(editor.order, "2");
        assert!(editor.selected_teachers.is_empty());

        app.update(Message::SlotForm(SlotFormMessage::Save));
        assert!(app.modal.is_none());
        assert_eq!(app.unassigned_slot_count(), 2);
        assert!(app.slots.iter().all(|slot| slot.teacher_ids.is_empty()));
    }

    #[test]
    fn delete_all_slots_requires_confirmation_and_keeps_dictionaries() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let date = NaiveDate::from_ymd_opt(2027, 2, 1).unwrap();
        add_slot(&mut app, date, 1, teacher_id);
        app.reload().unwrap();
        let types = app.slot_types.len();

        app.update(Message::ShowDictionaries(DictionaryTab::Slots));
        app.update(Message::AskDeleteAllSlots);
        assert!(matches!(app.modal, Some(Modal::ConfirmDeleteAllSlots(_))));
        app.update(Message::CloseModal);
        assert_eq!(app.slots.len(), 1);

        app.update(Message::AskDeleteAllSlots);
        app.update(Message::DeleteAllSlots);
        assert!(app.modal.is_none());
        assert!(app.slots.is_empty());
        assert!(app.controls.is_empty());
        assert_eq!(app.teachers.len(), 1);
        assert_eq!(app.slot_types.len(), types);
        assert!(
            app.banner
                .as_ref()
                .is_some_and(|banner| banner.text.contains("Удалено занятий: 1"))
        );
    }

    #[test]
    fn lessons_filter_supports_teacher_and_unassigned_choices() {
        let mut app = app();
        let first_teacher = add_teacher(&mut app, "Иванов");
        let second_teacher = add_teacher(&mut app, "Петров");
        app.reload().unwrap();
        let first_date = NaiveDate::from_ymd_opt(2027, 2, 1).unwrap();
        let second_date = NaiveDate::from_ymd_opt(2027, 2, 2).unwrap();
        let third_date = NaiveDate::from_ymd_opt(2027, 2, 3).unwrap();
        add_slot(&mut app, first_date, 1, first_teacher);
        add_slot(&mut app, second_date, 1, second_teacher);
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday: Weekday::from_date(third_date),
                once_date: Some(third_date),
                order_index: 1,
                type_id: 1,
                duration_minutes: 90,
                rating: None,
                location_id: None,
                subject_id: None,
                topic_number: String::new(),
                description: "Комментарий для карточки".to_string(),
                teacher_ids: Vec::new(),
                group_ids: Vec::new(),
            })
            .unwrap();
        app.reload().unwrap();

        app.update(Message::SetLessonTeacherFilter(
            LessonTeacherFilter::Unassigned,
        ));
        let unassigned = app.filtered_slots();
        assert_eq!(unassigned.len(), 1);
        assert_eq!(unassigned[0].description, "Комментарий для карточки");

        app.update(Message::SetLessonTeacherFilter(
            LessonTeacherFilter::Teacher(first_teacher),
        ));
        let first = app.filtered_slots();
        assert_eq!(first.len(), 1);
        assert!(first[0].has_teacher(first_teacher));

        app.update(Message::SetLessonTeacherFilter(
            LessonTeacherFilter::Teacher(second_teacher),
        ));
        app.update(Message::DeleteTeacher(second_teacher));
        assert_eq!(app.lesson_teacher_filter, LessonTeacherFilter::All);
        assert_eq!(app.filtered_slots().len(), 3);
    }
}

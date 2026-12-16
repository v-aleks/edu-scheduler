use chrono::NaiveDate;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Subscription, Task};
use std::time::Duration;

use crate::domain::date::shift_month;
use crate::domain::validation::{
    find_conflicts, validate_group_draft, validate_position_draft, validate_slot_type_draft,
    validate_stream_draft, validate_teacher_draft, validation_message,
};

use super::App;
use super::message::{
    GroupFormMessage, Message, PositionFormMessage, SlotFormMessage, SlotTypeFormMessage,
    StreamFormMessage, SubjectFormMessage, TeacherFormMessage,
};
use super::state::{CalendarView, Modal, Screen};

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
            Message::ShowDictionaries(tab) => {
                self.screen = Screen::Dictionaries(tab);
                self.modal = None;
            }
            Message::SetWorkloadYear(year) => self.workload_year = year.clamp(1900, 2200),
            Message::OpenNewSlot => self.open_new_slot(None),
            Message::OpenNewSlotFor {
                weekday,
                teacher_id,
                date,
            } => self.open_new_slot(Some((weekday, Some(teacher_id), Some(date)))),
            Message::OpenSlot(id) => self.open_slot(id),
            Message::OpenDayCell { teacher_id, date } => {
                if self.teacher(teacher_id).is_none() {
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
            Message::CloseModal => self.modal = None,
            Message::DismissBanner => self.banner = None,
            Message::TeacherSearch(value) => self.teacher_search = value,
            Message::SubjectSearch(value) => self.subject_search = value,
            Message::SlotForm(form_message) => self.update_slot_form(form_message),
            Message::TeacherForm(form_message) => self.update_teacher_form(form_message),
            Message::SubjectForm(form_message) => self.update_subject_form(form_message),
            Message::PositionForm(form_message) => self.update_position_form(form_message),
            Message::SlotTypeForm(form_message) => self.update_slot_type_form(form_message),
            Message::GroupForm(form_message) => self.update_group_form(form_message),
            Message::StreamForm(form_message) => self.update_stream_form(form_message),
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

    fn toggle_control(&mut self, slot_id: i64, date: NaiveDate) {
        let Some(slot) = self.slots.iter().find(|slot| slot.id == slot_id) else {
            self.set_banner("Слот больше не существует");
            return;
        };
        if !slot.occurs_on(date) {
            self.set_banner("Слот не проводится в выбранный день");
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
        let today = self.today();
        let Some(Modal::Slot(editor)) = &mut self.modal else {
            return;
        };
        match message {
            SlotFormMessage::Weekday(value) => {
                editor.weekday = value;
                editor.error = None;
            }
            SlotFormMessage::NotRepeating(value) => {
                editor.not_repeating = value;
                if value {
                    let current_date = crate::domain::date::parse_date_input(&editor.once_date)
                        .ok()
                        .flatten();
                    let matches_weekday = current_date.is_some_and(|date| {
                        crate::domain::model::Weekday::from_date(date) == editor.weekday
                    });
                    if !matches_weekday {
                        editor.once_date = crate::domain::date::format_date_input(
                            next_date_for_weekday(today, editor.weekday),
                        );
                    }
                }
                editor.error = None;
            }
            SlotFormMessage::OnceDate(value) => {
                editor.once_date = value;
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
            SlotFormMessage::Title(value) => {
                editor.title = value;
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
        let candidate = match draft.validate(&self.teachers, &self.groups, &self.slot_types) {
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
            TeacherFormMessage::PlanningEnd(value) => editor.planning_end = value,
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
            editor.error = Some("Тип слота с таким названием уже существует".to_string());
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
            self.set_banner("Тип слота больше не существует");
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
                "Удалить группу «{}»? Она будет снята с {usage} слот(ов).",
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

fn next_date_for_weekday(today: NaiveDate, weekday: crate::domain::model::Weekday) -> NaiveDate {
    let today_weekday = crate::domain::model::Weekday::from_date(today);
    let offset = (weekday.index() as i64 - today_weekday.index() as i64).rem_euclid(7);
    today + chrono::Duration::days(offset)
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
                planning_end_date: None,
                note: String::new(),
                color: "#2563EB".to_string(),
            })
            .unwrap()
    }

    fn add_slot(app: &mut App, weekday: Weekday, order: u8, teacher_id: TeacherId) -> SlotId {
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday,
                once_date: None,
                order_index: order,
                type_id: 1,
                duration_minutes: 90,
                rating: Some(4),
                title: "Математика".to_string(),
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
        app.update(Message::ShowCalendar);
        assert_eq!(app.screen, Screen::Calendar);
    }

    #[test]
    fn creates_and_edits_slot_through_new_form() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();

        app.update(Message::OpenNewSlot);
        app.update(Message::SlotForm(SlotFormMessage::Weekday(
            Weekday::Tuesday,
        )));
        app.update(Message::SlotForm(SlotFormMessage::Order("2".into())));
        app.update(Message::SlotForm(SlotFormMessage::Title("Алгебра".into())));
        app.update(Message::SlotForm(SlotFormMessage::Rating("5".into())));
        app.update(Message::SlotForm(SlotFormMessage::ToggleTeacher(
            teacher_id,
        )));
        app.update(Message::SlotForm(SlotFormMessage::Save));

        assert!(app.modal.is_none());
        assert_eq!(app.slots.len(), 1);
        assert_eq!(app.slots[0].weekday, Weekday::Tuesday);
        assert_eq!(app.slots[0].order_index, 2);
        assert_eq!(app.slots[0].rating, Some(5));
    }

    #[test]
    fn non_repeating_checkbox_saves_slot_with_concrete_date() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();

        app.update(Message::OpenNewSlot);
        app.update(Message::SlotForm(SlotFormMessage::Weekday(
            Weekday::Saturday,
        )));
        app.update(Message::SlotForm(SlotFormMessage::NotRepeating(true)));
        let Some(Modal::Slot(editor)) = &app.modal else {
            panic!("slot modal expected");
        };
        assert!(!editor.once_date.is_empty());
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
            teacher_id,
            date: NaiveDate::from_ymd_opt(2026, 11, 16).unwrap(),
        });
        app.update(Message::SlotForm(SlotFormMessage::Save));
        assert_eq!(app.slots.len(), 1);
        let id = app.slots[0].id;

        app.update(Message::OpenSlot(id));
        app.update(Message::SlotForm(SlotFormMessage::Order("1".into())));
        app.update(Message::SlotForm(SlotFormMessage::Title("Другое".into())));
        app.update(Message::SlotForm(SlotFormMessage::Save));
        assert!(app.slots.len() == 1);
    }

    #[test]
    fn toggles_control_and_updates_teacher_badge() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let slot_id = add_slot(&mut app, Weekday::Monday, 1, teacher_id);
        app.reload().unwrap();

        let date = NaiveDate::from_ymd_opt(2020, 1, 6).unwrap();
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
        let slot_id = add_slot(&mut app, Weekday::Monday, 1, teacher_id);
        app.reload().unwrap();
        let future = app.today() + chrono::Duration::days(14);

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
        add_slot(&mut app, Weekday::Monday, 2, teacher_id);
        add_slot(&mut app, Weekday::Monday, 1, teacher_id);
        app.reload().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();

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
    fn non_repeating_slot_appears_only_on_its_date() {
        let mut app = app();
        let teacher_id = add_teacher(&mut app, "Иванов");
        app.reload().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        app.db
            .as_mut()
            .unwrap()
            .save_slot(&SlotCandidate {
                id: None,
                weekday: Weekday::Saturday,
                once_date: Some(date),
                order_index: 1,
                type_id: 1,
                duration_minutes: 90,
                rating: None,
                title: "Разовое занятие".into(),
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
        app.update(Message::SlotTypeForm(SlotTypeFormMessage::Save));
        assert!(app.slot_types.iter().any(|item| item.name == "Лекция"));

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

        app.update(Message::AskDeleteGroup(app.groups[0].id));
        assert!(matches!(app.modal, Some(Modal::Group(_))));
        app.update(Message::GroupForm(GroupFormMessage::ConfirmDelete));
        assert!(app.groups.is_empty());
    }
}

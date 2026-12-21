use chrono::NaiveDate;
use iced::widget::{button, container, pick_list, row, scrollable, space, text};
use iced::{Alignment, Element, Fill, Length};

use crate::app::{App, Message};
use crate::domain::date::format_date_input;
use crate::domain::model::{Slot, Weekday};
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    if app.slots.is_empty() {
        return container(crate::ui::modal_helpers::empty_state(
            "Занятий пока нет",
            "Добавьте занятие или импортируйте расписание из Excel.",
            Some(("Создать занятие", Message::OpenNewSlot)),
        ))
        .padding([16, 18])
        .width(Fill)
        .height(Fill)
        .into();
    }

    let mut slots = app.filtered_slots();
    let shown = slots.len();
    slots.sort_by_key(|slot| {
        (
            slot.once_date.unwrap_or(NaiveDate::MAX),
            slot.order_index,
            slot.id,
        )
    });

    let mut list = iced::widget::column![].spacing(8).width(Fill);
    for slot in slots {
        list = list.push(item_row(app, slot));
    }

    let filter = pick_list(
        app.lesson_teacher_filter_choices(),
        Some(app.current_lesson_teacher_choice()),
        |choice| Message::SetLessonTeacherFilter(choice.filter),
    )
    .padding([7, 10])
    .text_size(13)
    .width(Length::Fixed(300.0));

    let list: Element<'_, Message> = if shown == 0 {
        crate::ui::modal_helpers::empty_state(
            "По фильтру занятий нет",
            "Выберите другого преподавателя или вариант «Все преподаватели».",
            None,
        )
    } else {
        scrollable(list)
            .height(Fill)
            .width(Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::default(),
            ))
            .into()
    };

    let page = iced::widget::column![
        row![
            text("Преподаватель")
                .size(11)
                .font(theme::semibold())
                .color(theme::MUTED),
            filter,
            space::horizontal(),
            text(format!(
                "Показано занятий: {} из {}",
                shown,
                app.slots.len()
            ))
            .size(12)
            .color(theme::MUTED),
            button(text("Удалить все").size(12))
                .padding([8, 13])
                .style(theme::danger_button)
                .on_press(Message::AskDeleteAllSlots),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill),
        list,
    ]
    .spacing(12)
    .width(Fill)
    .height(Fill);

    container(page)
        .padding([16, 18])
        .width(Fill)
        .height(Fill)
        .into()
}

fn item_row<'a>(app: &'a App, slot: &'a Slot) -> Element<'a, Message> {
    let date = slot
        .once_date
        .map(|date| {
            format!(
                "{} · {}",
                format_date_input(date),
                Weekday::from_date(date).short_label()
            )
        })
        .unwrap_or_else(|| "Без даты".to_string());
    let subject = slot
        .subject_id
        .and_then(|id| app.subject(id))
        .map(|subject| subject.name.as_str())
        .unwrap_or("Без дисциплины");
    let slot_type = app
        .slot_type(slot.type_id)
        .map(|slot_type| slot_type.name.as_str())
        .unwrap_or("Без типа");
    let location = slot
        .location_id
        .and_then(|id| app.location(id))
        .map(|location| location.name.as_str())
        .unwrap_or("Без места");
    let teachers: Vec<&str> = slot
        .teacher_ids
        .iter()
        .filter_map(|id| app.teacher(*id))
        .map(|teacher| teacher.display_name())
        .collect();
    let teachers = if teachers.is_empty() {
        "Без преподавателя".to_string()
    } else {
        teachers.join(", ")
    };
    let hours = ((slot.duration_minutes + 22) / 45).max(1);
    let topic = if slot.topic_number.trim().is_empty() {
        String::new()
    } else {
        format!("Тема: {}", slot.topic_number.trim())
    };

    let mut details = iced::widget::column![
        text(format!("{} · {}", app.slot_group_label(slot), subject))
            .size(14)
            .font(theme::semibold())
            .color(theme::TEXT),
        text(format!(
            "Пара {} · {slot_type} · {hours} акад. ч · {location}",
            slot.order_index
        ))
        .size(11)
        .color(theme::MUTED),
        text(format!("Преподаватели: {teachers}"))
            .size(11)
            .color(if slot.teacher_ids.is_empty() {
                theme::WARNING
            } else {
                theme::MUTED
            }),
    ]
    .spacing(2)
    .width(Fill);
    if !topic.is_empty() {
        details = details.push(text(topic).size(11).color(theme::MUTED));
    }
    if !slot.description.trim().is_empty() {
        details = details.push(
            text(format!("Комментарий: {}", slot.description.trim()))
                .size(11)
                .color(theme::WARNING),
        );
    }

    container(
        row![
            container(
                text(date)
                    .size(13)
                    .font(theme::semibold())
                    .color(theme::TEXT),
            )
            .width(Length::Fixed(150.0)),
            details,
            button(text("Изменить").size(12))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::OpenSlot(slot.id)),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding(14)
    .style(theme::card)
    .into()
}

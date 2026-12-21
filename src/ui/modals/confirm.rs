use iced::widget::{button, container, row, space, text};
use iced::{Alignment, Element, Length};

use crate::app::{
    ConfirmDeleteAllSlots, ConfirmDeletePosition, ConfirmDeleteSubject, ConfirmDeleteTeacher,
    Message,
};
use crate::ui::{strings, theme};

pub fn view(confirm: &ConfirmDeleteTeacher) -> Element<'_, Message> {
    let usage = if confirm.assigned_slots == 0 {
        "Преподаватель пока не назначен ни на одно занятие.".to_string()
    } else {
        format!(
            "Преподаватель будет снят с занятий: {}. Сами занятия сохранятся.",
            confirm.assigned_slots
        )
    };

    container(
        iced::widget::column![
            text("Удалить преподавателя?")
                .size(18)
                .font(theme::bold())
                .color(theme::TEXT),
            text(format!("«{}»", confirm.name))
                .size(14)
                .color(theme::TEXT),
            text(usage).size(12).color(theme::MUTED),
            row![
                space::horizontal(),
                button(text(strings::CANCEL).size(12))
                    .padding([9, 14])
                    .style(theme::secondary_button)
                    .on_press(Message::CloseModal),
                button(text(strings::DELETE).size(12))
                    .padding([9, 14])
                    .style(theme::danger_button)
                    .on_press(Message::DeleteTeacher(confirm.id)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .width(Length::Fixed(440.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

pub fn position_view(confirm: &ConfirmDeletePosition) -> Element<'_, Message> {
    let usage = if confirm.linked_teachers == 0 {
        "Должность пока не назначена ни одному преподавателю.".to_string()
    } else {
        format!(
            "Должность будет снята с преподавателей: {}. Сами преподаватели сохранятся.",
            confirm.linked_teachers
        )
    };

    container(
        iced::widget::column![
            text("Удалить должность?")
                .size(18)
                .font(theme::bold())
                .color(theme::TEXT),
            text(format!("«{}»", confirm.name))
                .size(14)
                .color(theme::TEXT),
            text(usage).size(12).color(theme::MUTED),
            row![
                space::horizontal(),
                button(text(strings::CANCEL).size(12))
                    .padding([9, 14])
                    .style(theme::secondary_button)
                    .on_press(Message::CloseModal),
                button(text(strings::DELETE).size(12))
                    .padding([9, 14])
                    .style(theme::danger_button)
                    .on_press(Message::DeletePosition(confirm.id)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .width(Length::Fixed(440.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

pub fn subject_view(confirm: &ConfirmDeleteSubject) -> Element<'_, Message> {
    let usage = if confirm.linked_teachers == 0 {
        "Предмет пока не назначен ни одному преподавателю.".to_string()
    } else {
        format!(
            "Предмет будет убран у преподавателей: {}. Сами преподаватели сохранятся.",
            confirm.linked_teachers
        )
    };

    container(
        iced::widget::column![
            text("Удалить предмет?")
                .size(18)
                .font(theme::bold())
                .color(theme::TEXT),
            text(format!("«{}»", confirm.name))
                .size(14)
                .color(theme::TEXT),
            text(usage).size(12).color(theme::MUTED),
            row![
                space::horizontal(),
                button(text(strings::CANCEL).size(12))
                    .padding([9, 14])
                    .style(theme::secondary_button)
                    .on_press(Message::CloseModal),
                button(text(strings::DELETE).size(12))
                    .padding([9, 14])
                    .style(theme::danger_button)
                    .on_press(Message::DeleteSubject(confirm.id)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .width(Length::Fixed(440.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

pub fn delete_all_slots_view(confirm: &ConfirmDeleteAllSlots) -> Element<'_, Message> {
    container(
        iced::widget::column![
            text("Удалить все занятия?")
                .size(18)
                .font(theme::bold())
                .color(theme::TEXT),
            text(format!("Будет удалено занятий: {}.", confirm.count))
                .size(14)
                .color(theme::TEXT),
            text("Будут удалены записи расписания, их отметки контроля и связи с преподавателями и группами. Справочники и преподаватели сохранятся. Это действие нельзя отменить.")
                .size(12)
                .color(theme::MUTED),
            row![
                space::horizontal(),
                button(text(strings::CANCEL).size(12))
                    .padding([9, 14])
                    .style(theme::secondary_button)
                    .on_press(Message::CloseModal),
                button(text("Удалить все").size(12))
                    .padding([9, 14])
                    .style(theme::danger_button)
                    .on_press(Message::DeleteAllSlots),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .width(Length::Fixed(500.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

use iced::widget::{checkbox, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Border, Element, Fill, Length};

use crate::app::SlotFormMessage as FormMessage;
use crate::app::{App, Message, SlotEditor};
use crate::domain::model::Weekday;
use crate::ui::modal_helpers::{actions, error_box, header, section};
use crate::ui::theme;

const ORDERS: &[&str] = &["1", "2", "3", "4", "5"];
const RATINGS: &[&str] = &["Без рейтинга", "1", "2", "3", "4", "5"];

pub fn view<'a>(app: &'a App, editor: &'a SlotEditor) -> Element<'a, Message> {
    let title = if editor.id.is_some() {
        "Редактирование слота"
    } else {
        "Новый слот"
    };

    let weekday = pick_list(&Weekday::ALL[..], Some(editor.weekday), |weekday| {
        Message::SlotForm(FormMessage::Weekday(weekday))
    })
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let order = pick_list(
        ORDERS,
        ORDERS.iter().find(|order| **order == editor.order).copied(),
        |value| Message::SlotForm(FormMessage::Order(value.to_string())),
    )
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let current_type = editor
        .type_id
        .and_then(|id| app.slot_types.iter().find(|slot_type| slot_type.id == id))
        .cloned();
    let slot_type = pick_list(app.slot_types.clone(), current_type, |slot_type| {
        Message::SlotForm(FormMessage::Type(slot_type.id))
    })
    .placeholder("Выберите тип")
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let duration = text_input("Минут", &editor.duration)
        .on_input(|value| Message::SlotForm(FormMessage::Duration(value)))
        .padding([8, 10])
        .size(13);

    let current_rating = if editor.rating.trim().is_empty() {
        "Без рейтинга"
    } else {
        editor.rating.as_str()
    };
    let rating = pick_list(RATINGS, Some(current_rating), |value| {
        Message::SlotForm(FormMessage::Rating(if value == "Без рейтинга" {
            String::new()
        } else {
            value.to_string()
        }))
    })
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let title_input = text_input("Например, лекция по алгебре", &editor.title)
        .on_input(|value| Message::SlotForm(FormMessage::Title(value)))
        .padding([8, 10])
        .size(13);
    let description = text_input("Комментарий", &editor.description)
        .on_input(|value| Message::SlotForm(FormMessage::Description(value)))
        .padding([8, 10])
        .size(13);

    let mut teacher_rows = iced::widget::column![].spacing(4).width(Fill);
    for teacher in &app.teachers {
        let teacher_id = teacher.id;
        let selected = editor.selected_teachers.contains(&teacher_id);
        let color = theme::teacher_color(&teacher.color);
        let swatch = container(text(""))
            .width(10)
            .height(10)
            .style(move |_theme| container::Style {
                background: Some(color.into()),
                border: Border {
                    color: theme::BORDER,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..container::Style::default()
            });
        teacher_rows = teacher_rows.push(
            row![
                swatch,
                checkbox(selected)
                    .label(app.teacher_label(teacher))
                    .size(13)
                    .on_toggle(move |_| Message::SlotForm(FormMessage::ToggleTeacher(teacher_id))),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        );
    }
    if app.teachers.is_empty() {
        teacher_rows =
            teacher_rows.push(text("Преподаватели не заданы").size(12).color(theme::MUTED));
    }
    let teachers = container(scrollable(teacher_rows).height(120))
        .padding(10)
        .width(Fill)
        .style(theme::muted_box);

    let mut group_rows = iced::widget::column![].spacing(4).width(Fill);
    for group in &app.groups {
        let group_id = group.id;
        let selected = editor.selected_groups.contains(&group_id);
        let label = group
            .stream_id
            .and_then(|id| app.stream(id))
            .map(|stream| format!("{} · {}", group.name, stream.name))
            .unwrap_or_else(|| group.name.clone());
        group_rows = group_rows.push(
            checkbox(selected)
                .label(label)
                .size(13)
                .on_toggle(move |_| Message::SlotForm(FormMessage::ToggleGroup(group_id))),
        );
    }
    if app.groups.is_empty() {
        group_rows = group_rows.push(text("Группы не заданы").size(12).color(theme::MUTED));
    }
    let groups = container(scrollable(group_rows).height(110))
        .padding(10)
        .width(Fill)
        .style(theme::muted_box);

    let not_repeating: Element<'_, Message> = checkbox(editor.not_repeating)
        .label("Не повторяется")
        .size(15)
        .on_toggle(|value| Message::SlotForm(FormMessage::NotRepeating(value)))
        .into();

    let schedule_field: Element<'_, Message> = if editor.not_repeating {
        let date = text_input("ДД.ММ.ГГГГ", &editor.once_date)
            .on_input(|value| Message::SlotForm(FormMessage::OnceDate(value)))
            .padding([8, 10])
            .size(13);
        section("Дата занятия", date.into())
    } else {
        section("День недели", weekday.into())
    };

    let controls = row![
        section("Порядок (1–5)", order.into()),
        section("Тип слота", slot_type.into()),
        schedule_field,
    ]
    .spacing(10)
    .width(Fill);

    let mut content = iced::widget::column![
        controls,
        not_repeating,
        text(if editor.not_repeating {
            "Слот появится только в указанную дату и не войдёт в недельное повторение."
        } else {
            "Слот повторяется каждую неделю в выбранный день."
        })
        .size(11)
        .color(theme::MUTED),
        row![
            section("Длительность, минут", duration.into()),
            section("Рейтинг", rating.into()),
        ]
        .spacing(10)
        .width(Fill),
        section("Название", title_input.into()),
        section("Описание", description.into()),
        section("Преподаватели", teachers.into()),
        section("Группы", groups.into()),
        text("Слот повторяется каждую неделю. Время начала и конца не задаётся.")
            .size(11)
            .color(theme::MUTED),
    ]
    .spacing(12)
    .width(Fill);

    if let Some(error) = &editor.error {
        content = content.push(error_box(error));
    }

    container(
        iced::widget::column![
            header(title),
            content,
            actions(
                editor.id.is_some(),
                editor.confirm_delete,
                Message::SlotForm(FormMessage::RequestDelete),
                Message::SlotForm(FormMessage::ConfirmDelete),
                Message::SlotForm(FormMessage::CancelDelete),
                Message::SlotForm(FormMessage::Save),
            ),
        ]
        .spacing(14)
        .width(Fill),
    )
    .width(Length::Fixed(620.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

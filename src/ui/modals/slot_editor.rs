use iced::widget::{checkbox, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Border, Element, Fill, Length};

use crate::app::SlotFormMessage as FormMessage;
use crate::app::{App, Message, SlotEditor};
use crate::ui::modal_helpers::{actions, error_box, header, section};
use crate::ui::theme;

const ORDERS: &[&str] = &["1", "2", "3", "4", "5"];
const RATINGS: &[&str] = &["Без рейтинга", "1", "2", "3", "4", "5"];
const MODAL_MAX_HEIGHT: f32 = 680.0;

pub fn view<'a>(app: &'a App, editor: &'a SlotEditor) -> Element<'a, Message> {
    let title = if editor.id.is_some() {
        "Редактирование занятия"
    } else {
        "Новое занятие"
    };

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

    let subject = pick_list(
        app.subject_choices(),
        Some(app.current_subject_choice(editor.subject_id)),
        |choice| Message::SlotForm(FormMessage::Subject(choice)),
    )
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

    let location = pick_list(
        app.location_choices(),
        Some(app.current_location_choice(editor.location_id)),
        |choice| Message::SlotForm(FormMessage::Location(choice)),
    )
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let topic_number = text_input("Например, 3.2", &editor.topic_number)
        .on_input(|value| Message::SlotForm(FormMessage::TopicNumber(value)))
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

    let date = text_input("ДД.ММ.ГГГГ", &editor.once_date)
        .on_input(|value| Message::SlotForm(FormMessage::OnceDate(value)))
        .padding([8, 10])
        .size(13);

    let controls = row![
        section("Порядок (1–5)", order.into()),
        section("Тип занятия", slot_type.into()),
        section("Дата занятия", date.into()),
    ]
    .spacing(10)
    .width(Fill);

    let fields = iced::widget::column![
        controls,
        section("Дисциплина", subject.into()),
        text("Занятие проводится только в указанную дату.")
            .size(11)
            .color(theme::MUTED),
        row![
            section("Длительность, акад. ч", duration.into()),
            section("Рейтинг", rating.into()),
        ]
        .spacing(10)
        .width(Fill),
        section("Место проведения", location.into()),
        section("Номер темы", topic_number.into()),
        section("Описание", description.into()),
        section("Преподаватели", teachers.into()),
        section("Группы", groups.into()),
        text("Время начала и конца не задаётся.")
            .size(11)
            .color(theme::MUTED),
    ]
    .spacing(12)
    .width(Fill);

    // Прокручиваются только поля. Заголовок и кнопки остаются на месте,
    // поэтому сохранение и отмена доступны даже в минимальном окне.
    let form = scrollable(fields).width(Fill).height(Fill);
    let mut layout = iced::widget::column![header(title), form]
        .spacing(14)
        .width(Fill)
        .height(Fill);
    if let Some(error) = &editor.error {
        layout = layout.push(error_box(error));
    }
    layout = layout.push(actions(
        editor.id.is_some(),
        editor.confirm_delete,
        Message::SlotForm(FormMessage::RequestDelete),
        Message::SlotForm(FormMessage::ConfirmDelete),
        Message::SlotForm(FormMessage::CancelDelete),
        Message::SlotForm(FormMessage::Save),
    ));

    container(layout)
        .width(Length::Fixed(620.0))
        .height(Fill)
        .max_height(MODAL_MAX_HEIGHT)
        .padding(22)
        .style(theme::modal)
        .into()
}

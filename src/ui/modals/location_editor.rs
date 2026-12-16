use iced::widget::{container, text, text_input};
use iced::{Element, Fill, Length};

use crate::app::LocationFormMessage as FormMessage;
use crate::app::{LocationEditor, Message};
use crate::ui::modal_helpers::{actions, error_box, header, section};
use crate::ui::theme;

pub fn view(editor: &LocationEditor) -> Element<'_, Message> {
    let title = if editor.id.is_some() {
        "Редактирование места проведения"
    } else {
        "Новое место проведения"
    };
    let name = text_input("Например, Аудитория 101", &editor.name)
        .on_input(|value| Message::LocationForm(FormMessage::Name(value)))
        .padding([8, 10])
        .size(13);

    let mut content = iced::widget::column![
        section("Название", name.into()),
        text("Место выбирается в форме занятия.")
            .size(11)
            .color(theme::MUTED),
    ]
    .spacing(14)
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
                Message::LocationForm(FormMessage::RequestDelete),
                Message::LocationForm(FormMessage::ConfirmDelete),
                Message::LocationForm(FormMessage::CancelDelete),
                Message::LocationForm(FormMessage::Save),
            ),
        ]
        .spacing(16)
        .width(Fill),
    )
    .width(Length::Fixed(460.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

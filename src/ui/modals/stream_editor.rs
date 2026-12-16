use iced::widget::{container, text_input};
use iced::{Element, Fill, Length};

use crate::app::StreamFormMessage as FormMessage;
use crate::app::{Message, StreamEditor};
use crate::ui::modal_helpers::{actions, error_box, header, section};
use crate::ui::theme;

pub fn view(editor: &StreamEditor) -> Element<'_, Message> {
    let title = if editor.id.is_some() {
        "Редактирование потока"
    } else {
        "Новый поток"
    };
    let name = text_input("Например, ИТ-2026", &editor.name)
        .on_input(|value| Message::StreamForm(FormMessage::Name(value)))
        .padding([8, 10])
        .size(13);

    let mut content = iced::widget::column![section("Название", name.into())]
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
                Message::StreamForm(FormMessage::RequestDelete),
                Message::StreamForm(FormMessage::ConfirmDelete),
                Message::StreamForm(FormMessage::CancelDelete),
                Message::StreamForm(FormMessage::Save),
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

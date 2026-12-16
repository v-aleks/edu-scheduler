use iced::widget::{container, pick_list, text, text_input};
use iced::{Element, Fill, Length};

use crate::app::GroupFormMessage as FormMessage;
use crate::app::{App, GroupEditor, Message};
use crate::ui::modal_helpers::{actions, error_box, header, section};
use crate::ui::theme;

pub fn view<'a>(app: &'a App, editor: &'a GroupEditor) -> Element<'a, Message> {
    let title = if editor.id.is_some() {
        "Редактирование группы"
    } else {
        "Новая группа"
    };
    let name = text_input("Например, ИС-21", &editor.name)
        .on_input(|value| Message::GroupForm(FormMessage::Name(value)))
        .padding([8, 10])
        .size(13);
    let streams = pick_list(
        app.stream_choices(),
        Some(app.current_stream_choice(editor.stream_id)),
        |choice| Message::GroupForm(FormMessage::Stream(choice)),
    )
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let mut content = iced::widget::column![
        section("Название", name.into()),
        section("Поток", streams.into()),
        text("Группу можно назначить в занятие в редакторе занятия.")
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
                Message::GroupForm(FormMessage::RequestDelete),
                Message::GroupForm(FormMessage::ConfirmDelete),
                Message::GroupForm(FormMessage::CancelDelete),
                Message::GroupForm(FormMessage::Save),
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

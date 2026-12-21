use iced::widget::{checkbox, container, text, text_input};
use iced::{Element, Fill, Length};

use crate::app::SlotTypeFormMessage as FormMessage;
use crate::app::{Message, SlotTypeEditor};
use crate::ui::modal_helpers::{actions, error_box, header, section};
use crate::ui::theme;

pub fn view(editor: &SlotTypeEditor) -> Element<'_, Message> {
    let title = if editor.id.is_some() {
        "Редактирование типа занятия"
    } else {
        "Новый тип занятия"
    };
    let name = text_input("Например, лекция", &editor.name)
        .on_input(|value| Message::SlotTypeForm(FormMessage::Name(value)))
        .padding([8, 10])
        .size(13);
    let alias = text_input("Например, л", &editor.alias)
        .on_input(|value| Message::SlotTypeForm(FormMessage::Alias(value)))
        .padding([8, 10])
        .size(13);
    let counts: Element<'_, Message> = checkbox(editor.counts_as_lesson)
        .label("Учитывать в нагрузке")
        .size(15)
        .on_toggle(|value| Message::SlotTypeForm(FormMessage::CountsAsLesson(value)))
        .into();

    let mut content = iced::widget::column![
        section("Название", name.into()),
        section("Сокращение для импорта (alias)", alias.into()),
        text("Необязательно. Например, alias «л» связывает колонку «Вид занятия» с лекцией.")
            .size(11)
            .color(theme::MUTED),
        counts,
        text("Занятия с выключенным признаком не входят в часы и дни нагрузки.")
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
                Message::SlotTypeForm(FormMessage::RequestDelete),
                Message::SlotTypeForm(FormMessage::ConfirmDelete),
                Message::SlotTypeForm(FormMessage::CancelDelete),
                Message::SlotTypeForm(FormMessage::Save),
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

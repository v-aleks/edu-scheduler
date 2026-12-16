use iced::widget::{button, container, row, space, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use crate::app::ExportFormMessage as FormMessage;
use crate::app::{ExportEditor, Message};
use crate::ui::modal_helpers::{error_box, header, section};
use crate::ui::theme;

pub fn view(editor: &ExportEditor) -> Element<'_, Message> {
    let path = text_input("Путь к файлу .xlsx", &editor.path)
        .on_input(|value| Message::ExportForm(FormMessage::Path(value)))
        .padding([8, 10])
        .size(13);

    let mut content = iced::widget::column![
        section("Куда сохранить", path.into()),
        text("Будет выгружен месяц, открытый в расписании: в заголовках — дни месяца, в первом столбце — преподаватели, в остальных ячейках — их занятия с номером порядка и группой.")
            .size(11)
            .color(theme::MUTED),
    ]
    .spacing(12)
    .width(Fill);

    if let Some(error) = &editor.error {
        content = content.push(error_box(error));
    }

    let footer = row![
        space::horizontal(),
        button(text("Отмена").size(12))
            .padding([9, 14])
            .style(theme::secondary_button)
            .on_press(Message::ExportForm(FormMessage::Cancel)),
        button(text("Выгрузить").size(12))
            .padding([9, 16])
            .style(theme::primary_button)
            .on_press(Message::ExportForm(FormMessage::Save)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    container(
        iced::widget::column![header("Экспорт расписания в XLSX"), content, footer,]
            .spacing(16)
            .width(Fill),
    )
    .width(Length::Fixed(620.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

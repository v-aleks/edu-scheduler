use iced::widget::{button, container, row, scrollable, text};
use iced::{Alignment, Element, Fill};

use crate::app::{App, Message};
use crate::domain::model::Stream;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let body: Element<'_, Message> = if app.streams.is_empty() {
        crate::ui::modal_helpers::empty_state(
            "Пока нет потоков",
            "Поток объединяет группы. Удаление потока не удаляет группы.",
            Some(("+ Поток", Message::OpenNewStream)),
        )
    } else {
        let mut list = iced::widget::column![].spacing(8).width(Fill);
        for stream in &app.streams {
            list = list.push(item_row(app, stream));
        }
        scrollable(list)
            .height(Fill)
            .width(Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::default(),
            ))
            .into()
    };

    container(body)
        .width(Fill)
        .height(Fill)
        .padding([16, 18])
        .style(|_theme| container::Style {
            background: Some(theme::BACKGROUND.into()),
            ..container::Style::default()
        })
        .into()
}

fn item_row<'a>(app: &'a App, stream: &'a Stream) -> Element<'a, Message> {
    let count = app.stream_group_count(stream.id);
    container(
        row![
            iced::widget::column![
                text(stream.name.clone())
                    .size(15)
                    .font(theme::semibold())
                    .color(theme::TEXT),
                text(format!("Групп: {count}")).size(11).color(theme::MUTED),
            ]
            .spacing(2)
            .width(Fill),
            button(text("Изменить").size(12))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::EditStream(stream.id)),
            button(text("Удалить").size(12))
                .padding([7, 11])
                .style(theme::ghost_button)
                .on_press(Message::AskDeleteStream(stream.id)),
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

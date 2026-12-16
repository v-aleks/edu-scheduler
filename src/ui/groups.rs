use iced::widget::{button, container, row, scrollable, text};
use iced::{Alignment, Element, Fill};

use crate::app::{App, Message};
use crate::domain::model::Group;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let body: Element<'_, Message> = if app.groups.is_empty() {
        crate::ui::modal_helpers::empty_state(
            "Пока нет групп",
            "Добавьте группу и при необходимости укажите поток.",
            Some(("+ Группа", Message::OpenNewGroup)),
        )
    } else {
        let mut list = iced::widget::column![].spacing(8).width(Fill);
        for group in &app.groups {
            list = list.push(item_row(app, group));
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

fn item_row<'a>(app: &'a App, group: &'a Group) -> Element<'a, Message> {
    let stream = group
        .stream_id
        .and_then(|id| app.stream(id))
        .map(|stream| stream.name.as_str())
        .unwrap_or("Без потока");
    container(
        row![
            iced::widget::column![
                text(group.name.clone())
                    .size(15)
                    .font(theme::semibold())
                    .color(theme::TEXT),
                text(format!("Поток: {stream}"))
                    .size(11)
                    .color(theme::MUTED),
            ]
            .spacing(2)
            .width(Fill),
            button(text("Изменить").size(12))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::EditGroup(group.id)),
            button(text("Удалить").size(12))
                .padding([7, 11])
                .style(theme::ghost_button)
                .on_press(Message::AskDeleteGroup(group.id)),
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

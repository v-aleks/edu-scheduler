use iced::widget::{button, container, row, scrollable, text};
use iced::{Alignment, Element, Fill};

use crate::app::{App, Message};
use crate::domain::model::SlotType;
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let body: Element<'_, Message> = if app.slot_types.is_empty() {
        crate::ui::modal_helpers::empty_state(
            "Пока нет типов слотов",
            "Добавьте тип и укажите, учитывается ли он в нагрузке.",
            Some(("+ Тип слота", Message::OpenNewSlotType)),
        )
    } else {
        let mut list = iced::widget::column![].spacing(8).width(Fill);
        for slot_type in &app.slot_types {
            list = list.push(item_row(app, slot_type));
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

fn item_row<'a>(app: &'a App, slot_type: &'a SlotType) -> Element<'a, Message> {
    let usage = app.slot_type_usage(slot_type.id);
    container(
        row![
            iced::widget::column![
                text(slot_type.name.clone())
                    .size(15)
                    .font(theme::semibold())
                    .color(theme::TEXT),
                text(format!("Используется в {usage} слот(ах)"))
                    .size(11)
                    .color(theme::MUTED),
            ]
            .spacing(2)
            .width(Fill),
            container(
                text(if slot_type.counts_as_lesson {
                    "Учитывается в нагрузке"
                } else {
                    "Не учитывается"
                })
                .size(11)
                .color(theme::MUTED),
            )
            .padding([4, 8])
            .style(theme::muted_box),
            button(text("Изменить").size(12))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::EditSlotType(slot_type.id)),
            button(text("Удалить").size(12))
                .padding([7, 11])
                .style(theme::ghost_button)
                .on_press(Message::AskDeleteSlotType(slot_type.id)),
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

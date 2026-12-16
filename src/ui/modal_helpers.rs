use iced::widget::{button, container, row, space, text};
use iced::{Alignment, Border, Element, Fill, Length};

use crate::app::Message;
use crate::ui::{strings, theme};

pub fn section<'a>(label: &'static str, control: Element<'a, Message>) -> Element<'a, Message> {
    iced::widget::column![
        text(label)
            .size(11)
            .font(theme::semibold())
            .color(theme::MUTED),
        control,
    ]
    .spacing(5)
    .width(Fill)
    .into()
}

pub fn error_box(message: &str) -> Element<'_, Message> {
    container(text(message).size(12).color(theme::DANGER))
        .padding(10)
        .width(Fill)
        .style(|_theme| container::Style {
            background: Some(theme::DANGER_SOFT.into()),
            border: Border {
                color: theme::DANGER_SOFT,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

pub fn header(title: &'static str) -> Element<'static, Message> {
    row![
        text(title).size(20).font(theme::bold()).color(theme::TEXT),
        space::horizontal(),
        button(text("×").size(20))
            .padding([0, 8])
            .style(theme::ghost_button)
            .on_press(Message::CloseModal),
    ]
    .align_y(Alignment::Center)
    .into()
}

pub fn actions(
    has_id: bool,
    confirm_delete: bool,
    ask_delete: Message,
    confirm: Message,
    cancel_delete: Message,
    save: Message,
) -> Element<'static, Message> {
    if confirm_delete {
        return row![
            text("Удалить запись?").size(12).color(theme::DANGER),
            space::horizontal(),
            button(text(strings::CANCEL).size(12))
                .padding([7, 12])
                .style(theme::secondary_button)
                .on_press(cancel_delete),
            button(text(strings::DELETE).size(12))
                .padding([7, 12])
                .style(theme::danger_button)
                .on_press(confirm),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into();
    }

    row![
        if has_id {
            Element::from(
                button(text(strings::DELETE).size(12))
                    .padding([9, 12])
                    .style(theme::ghost_button)
                    .on_press(ask_delete),
            )
        } else {
            Element::from(space().width(0))
        },
        space::horizontal(),
        button(text(strings::CANCEL).size(12))
            .padding([9, 14])
            .style(theme::secondary_button)
            .on_press(Message::CloseModal),
        button(text(strings::SAVE).size(12))
            .padding([9, 16])
            .style(theme::primary_button)
            .on_press(save),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

pub fn empty_state(
    title: &'static str,
    hint: &'static str,
    action: Option<(&'static str, Message)>,
) -> Element<'static, Message> {
    let mut content = iced::widget::column![
        text(title)
            .size(18)
            .font(theme::semibold())
            .color(theme::TEXT),
        text(hint).size(12).color(theme::MUTED),
    ]
    .spacing(8)
    .align_x(Alignment::Center);

    if let Some((label, message)) = action {
        content = content.push(
            button(text(label).size(12))
                .padding([9, 14])
                .style(theme::primary_button)
                .on_press(message),
        );
    }

    container(content)
        .width(Fill)
        .height(Length::Fill)
        .center_x(Fill)
        .center_y(Fill)
        .padding(40)
        .into()
}

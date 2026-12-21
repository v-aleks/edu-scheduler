use iced::widget::{button, container, row, space, text};
use iced::{Alignment, Element, Fill};

use crate::app::{App, DictionaryTab, Message};
use crate::ui::{
    groups, lessons, locations, positions, slot_types, streams, subjects, teachers, theme,
};

pub fn view(app: &App, tab: DictionaryTab) -> Element<'_, Message> {
    let mut tabs = row![].spacing(4).align_y(Alignment::Center);
    for item in DictionaryTab::ALL {
        tabs = tabs.push(
            button(text(item.label()).size(12))
                .padding([7, 12])
                .style(if item == tab {
                    theme::active_toggle
                } else {
                    theme::inactive_toggle
                })
                .on_press(Message::ShowDictionaries(item)),
        );
    }

    let body: Element<'_, Message> = match tab {
        DictionaryTab::Teachers => teachers::view(app),
        DictionaryTab::Subjects => subjects::view(app),
        DictionaryTab::Positions => positions::view(app),
        DictionaryTab::SlotTypes => slot_types::view(app),
        DictionaryTab::Groups => groups::view(app),
        DictionaryTab::Streams => streams::view(app),
        DictionaryTab::Locations => locations::view(app),
        DictionaryTab::Slots => lessons::view(app),
    };

    iced::widget::column![
        container(
            row![
                text("Справочники")
                    .size(20)
                    .font(theme::bold())
                    .color(theme::TEXT),
                space().width(18),
                tabs,
                space::horizontal(),
                button(text("Создать").size(12))
                    .padding([8, 13])
                    .style(theme::primary_button)
                    .on_press(create_message(tab)),
            ]
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .padding([12, 18])
        .width(Fill)
        .style(|_theme| container::Style {
            background: Some(theme::SURFACE.into()),
            ..container::Style::default()
        }),
        container(body).width(Fill).height(Fill),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn create_message(tab: DictionaryTab) -> Message {
    match tab {
        DictionaryTab::Teachers => Message::OpenNewTeacher,
        DictionaryTab::Subjects => Message::OpenNewSubject,
        DictionaryTab::Positions => Message::OpenNewPosition,
        DictionaryTab::SlotTypes => Message::OpenNewSlotType,
        DictionaryTab::Groups => Message::OpenNewGroup,
        DictionaryTab::Streams => Message::OpenNewStream,
        DictionaryTab::Locations => Message::OpenNewLocation,
        DictionaryTab::Slots => Message::OpenNewSlot,
    }
}

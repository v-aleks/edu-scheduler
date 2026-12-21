use iced::widget::{button, container, row, space, text};
use iced::{Alignment, Border, Element, Fill};

use crate::app::{App, DictionaryTab, Message, Screen};
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let calendar_active = matches!(app.screen, Screen::Calendar);
    let workload_active = matches!(app.screen, Screen::Workload);
    let reports_active = matches!(app.screen, Screen::Reports);
    let dictionaries_active = matches!(app.screen, Screen::Dictionaries(_));
    let dictionaries_target = match app.screen {
        Screen::Dictionaries(tab) => tab,
        _ => DictionaryTab::Teachers,
    };

    container(
        row![
            text("Edu Scheduler")
                .size(17)
                .font(theme::bold())
                .color(theme::TEXT),
            space().width(24),
            nav_button("Расписание", calendar_active, Message::ShowCalendar),
            nav_button("Нагрузка", workload_active, Message::ShowWorkload),
            nav_button("Отчеты", reports_active, Message::ShowReports),
            nav_button(
                "Справочники",
                dictionaries_active,
                Message::ShowDictionaries(dictionaries_target),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding([12, 18])
    .width(Fill)
    .style(|_theme| container::Style {
        background: Some(theme::SURFACE.into()),
        border: Border {
            color: theme::BORDER,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn nav_button(label: &'static str, active: bool, message: Message) -> Element<'static, Message> {
    button(text(label).size(13))
        .padding([8, 14])
        .style(if active {
            theme::active_toggle
        } else {
            theme::inactive_toggle
        })
        .on_press(message)
        .into()
}

pub fn banner(app: &App) -> Option<Element<'_, Message>> {
    let banner = app.banner.as_ref()?;
    Some(
        container(
            row![
                text(banner.text.clone()).size(13).color(theme::TEXT),
                space::horizontal(),
                button(text("×").size(18))
                    .padding([0, 8])
                    .style(theme::ghost_button)
                    .on_press(Message::DismissBanner),
            ]
            .align_y(Alignment::Center)
            .spacing(12),
        )
        .padding([10, 14])
        .width(Fill)
        .style(theme::banner)
        .into(),
    )
}

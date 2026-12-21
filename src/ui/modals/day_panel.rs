use chrono::Datelike;
use iced::widget::{button, checkbox, container, row, scrollable, space, text};
use iced::{Alignment, Element, Fill, Length};

use crate::app::{App, DayPanel, Message};
use crate::domain::date::month_name_genitive;
use crate::domain::model::Weekday;
use crate::ui::theme;

pub fn view<'a>(app: &'a App, panel: &'a DayPanel) -> Element<'a, Message> {
    let weekday = Weekday::from_date(panel.date);
    let date_label = format!(
        "{}, {} {} {}",
        weekday.long_label(),
        panel.date.day(),
        month_name_genitive(panel.date.month()),
        panel.date.year()
    );
    let (heading, slots) = match panel.teacher_id {
        Some(teacher_id) => {
            let Some(teacher) = app.teacher(teacher_id) else {
                return text("Преподаватель не найден").into();
            };
            (
                format!("{} — {date_label}", teacher.display_name()),
                app.day_slots(teacher_id, panel.date),
            )
        }
        None => (
            format!("Без преподавателя — {date_label}"),
            app.unassigned_day_slots(panel.date),
        ),
    };

    let mut list = iced::widget::column![].spacing(8).width(Fill);
    for slot in &slots {
        let completed = app.slot_control_completed(slot.id, panel.date);
        let slot_type = app
            .slot_type(slot.type_id)
            .map(|slot_type| slot_type.name.as_str())
            .unwrap_or("Без типа");
        let rating = slot
            .rating
            .map(|rating| format!(" · рейтинг {rating}"))
            .unwrap_or_default();
        let topic = if slot.topic_number.trim().is_empty() {
            String::new()
        } else {
            format!(" · тема {}", slot.topic_number.trim())
        };
        let location = slot
            .location_id
            .and_then(|id| app.location(id))
            .map(|location| location.name.as_str())
            .unwrap_or("Без места");
        let subject = slot
            .subject_id
            .and_then(|id| app.subject(id))
            .map(|subject| format!("{} · ", subject.name))
            .unwrap_or_default();

        let control: Element<'_, Message> = if panel.date <= app.today() {
            checkbox(completed)
                .label("Контроль")
                .size(14)
                .on_toggle({
                    let slot_id = slot.id;
                    let date = panel.date;
                    move |_| Message::ToggleControl { slot_id, date }
                })
                .into()
        } else {
            row![
                checkbox(completed).label("Контроль").size(14),
                text("доступен в день занятия").size(10).color(theme::MUTED),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        };

        list = list.push(
            container(
                iced::widget::column![
                    row![
                        container(
                            text(slot.order_index.to_string())
                                .size(12)
                                .font(theme::semibold())
                                .color(theme::ACCENT),
                        )
                        .padding([3, 8])
                        .style(theme::muted_box),
                        iced::widget::column![
                            text(app.slot_group_label(slot))
                                .size(14)
                                .font(theme::semibold())
                                .color(theme::TEXT),
                            text(format!(
                                "{subject}{slot_type} · {} акад. ч{rating} · {location}{topic}",
                                ((slot.duration_minutes + 22) / 45).max(1)
                            ))
                            .size(11)
                            .color(theme::MUTED),
                        ]
                        .spacing(1)
                        .width(Fill),
                        button(text("Изменить").size(11))
                            .padding([6, 9])
                            .style(theme::secondary_button)
                            .on_press(Message::OpenSlot(slot.id)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
                    control,
                ]
                .spacing(8)
                .width(Fill),
            )
            .padding(12)
            .width(Fill)
            .style(theme::card),
        );
    }

    if slots.is_empty() {
        list = list.push(
            container(text("В этот день занятий нет").size(12).color(theme::MUTED))
                .padding(16)
                .width(Fill)
                .style(theme::muted_box),
        );
    }

    let can_add = slots.len() < 5;
    let add: Element<'_, Message> = if can_add {
        button(text("+ Занятие в этот день").size(12))
            .padding([8, 12])
            .style(theme::primary_button)
            .on_press(Message::OpenNewSlotFor {
                weekday,
                teacher_id: panel.teacher_id,
                date: panel.date,
            })
            .into()
    } else {
        text("Все пять порядков заняты")
            .size(11)
            .color(theme::MUTED)
            .into()
    };

    container(
        iced::widget::column![
            row![
                iced::widget::column![
                    text(heading)
                        .size(17)
                        .font(theme::bold())
                        .color(theme::TEXT),
                    text(format!("Занятий: {}", slots.len()))
                        .size(11)
                        .color(theme::MUTED),
                ]
                .spacing(2)
                .width(Fill),
                button(text("×").size(20))
                    .padding([0, 8])
                    .style(theme::ghost_button)
                    .on_press(Message::CloseModal),
            ]
            .align_y(Alignment::Center),
            scrollable(list).height(Length::Fixed(330.0)),
            row![space().width(0), add].align_y(Alignment::Center),
        ]
        .spacing(14)
        .width(Fill),
    )
    .width(Length::Fixed(680.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

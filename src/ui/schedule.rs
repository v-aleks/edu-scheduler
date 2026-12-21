use chrono::{Datelike, NaiveDate};
use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, scroll_to};
use iced::advanced::widget::{Id, operate};
use iced::widget::{button, container, row, scrollable, space, text};
use iced::{Alignment, Border, Element, Fill, Length, Task};

use crate::app::{App, CalendarView, Message, Screen};
use crate::domain::date::{format_month, format_week_range, week_start};
use crate::domain::model::{Slot, Teacher, Weekday};
use crate::ui::theme;

const SCHEDULE_SCROLL_ID: &str = "schedule-dates-scroll";

fn date_column_width(view: CalendarView) -> f32 {
    match view {
        CalendarView::Month => 112.0,
        CalendarView::Week => 140.0,
    }
}

/// Scrolls the month grid so the week containing today is visible. The teacher
/// column stays fixed on the left and does not participate in this scroll.
pub(crate) fn focus_current_week_task(app: &App) -> Task<Message> {
    if app.screen != Screen::Calendar || app.view != CalendarView::Month {
        return Task::none();
    }

    let today = app.today();
    if app.anchor.year() != today.year() || app.anchor.month() != today.month() {
        return Task::none();
    }

    let dates = app.calendar_dates();
    let current_week_start = week_start(today);
    let Some(index) = dates.iter().position(|date| *date >= current_week_start) else {
        return Task::none();
    };

    let offset_x = index as f32 * date_column_width(app.view);
    operate(scroll_to(
        Id::from(SCHEDULE_SCROLL_ID),
        AbsoluteOffset {
            x: Some(offset_x),
            y: None,
        },
    ))
}

pub fn view(app: &App) -> Element<'_, Message> {
    let dates = app.calendar_dates();
    let column_width = date_column_width(app.view);

    let mut teacher_rows =
        iced::widget::column![header_cell("Преподаватель", TEACHER_COLUMN_WIDTH)]
            .spacing(0)
            .width(Length::Fixed(TEACHER_COLUMN_WIDTH));
    let mut date_header = row![].spacing(0).align_y(Alignment::Center);
    for date in &dates {
        date_header = date_header.push(date_header_cell(*date, column_width, app.today()));
    }
    let mut date_rows = iced::widget::column![date_header]
        .spacing(0)
        .width(Length::Shrink);
    let has_unassigned = app.unassigned_slot_count() > 0;

    for teacher in &app.teachers {
        let row_height = schedule_row_height(app, teacher, &dates, column_width);
        teacher_rows = teacher_rows.push(teacher_cell(teacher, app, row_height));

        let mut date_row = row![].spacing(0).align_y(Alignment::Center);
        for date in &dates {
            date_row = date_row.push(cell(app, Some(teacher.id), *date, column_width, row_height));
        }
        date_rows = date_rows.push(date_row);
    }
    if has_unassigned {
        let row_height = schedule_unassigned_row_height(app, &dates, column_width);
        teacher_rows = teacher_rows.push(unassigned_teacher_cell(app, row_height));
        let mut date_row = row![].spacing(0).align_y(Alignment::Center);
        for date in &dates {
            date_row = date_row.push(cell(app, None, *date, column_width, row_height));
        }
        date_rows = date_rows.push(date_row);
    }

    let dates_scroll = scrollable(date_rows)
        .id(Id::from(SCHEDULE_SCROLL_ID))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        ))
        .width(Fill)
        .height(Length::Shrink);

    let grid: Element<'_, Message> =
        if app.teachers.is_empty() && !has_unassigned {
            container(
                iced::widget::column![
                text("Пока нет преподавателей")
                    .size(18)
                    .font(theme::semibold())
                    .color(theme::TEXT),
                text("Добавьте преподавателей в разделе «Справочники», чтобы построить расписание.")
                    .size(12)
                    .color(theme::MUTED),
                button(text("Открыть преподавателей").size(12))
                    .padding([8, 13])
                    .style(theme::primary_button)
                    .on_press(Message::ShowDictionaries(
                        crate::app::DictionaryTab::Teachers
                    )),
            ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .into()
        } else {
            let content = row![teacher_rows, dates_scroll]
                .spacing(0)
                .width(Fill)
                .align_y(Alignment::Start);
            scrollable(container(content).padding([0, 16]))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::default(),
                ))
                .width(Fill)
                .height(Fill)
                .into()
        };

    iced::widget::column![
        toolbar(app),
        container(grid)
            .width(Fill)
            .height(Fill)
            .style(|_theme| container::Style {
                background: Some(theme::BACKGROUND.into()),
                ..container::Style::default()
            })
    ]
    .spacing(0)
    .width(Fill)
    .height(Fill)
    .into()
}

fn toolbar(app: &App) -> Element<'_, Message> {
    let period = match app.view {
        CalendarView::Week => format_week_range(week_start(app.anchor)),
        CalendarView::Month => format_month(app.anchor),
    };

    container(
        row![
            button(text("←").size(14))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::Previous),
            button(text("Сегодня").size(13))
                .padding([7, 12])
                .style(theme::secondary_button)
                .on_press(Message::Today),
            button(text("→").size(14))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::Next),
            text(period)
                .size(17)
                .font(theme::semibold())
                .color(theme::TEXT),
            space::horizontal(),
            toggle(
                "Неделя",
                app.view == CalendarView::Week,
                Message::SetView(CalendarView::Week)
            ),
            toggle(
                "Месяц",
                app.view == CalendarView::Month,
                Message::SetView(CalendarView::Month)
            ),
            button(text("Экспорт XLSX").size(12))
                .padding([7, 12])
                .style(theme::secondary_button)
                .on_press(Message::OpenExport),
            button(text("Импорт Excel").size(12))
                .padding([7, 12])
                .style(theme::secondary_button)
                .on_press(Message::OpenImport),
            button(text("+ Занятие").size(13))
                .padding([8, 13])
                .style(theme::primary_button)
                .on_press(Message::OpenNewSlot),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .padding([14, 18])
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

fn toggle(label: &'static str, selected: bool, message: Message) -> Element<'static, Message> {
    button(text(label).size(12))
        .padding([6, 12])
        .style(if selected {
            theme::active_toggle
        } else {
            theme::inactive_toggle
        })
        .on_press(message)
        .into()
}

fn header_cell(label: &'static str, width: f32) -> Element<'static, Message> {
    container(
        text(label)
            .size(11)
            .font(theme::semibold())
            .color(theme::MUTED),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(46.0))
    .padding([0, 8])
    .align_y(iced::alignment::Vertical::Center)
    .style(|_theme| container::Style {
        background: Some(theme::SURFACE_MUTED.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn date_header_cell(date: NaiveDate, width: f32, today: NaiveDate) -> Element<'static, Message> {
    let weekday = Weekday::from_date(date);
    let background = if date == today {
        theme::TODAY_BG
    } else if weekday.is_weekend() {
        theme::WEEKEND_BG
    } else {
        theme::SURFACE_MUTED
    };
    let color = if date == today {
        theme::ACCENT
    } else {
        theme::MUTED
    };

    container(
        iced::widget::column![
            text(weekday.short_label()).size(10).color(color),
            text(format!("{:02}", date.day()))
                .size(14)
                .font(theme::semibold())
                .color(theme::TEXT),
        ]
        .spacing(0)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(46.0))
    .center_x(Length::Fixed(width))
    .center_y(Length::Fixed(46.0))
    .style(move |_theme| container::Style {
        background: Some(background.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn teacher_cell<'a>(teacher: &'a Teacher, app: &'a App, height: f32) -> Element<'a, Message> {
    let color = theme::teacher_color(&teacher.color);
    container(
        row![
            container(text(""))
                .width(10)
                .height(10)
                .style(move |_theme| container::Style {
                    background: Some(color.into()),
                    border: Border {
                        color: theme::BORDER,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..container::Style::default()
                }),
            iced::widget::column![
                text(teacher.display_name().to_string())
                    .size(13)
                    .font(theme::semibold())
                    .color(theme::TEXT)
                    .width(Fill)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                text(format!(
                    "Занятий: {}",
                    app.slot_count_for_teacher(teacher.id)
                ))
                .size(10)
                .color(theme::MUTED),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(TEACHER_COLUMN_WIDTH))
    .height(Length::Fixed(height))
    .padding([0, 10])
    .align_y(iced::alignment::Vertical::Center)
    .style(|_theme| container::Style {
        background: Some(theme::SURFACE.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn unassigned_teacher_cell<'a>(app: &'a App, height: f32) -> Element<'a, Message> {
    container(
        row![
            container(text("!").size(11).font(theme::bold()).color(theme::WHITE))
                .width(18)
                .height(18)
                .center_x(Length::Fixed(18.0))
                .center_y(Length::Fixed(18.0))
                .style(|_theme| container::Style {
                    background: Some(theme::WARNING.into()),
                    border: Border {
                        color: theme::WARNING,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..container::Style::default()
                }),
            iced::widget::column![
                text("Без преподавателя")
                    .size(13)
                    .font(theme::semibold())
                    .color(theme::TEXT),
                text(format!("Занятий: {}", app.unassigned_slot_count()))
                    .size(10)
                    .color(theme::MUTED),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(TEACHER_COLUMN_WIDTH))
    .height(Length::Fixed(height))
    .padding([0, 10])
    .align_y(iced::alignment::Vertical::Center)
    .style(|_theme| container::Style {
        background: Some(theme::WARNING_SOFT.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn cell<'a>(
    app: &'a App,
    teacher_id: Option<crate::domain::model::TeacherId>,
    date: NaiveDate,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    let slots = match teacher_id {
        Some(teacher_id) => app.day_slots(teacher_id, date),
        None => app.unassigned_day_slots(date),
    };
    let today = date == app.today();
    let weekend = Weekday::from_date(date).is_weekend();

    let mut content = iced::widget::column![].spacing(3).width(Fill);
    for slot in slots.iter().take(5) {
        content = content.push(slot_chip(app, slot, width));
    }
    if slots.is_empty() {
        content = content.push(
            text("·")
                .size(15)
                .color(theme::BORDER_STRONG)
                .width(Fill)
                .align_x(Alignment::Center),
        );
    }

    let background = if today {
        theme::TODAY_BG
    } else if weekend {
        theme::WEEKEND_BG
    } else {
        theme::SURFACE
    };

    button(
        container(content)
            .width(Fill)
            .height(Length::Fixed(height))
            .padding([4, 5]),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .padding(0)
    .style(move |_theme, status| button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed => theme::ACCENT_SOFT,
                _ => background,
            }
            .into(),
        ),
        text_color: theme::TEXT,
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..button::Style::default()
    })
    .on_press(Message::OpenDayCell { teacher_id, date })
    .into()
}

fn slot_card_label(app: &App, slot: &Slot) -> String {
    let mut label = format!("{} · {}", slot.order_index, app.slot_group_label(slot));
    let topic = slot.topic_number.trim();
    if !topic.is_empty() {
        label.push_str(&format!(" · тема {topic}"));
    }
    let comment = slot.description.trim();
    if !comment.is_empty() {
        label.push('\n');
        label.push_str(comment);
    }
    label
}

fn slot_chip<'a>(app: &'a App, slot: &Slot, cell_width: f32) -> Element<'a, Message> {
    let slot_type = app.slot_type(slot.type_id);
    let counts = slot_type.is_none_or(|slot_type| slot_type.counts_as_lesson);
    let background = if counts {
        theme::ACCENT_SOFT
    } else {
        theme::SURFACE_MUTED
    };
    let color = if counts { theme::ACCENT } else { theme::MUTED };
    let label = slot_card_label(app, slot);
    let height = chip_height(&label, cell_width);

    container(
        text(label)
            .size(9)
            .color(color)
            .width(Fill)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
    )
    .width(Fill)
    .height(Length::Fixed(height))
    .padding([2, 4])
    .style(move |_theme| container::Style {
        background: Some(background.into()),
        border: Border {
            color: background,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

const TEACHER_COLUMN_WIDTH: f32 = 280.0;
const TEACHER_NAME_FONT: f32 = 13.0;
const SLOT_FONT: f32 = 9.0;

/// Rough but deliberately conservative line count. It is used only to size a
/// table row high enough for wrapped text; the widget itself wraps the text.
fn wrapped_line_count(value: &str, available_width: f32, font_size: f32) -> usize {
    let capacity = (available_width / (font_size * 0.68)).floor().max(1.0) as usize;
    value
        .lines()
        .map(|line| line.chars().count().div_ceil(capacity).max(1))
        .sum()
}

fn chip_height(label: &str, cell_width: f32) -> f32 {
    let available = (cell_width - 18.0).max(1.0);
    let lines = wrapped_line_count(label, available, SLOT_FONT);
    lines as f32 * 12.0 + 6.0
}

fn schedule_row_height(app: &App, teacher: &Teacher, dates: &[NaiveDate], cell_width: f32) -> f32 {
    let name_capacity = TEACHER_COLUMN_WIDTH - 48.0;
    let name_lines = wrapped_line_count(teacher.display_name(), name_capacity, TEACHER_NAME_FONT);
    let teacher_height = name_lines as f32 * 17.0 + 16.0 + 8.0;

    let mut height = teacher_height.max(62.0);
    for date in dates {
        let slots = app.day_slots(teacher.id, *date);
        height = height.max(slots_cell_height(app, &slots, cell_width));
    }
    height
}

fn schedule_unassigned_row_height(app: &App, dates: &[NaiveDate], cell_width: f32) -> f32 {
    let name_capacity = TEACHER_COLUMN_WIDTH - 48.0;
    let name_lines = wrapped_line_count("Без преподавателя", name_capacity, TEACHER_NAME_FONT);
    let mut height = (name_lines as f32 * 17.0 + 16.0 + 8.0).max(62.0);
    for date in dates {
        let slots = app.unassigned_day_slots(*date);
        height = height.max(slots_cell_height(app, &slots, cell_width));
    }
    height
}

fn slots_cell_height(app: &App, slots: &[&Slot], cell_width: f32) -> f32 {
    let visible = slots.len().min(5);
    if visible == 0 {
        return 28.0;
    }
    let chips: f32 = slots
        .iter()
        .take(5)
        .map(|slot| chip_height(&slot_card_label(app, slot), cell_width))
        .sum();
    chips + 3.0 * (visible as f32 - 1.0) + 8.0
}

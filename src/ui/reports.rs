use iced::widget::{button, container, pick_list, row, scrollable, space, text, text_input};
use iced::{Alignment, Border, Element, Fill, Length, Theme};

use crate::app::{App, Message};
use crate::domain::date::format_date_input;
use crate::domain::report::{
    AuditoriumReport, TeacherAuditoriumLoad, TeacherScope, auditorium_report,
};
use crate::domain::workload::ACADEMIC_HOUR_MINUTES;
use crate::ui::{modal_helpers, theme};

const TEACHER_WIDTH: f32 = 230.0;
const TYPE_WIDTH: f32 = 190.0;
const LOCATION_WIDTH: f32 = 220.0;
const LESSONS_WIDTH: f32 = 100.0;
const HOURS_WIDTH: f32 = 120.0;
const TOTAL_WIDTH: f32 = 250.0;
const TABLE_WIDTH: f32 =
    TEACHER_WIDTH + TYPE_WIDTH + LOCATION_WIDTH + LESSONS_WIDTH + HOURS_WIDTH + TOTAL_WIDTH;

pub fn view(app: &App) -> Element<'_, Message> {
    let query = app.report.applied;
    let report = auditorium_report(
        query.period,
        query.teacher_scope,
        &app.teachers,
        &app.slots,
        &app.slot_types,
        &app.locations,
    );

    let mut content = iced::widget::column![
        text("Отчеты")
            .size(24)
            .font(theme::bold())
            .color(theme::TEXT),
        iced::widget::column![
            text("Аудиторная нагрузка")
                .size(19)
                .font(theme::semibold())
                .color(theme::TEXT),
            text("Занятия из расписания за выбранный период.")
                .size(12)
                .color(theme::MUTED),
        ]
        .spacing(3),
        filter_panel(app),
        applied_summary(app),
    ]
    .spacing(14)
    .width(Fill);

    if app.teachers.is_empty() {
        content = content.push(empty_panel(
            "Пока нет преподавателей",
            "Добавьте преподавателей и назначьте их на занятия, чтобы увидеть аудиторную нагрузку.",
            Some(("Добавить преподавателя", Message::OpenNewTeacher)),
        ));
    } else if report.is_empty() {
        content = content.push(empty_panel(
            "За выбранный период занятий нет",
            "Измените период или выберите другого преподавателя. В отчет входят занятия с признаком «Учитывается в нагрузке».",
            None,
        ));
    } else {
        content = content.push(report_table(app, &report));
    }

    content = content.push(report_note());

    container(
        scrollable(content)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::default(),
            ))
            .width(Fill)
            .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .padding([16, 18])
    .style(|_theme| container::Style {
        background: Some(theme::BACKGROUND.into()),
        ..container::Style::default()
    })
    .into()
}

fn filter_panel(app: &App) -> Element<'_, Message> {
    let teacher = pick_list(
        app.report_teacher_choices(),
        Some(app.current_report_teacher_choice()),
        |choice| Message::SelectReportTeacher(choice.id),
    )
    .padding([7, 10])
    .text_size(13)
    .width(Fill);

    let from = text_input("ДД.ММ.ГГГГ", &app.report.from_date)
        .on_input(Message::ReportFromDate)
        .on_submit(Message::ApplyReportFilter)
        .padding([8, 10])
        .size(13)
        .width(Length::Fixed(150.0));
    let to = text_input("ДД.ММ.ГГГГ", &app.report.to_date)
        .on_input(Message::ReportToDate)
        .on_submit(Message::ApplyReportFilter)
        .padding([8, 10])
        .size(13)
        .width(Length::Fixed(150.0));

    let mut panel = iced::widget::column![
        field("Преподаватель", teacher.into()),
        row![
            field("С даты", from.into()),
            field("По дату", to.into()),
            space::horizontal(),
            button(text("Показать").size(12))
                .padding([9, 15])
                .style(theme::primary_button)
                .on_press(Message::ApplyReportFilter),
            button(text("Сбросить").size(12))
                .padding([9, 13])
                .style(theme::secondary_button)
                .on_press(Message::ResetReportFilter),
        ]
        .spacing(12)
        .align_y(Alignment::End)
        .width(Fill),
    ]
    .spacing(12)
    .width(Fill);

    if let Some(error) = &app.report.error {
        panel = panel.push(modal_helpers::error_box(error));
    }

    container(panel)
        .width(Fill)
        .padding(16)
        .style(theme::card)
        .into()
}

fn field<'a>(label: &'static str, control: Element<'a, Message>) -> Element<'a, Message> {
    iced::widget::column![
        text(label)
            .size(11)
            .font(theme::semibold())
            .color(theme::MUTED),
        control,
    ]
    .spacing(5)
    .into()
}

fn applied_summary(app: &App) -> Element<'static, Message> {
    let query = app.report.applied;
    let period = format!(
        "{} — {}",
        format_date_input(query.period.from()),
        format_date_input(query.period.to())
    );
    let teacher = match query.teacher_scope {
        TeacherScope::All => "Все преподаватели".to_string(),
        TeacherScope::Only(id) => app
            .teacher(id)
            .map(|teacher| teacher.display_name().to_string())
            .unwrap_or_else(|| "Все преподаватели".to_string()),
    };

    container(
        row![
            text("Применено")
                .size(11)
                .font(theme::semibold())
                .color(theme::MUTED),
            text(format!("{period} · {teacher}"))
                .size(12)
                .color(theme::TEXT),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .style(theme::muted_box)
    .into()
}

fn report_table(app: &App, report: &AuditoriumReport) -> Element<'static, Message> {
    let header = row![
        header_cell("Преподаватель", TEACHER_WIDTH, Alignment::Start),
        header_cell("Тип занятия", TYPE_WIDTH, Alignment::Start),
        header_cell("Место проведения", LOCATION_WIDTH, Alignment::Start),
        header_cell("Занятий", LESSONS_WIDTH, Alignment::End),
        header_cell("Акад. часов", HOURS_WIDTH, Alignment::End),
        header_cell("Всего по преподавателю", TOTAL_WIDTH, Alignment::End),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fixed(TABLE_WIDTH));

    let mut rows = iced::widget::column![]
        .spacing(0)
        .width(Length::Fixed(TABLE_WIDTH));
    rows = rows.push(styled_row(header.into(), table_header_style, TABLE_WIDTH));

    for (index, load) in report.teachers.iter().enumerate() {
        rows = rows.push(teacher_group(app, load, index));
    }

    let table = scrollable(rows)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        ))
        .width(Fill)
        .height(Length::Shrink);

    container(table).width(Fill).style(theme::card).into()
}

fn teacher_group(
    app: &App,
    load: &TeacherAuditoriumLoad,
    index: usize,
) -> Element<'static, Message> {
    let teacher_name = app
        .teacher(load.teacher_id)
        .map(|teacher| teacher.display_name().to_string())
        .unwrap_or_else(|| "Преподаватель не найден".to_string());
    let total = format!(
        "{} {} · {} акад. ч",
        load.total_lessons,
        lesson_word(load.total_lessons),
        format_academic_hours(load.total_minutes)
    );

    let group_header = row![
        text_cell(teacher_name, TEACHER_WIDTH, Alignment::Start, true),
        text_cell("—", TYPE_WIDTH, Alignment::Start, false),
        text_cell("—", LOCATION_WIDTH, Alignment::Start, false),
        text_cell("—", LESSONS_WIDTH, Alignment::End, false),
        text_cell("—", HOURS_WIDTH, Alignment::End, false),
        text_cell(total, TOTAL_WIDTH, Alignment::End, true),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fixed(TABLE_WIDTH));

    let mut group = iced::widget::column![]
        .spacing(0)
        .width(Length::Fixed(TABLE_WIDTH));
    group = group.push(styled_row(
        group_header.into(),
        if index.is_multiple_of(2) {
            group_header_style
        } else {
            group_header_alt_style
        },
        TABLE_WIDTH,
    ));

    for detail in &load.details {
        let type_name = app
            .slot_type(detail.slot_type_id)
            .map(|slot_type| slot_type.name.clone())
            .unwrap_or_else(|| "Неизвестный тип".to_string());
        let location = match detail.location_id {
            Some(id) => app
                .location(id)
                .map(|location| location.name.clone())
                .unwrap_or_else(|| "Неизвестное место".to_string()),
            None => "Место не указано".to_string(),
        };
        let detail_row = row![
            text_cell("", TEACHER_WIDTH, Alignment::Start, false),
            text_cell(type_name, TYPE_WIDTH, Alignment::Start, false),
            text_cell(location, LOCATION_WIDTH, Alignment::Start, false),
            text_cell(
                detail.lessons.to_string(),
                LESSONS_WIDTH,
                Alignment::End,
                false
            ),
            text_cell(
                format_academic_hours(detail.minutes),
                HOURS_WIDTH,
                Alignment::End,
                false
            ),
            text_cell("", TOTAL_WIDTH, Alignment::End, false),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fixed(TABLE_WIDTH));
        group = group.push(styled_row(detail_row.into(), detail_row_style, TABLE_WIDTH));
    }

    container(group).width(Length::Fixed(TABLE_WIDTH)).into()
}

fn header_cell(label: &'static str, width: f32, align: Alignment) -> Element<'static, Message> {
    cell(
        text(label)
            .size(11)
            .font(theme::semibold())
            .color(theme::MUTED)
            .into(),
        width,
        align,
    )
}

fn text_cell(
    value: impl Into<String>,
    width: f32,
    align: Alignment,
    emphasized: bool,
) -> Element<'static, Message> {
    let mut label = text(value.into()).size(12).color(theme::TEXT);
    if emphasized {
        label = label.font(theme::semibold());
    }
    cell(label.into(), width, align)
}

fn cell(
    content: Element<'static, Message>,
    width: f32,
    align: Alignment,
) -> Element<'static, Message> {
    container(content)
        .width(Length::Fixed(width))
        .padding([9, 12])
        .align_x(align)
        .into()
}

fn styled_row<'a>(
    content: Element<'a, Message>,
    style: fn(&Theme) -> container::Style,
    width: f32,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(width))
        .style(style)
        .into()
}

fn table_header_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme::SURFACE.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

fn group_header_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme::SURFACE_MUTED.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}

fn group_header_alt_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme::ACCENT_SOFT.into()),
        border: Border {
            color: theme::BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}

fn detail_row_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme::SURFACE.into()),
        ..container::Style::default()
    }
}

fn empty_panel(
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
        .padding(34)
        .center_x(Fill)
        .style(theme::card)
        .into()
}

fn report_note() -> Element<'static, Message> {
    container(
        text(
            "В расчет входят занятия, тип которых отмечен «Учитывается в нагрузке». Одно занятие полностью учитывается у каждого назначенного преподавателя независимо от числа групп. Один академический час равен 45 минутам. Отчет построен по текущему расписанию.",
        )
        .size(11)
        .color(theme::MUTED),
    )
    .width(Fill)
    .padding([2, 2])
    .into()
}

fn format_academic_hours(minutes: u64) -> String {
    let divisor = u64::from(ACADEMIC_HOUR_MINUTES);
    let hours = minutes / divisor;
    let remainder = minutes % divisor;
    let hundredths = (remainder * 100 + divisor / 2) / divisor;

    if hundredths == 0 {
        return hours.to_string();
    }
    if hundredths == 100 {
        return (hours + 1).to_string();
    }
    if hundredths.is_multiple_of(10) {
        return format!("{hours},{}", hundredths / 10);
    }
    format!("{hours},{hundredths:02}")
}

fn lesson_word(lessons: u64) -> &'static str {
    let remainder_100 = lessons % 100;
    let remainder_10 = lessons % 10;

    if (11..=14).contains(&remainder_100) {
        "занятий"
    } else {
        match remainder_10 {
            1 => "занятие",
            2..=4 => "занятия",
            _ => "занятий",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_academic_hours_without_losing_partial_hours() {
        assert_eq!(format_academic_hours(0), "0");
        assert_eq!(format_academic_hours(45), "1");
        assert_eq!(format_academic_hours(90), "2");
        assert_eq!(format_academic_hours(135), "3");
        assert_eq!(format_academic_hours(60), "1,33");
        assert_eq!(format_academic_hours(54), "1,2");
        assert_eq!(format_academic_hours(44), "0,98");
        assert_eq!(format_academic_hours(1), "0,02");
    }

    #[test]
    fn uses_correct_lesson_word() {
        assert_eq!(lesson_word(1), "занятие");
        assert_eq!(lesson_word(2), "занятия");
        assert_eq!(lesson_word(5), "занятий");
        assert_eq!(lesson_word(11), "занятий");
        assert_eq!(lesson_word(21), "занятие");
    }
}

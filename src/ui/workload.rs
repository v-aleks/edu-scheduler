use iced::widget::{button, container, progress_bar, row, scrollable, space, text};
use iced::{Alignment, Border, Element, Fill};

use crate::app::{App, Message};
use crate::domain::date::format_date_input;
use crate::domain::model::{Position, Teacher};
use crate::domain::workload::TeacherWorkload;
use crate::ui::{strings, theme};

pub fn view(app: &App) -> Element<'_, Message> {
    if app.teachers.is_empty() {
        return empty_state(
            strings::NO_TEACHERS,
            "Добавьте преподавателей и назначьте им должности, чтобы увидеть нагрузку.",
            Some((strings::ADD_TEACHER, Message::OpenNewTeacher)),
        );
    }

    let (plan, fact) = app.workload_totals();
    let weekend_days: u32 = app
        .teachers
        .iter()
        .map(|teacher| app.teacher_workload(teacher).weekend_lesson_days)
        .sum();
    let summary = row![
        metric("Преподавателей", app.teachers.len().to_string()),
        metric("Год", app.workload_year.to_string()),
        metric("План за год", format_duration_u32(plan)),
        metric("Факт за год", format_duration_u32(fact)),
        metric("Отклонение", signed_duration(plan, fact)),
        metric("Занятия в выходные, дней", weekend_days.to_string()),
    ]
    .spacing(10)
    .width(Fill);

    let mut content = iced::widget::column![summary].spacing(14).width(Fill);

    for position in &app.positions {
        let teachers: Vec<&Teacher> = app
            .teachers
            .iter()
            .filter(|teacher| teacher.position_id == Some(position.id))
            .collect();

        if teachers.is_empty() {
            continue;
        }

        content = content.push(group(app, Some(position), &teachers));
    }

    let without_position: Vec<&Teacher> = app
        .teachers
        .iter()
        .filter(|teacher| {
            teacher
                .position_id
                .and_then(|id| app.position(id))
                .is_none()
        })
        .collect();

    if !without_position.is_empty() {
        content = content.push(group(app, None, &without_position));
    }

    if app.positions.is_empty() {
        content = content.push(
            container(
                row![
                    text("Должности не заданы — планы преподавателей не рассчитываются.")
                        .size(12)
                        .color(theme::MUTED),
                    space::horizontal(),
                    button(text(strings::POSITIONS).size(12))
                        .padding([7, 11])
                        .style(theme::secondary_button)
                        .on_press(Message::ShowDictionaries(
                            crate::app::DictionaryTab::Positions
                        )),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(12)
            .width(Fill)
            .style(theme::muted_box),
        );
    }

    container(scrollable(content).height(Fill).width(Fill).direction(
        scrollable::Direction::Vertical(scrollable::Scrollbar::default()),
    ))
    .width(Fill)
    .height(Fill)
    .padding([16, 18])
    .style(|_theme| container::Style {
        background: Some(theme::BACKGROUND.into()),
        ..container::Style::default()
    })
    .into()
}

fn group<'a>(
    app: &'a App,
    position: Option<&'a Position>,
    teachers: &[&'a Teacher],
) -> Element<'a, Message> {
    let mut plan = 0_u32;
    let mut fact = 0_u32;

    for teacher in teachers {
        let workload = app.teacher_workload(teacher);
        plan = plan.saturating_add(workload.target_minutes.unwrap_or(0));
        fact = fact.saturating_add(workload.annual_minutes);
    }

    let title = position
        .map(|position| position.name.clone())
        .unwrap_or_else(|| "Без должности".to_string());
    let subtitle = position
        .map(|position| format!("{} ч/год · {} чел.", position.annual_hours, teachers.len()))
        .unwrap_or_else(|| "План не задан".to_string());

    let mut list = iced::widget::column![].spacing(8).width(Fill);

    for teacher in teachers {
        list = list.push(teacher_card(app, teacher));
    }

    iced::widget::column![
        container(
            row![
                iced::widget::column![
                    text(title)
                        .size(16)
                        .font(theme::semibold())
                        .color(theme::TEXT),
                    text(subtitle).size(11).color(theme::MUTED),
                ]
                .spacing(2)
                .width(Fill),
                text(format!(
                    "План: {} · Факт: {}",
                    format_duration_u32(plan),
                    format_duration_u32(fact)
                ))
                .size(11)
                .color(theme::MUTED),
            ]
            .align_y(Alignment::Center),
        )
        .padding([6, 4])
        .width(Fill),
        list,
    ]
    .spacing(6)
    .width(Fill)
    .into()
}

fn teacher_card<'a>(app: &'a App, teacher: &'a Teacher) -> Element<'a, Message> {
    let workload = app.teacher_workload(teacher);
    let color = theme::teacher_color(&teacher.color);
    let position_label = teacher
        .position_id
        .and_then(|id| app.positions.iter().find(|position| position.id == id))
        .map(|position| position.name.clone())
        .unwrap_or_else(|| "Должность не указана".to_string());

    let meta = format!(
        "{position_label} · {} · {} в неделю",
        crate::domain::validation::rate_label(teacher.rate_bp),
        format_duration_u32(workload.weekly_minutes)
    );

    let status = status(&workload);
    let planning = match workload.planning_end_date {
        Some(date) if workload.is_finished => {
            format!("Планирование завершено {}", format_date_input(date))
        }
        Some(date) => format!("Планирование до {}", format_date_input(date)),
        None => "Бессрочно".to_string(),
    };

    let plan_text = workload
        .target_minutes
        .map(format_duration_u32)
        .unwrap_or_else(|| "не задан".to_string());
    let delta = match workload.target_minutes {
        Some(target) => signed_duration(target, workload.annual_minutes),
        None => "—".to_string(),
    };
    let percent = workload
        .target_minutes
        .filter(|target| *target > 0)
        .map(|target| {
            format!(
                "{:.0}%",
                f64::from(workload.annual_minutes) / f64::from(target) * 100.0
            )
        })
        .unwrap_or_else(|| "—".to_string());

    let progress_value = workload
        .target_minutes
        .filter(|target| *target > 0)
        .map(|target| (workload.annual_minutes as f32 / target as f32).clamp(0.0, 1.0))
        .unwrap_or(0.0);

    let bar_color = match workload.target_minutes {
        Some(target) if workload.annual_minutes > target => theme::DANGER,
        Some(target) if workload.annual_minutes < target => theme::WARNING,
        Some(_) => theme::SUCCESS,
        None => theme::MUTED,
    };

    let mut content = iced::widget::column![
        row![
            container(text(""))
                .width(12)
                .height(12)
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
                    .size(15)
                    .font(theme::semibold())
                    .color(theme::TEXT),
                text(meta).size(11).color(theme::MUTED),
            ]
            .spacing(2)
            .width(Fill),
            status_chip(status),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill),
        progress_bar(0.0..=1.0, progress_value)
            .girth(8)
            .style(theme::progress_bar_color(bar_color)),
        row![
            metric("План", plan_text),
            metric("Факт", format_duration_u32(workload.annual_minutes)),
            metric("Отклонение", delta),
            metric("Выполнение", percent),
            metric("Занятий", workload.annual_lessons.to_string()),
            metric(
                "Занятия в выходные, дней",
                workload.weekend_lesson_days.to_string()
            ),
        ]
        .spacing(10)
        .width(Fill),
        text(planning).size(11).color(theme::MUTED),
    ]
    .spacing(10)
    .width(Fill);

    if workload.target_minutes.is_none() {
        content = content.push(
            button(text("Указать должность").size(12))
                .padding([7, 11])
                .style(theme::secondary_button)
                .on_press(Message::EditTeacher(teacher.id)),
        );
    }

    container(content)
        .width(Fill)
        .padding(14)
        .style(theme::card)
        .into()
}

fn status(workload: &TeacherWorkload) -> String {
    match workload.target_minutes {
        None => "Нет плана".to_string(),
        Some(target) if workload.annual_minutes > target => "Выше плана".to_string(),
        Some(target) if workload.annual_minutes < target => "Ниже плана".to_string(),
        Some(_) => "В норме".to_string(),
    }
}

fn status_chip(status: String) -> Element<'static, Message> {
    let (background, color) = match status.as_str() {
        "Выше плана" => (theme::DANGER_SOFT, theme::DANGER),
        "Ниже плана" => (theme::WARNING_SOFT, theme::WARNING),
        "В норме" => (theme::SUCCESS_SOFT, theme::SUCCESS),
        _ => (theme::SURFACE_MUTED, theme::MUTED),
    };

    container(text(status).size(11).color(color))
        .padding([4, 8])
        .style(move |_theme| container::Style {
            background: Some(background.into()),
            border: Border {
                color: background,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn metric(label: &'static str, value: String) -> Element<'static, Message> {
    container(
        iced::widget::column![
            text(label).size(10).color(theme::MUTED),
            text(value)
                .size(14)
                .font(theme::semibold())
                .color(theme::TEXT),
        ]
        .spacing(2),
    )
    .padding([6, 10])
    .style(theme::muted_box)
    .into()
}

fn format_duration_u32(minutes: u32) -> String {
    let hours = minutes / 60;
    let rest = minutes % 60;

    match (hours, rest) {
        (0, minutes) => format!("{minutes} мин"),
        (hours, 0) => format!("{hours} ч"),
        (hours, minutes) => format!("{hours} ч {minutes} мин"),
    }
}

fn signed_duration(plan: u32, fact: u32) -> String {
    let difference = i64::from(fact) - i64::from(plan);
    let sign = if difference > 0 {
        "+"
    } else if difference < 0 {
        "-"
    } else {
        ""
    };
    format!(
        "{sign}{}",
        format_duration_u32(u32::try_from(difference.unsigned_abs()).unwrap_or(u32::MAX))
    )
}

fn empty_state(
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
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .padding(40)
        .into()
}

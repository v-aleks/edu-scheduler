use iced::widget::{button, container, pick_list, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use crate::app::ImportFormMessage as FormMessage;
use crate::app::{App, ImportEditor, Message};
use crate::ui::modal_helpers::{error_box, header, section};
use crate::ui::theme;

pub fn view<'a>(_app: &'a App, editor: &'a ImportEditor) -> Element<'a, Message> {
    let path = text_input("Путь к книге .xlsx или .xls", &editor.path)
        .on_input(|value| Message::ImportForm(FormMessage::Path(value)))
        .padding([8, 10])
        .size(13);
    let choose = button(text("Выбрать…").size(12))
        .padding([8, 12])
        .style(theme::secondary_button)
        .on_press(Message::ImportForm(FormMessage::ChooseFile));
    let load = button(text("Прочитать").size(12))
        .padding([8, 12])
        .style(theme::secondary_button)
        .on_press(Message::ImportForm(FormMessage::LoadFile));

    let sheet: Element<'_, Message> = if editor.sheet_names.is_empty() {
        text("Сначала выберите книгу и прочитайте список листов.")
            .size(11)
            .color(theme::MUTED)
            .into()
    } else {
        pick_list(editor.sheet_names.clone(), editor.sheet.clone(), |sheet| {
            Message::ImportForm(FormMessage::Sheet(sheet))
        })
        .padding([7, 10])
        .text_size(13)
        .width(Fill)
        .into()
    };

    let department = text_input("Например, 15", &editor.department)
        .on_input(|value| Message::ImportForm(FormMessage::Department(value)))
        .padding([8, 10])
        .size(13);

    let mut content = iced::widget::column![
        section("Книга Excel", row![path, choose, load].spacing(8).into()),
        section("Лист книги", sheet),
        section("Номер кафедры", department.into()),
        text("Импортируются только строки, где этот номер точно входит в список номеров в колонке «Кафедра». Это не поиск по подстроке.")
            .size(11)
            .color(theme::MUTED),
    ]
    .spacing(12)
    .width(Fill);

    if let Some(parsed) = &editor.parsed
        && let Some(report) = &editor.report
    {
        let (heading, accepted_label) = if editor.imported {
            ("Импорт выполнен", "Добавлено занятий")
        } else {
            ("Проверка без записи в БД", "Будет добавлено занятий")
        };
        let skipped = parsed.skipped.len() + report.skipped.len();
        let summary = [
            format!("{heading}."),
            format!(
                "Найдено строк с выбранной кафедрой: {}.",
                parsed.matched_rows
            ),
            format!("{accepted_label}: {}.", report.accepted_rows),
            format!("Уже было в расписании: {}.", report.existing_rows),
            format!("Пропущено строк: {skipped}."),
        ];
        let mut details = iced::widget::column![].spacing(5).width(Fill);
        for line in summary {
            details = details.push(text(line).size(12).color(theme::TEXT));
        }

        let created = &report.created;
        let created_groups = [
            ("Предметы", &created.subjects),
            ("Типы занятий", &created.slot_types),
            ("Потоки", &created.streams),
            ("Группы", &created.groups),
        ];
        let prefix = if editor.imported {
            "Создано"
        } else {
            "Будет создано"
        };
        let mut has_created = false;
        for (label, names) in created_groups {
            if !names.is_empty() {
                has_created = true;
                details = details.push(
                    text(format!("{prefix} — {label}: {}", names.join(", ")))
                        .size(11)
                        .color(theme::MUTED),
                );
            }
        }
        if !has_created {
            details = details.push(
                text("Новые справочные записи не требуются.")
                    .size(11)
                    .color(theme::MUTED),
            );
        }
        for warning in &report.warnings {
            details = details.push(text(warning.to_string()).size(11).color(theme::WARNING));
        }
        for issue in parsed.skipped.iter().chain(report.skipped.iter()) {
            details = details.push(text(issue.to_string()).size(11).color(theme::DANGER));
        }

        content = content.push(
            container(scrollable(details).height(220))
                .padding(10)
                .width(Fill)
                .style(theme::muted_box),
        );
    }

    if let Some(error) = &editor.error {
        content = content.push(error_box(error));
    }

    let cancel = button(text("Отмена").size(12))
        .padding([9, 14])
        .style(theme::secondary_button)
        .on_press(Message::ImportForm(FormMessage::Cancel));
    let check = button(text("Проверить").size(12))
        .padding([9, 14])
        .style(theme::secondary_button)
        .on_press(Message::ImportForm(FormMessage::Check));
    let import: Element<'_, Message> = if editor.report.is_some() && !editor.imported {
        button(text("Импортировать").size(12))
            .padding([9, 16])
            .style(theme::primary_button)
            .on_press(Message::ImportForm(FormMessage::Import))
            .into()
    } else {
        text("Проверьте файл перед импортом")
            .size(11)
            .color(theme::MUTED)
            .into()
    };

    let footer = row![
        text("Импорт не изменяет существующие занятия.")
            .size(10)
            .color(theme::MUTED),
        space::horizontal(),
        cancel,
        check,
        import,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    container(
        iced::widget::column![header("Импорт расписания из XLS/XLSX"), content, footer]
            .spacing(14)
            .width(Fill),
    )
    .width(Length::Fixed(820.0))
    .padding(22)
    .style(theme::modal)
    .into()
}

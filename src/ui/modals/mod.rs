//! Модальные окна.

mod confirm;
mod day_panel;
mod export_editor;
mod group_editor;
mod import_editor;
mod location_editor;
mod position_editor;
mod slot_editor;
mod slot_type_editor;
mod stream_editor;
mod subject_editor;
mod teacher_editor;

use iced::widget::{center, container, mouse_area, opaque, stack};
use iced::{Color, Element};

use crate::app::{App, Message, Modal};

pub fn view<'a>(app: &'a App, modal: &'a Modal) -> Element<'a, Message> {
    match modal {
        Modal::Slot(editor) => slot_editor::view(app, editor),
        Modal::Day(panel) => day_panel::view(app, panel),
        Modal::Teacher(editor) => teacher_editor::view(app, editor),
        Modal::Subject(editor) => subject_editor::view(editor),
        Modal::Position(editor) => position_editor::view(editor),
        Modal::SlotType(editor) => slot_type_editor::view(editor),
        Modal::Group(editor) => group_editor::view(app, editor),
        Modal::Stream(editor) => stream_editor::view(editor),
        Modal::Location(editor) => location_editor::view(editor),
        Modal::Export(editor) => export_editor::view(editor),
        Modal::Import(editor) => import_editor::view(app, editor),
        Modal::ConfirmDeleteTeacher(confirm) => confirm::view(confirm),
        Modal::ConfirmDeleteSubject(confirm) => confirm::subject_view(confirm),
        Modal::ConfirmDeletePosition(confirm) => confirm::position_view(confirm),
        Modal::ConfirmDeleteAllSlots(confirm) => confirm::delete_all_slots_view(confirm),
    }
}

pub fn overlay<'a>(
    base: Element<'a, Message>,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    stack![
        base,
        opaque(
            mouse_area(center(opaque(content)).style(|_theme| {
                container::Style {
                    background: Some(
                        Color {
                            a: 0.45,
                            ..Color::BLACK
                        }
                        .into(),
                    ),
                    ..container::Style::default()
                }
            }))
            .on_press(Message::CloseModal)
        )
    ]
    .into()
}

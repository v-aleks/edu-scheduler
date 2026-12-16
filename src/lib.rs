//! Offline-first планировщик расписания преподавателей.

pub mod app;
pub mod db;
pub mod domain;
pub mod export;
pub mod ui;

pub use domain::model::{Position, Slot, SlotType, Teacher, Weekday};

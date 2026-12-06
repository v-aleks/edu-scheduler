//! Локальное хранилище на SQLite.

mod migrations;
mod repo;
mod seed;

pub use repo::{Database, DbError};
pub use seed::{SeedReport, seed_demo};

//! Application helpers for ilek: SQLite access, migrations, and sessions.
//!
//! Experimental and unpublished; the API is still changing.
//!
//! # Features
//!
//! - `sqlite`: a cloneable `db::Db`, connection setup, and application migrations.
//! - `sessions`: re-exports `tower-sessions`. With `sqlite`, also exposes
//!   `sessions::SqliteStore` on the same DB handle.
//!
//! Both features are enabled by default. Use `default-features = false` to
//! select them independently.
//!
//! The opt-in `testing` feature adds `db::reset` when `sqlite` is enabled.
//! It doesn't change database startup or start background tasks.

#[cfg(feature = "sqlite")]
mod sqlite;

/// Session middleware and store types, available with `sessions`.
///
/// `SqliteStore` also requires `sqlite`; it shares your application DB.
#[cfg(feature = "sessions")]
pub mod sessions {
    use super::*;

    pub use tower_sessions::*;

    #[cfg(feature = "sqlite")]
    pub use sqlite::sessions::SqliteStore;
}

/// Async SQLite access, connection setup, and migration helpers.
///
/// These exports require `sqlite`. Start with `Db::new` for connection setup.
pub mod db {
    use super::*;

    #[cfg(feature = "sqlite")]
    pub use rusqlite::{self, OptionalExtension, Row, ToSql, types};

    #[cfg(all(feature = "sqlite", feature = "testing"))]
    pub use sqlite::reset;

    #[cfg(feature = "sqlite")]
    pub use sqlite::{
        Connection, Db, Error, M, Migrations, apply_default_pragmas, attach_default_functions,
        migrate,
    };
}

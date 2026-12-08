#[cfg(feature = "sqlite")]
mod sqlite;

pub mod db {
    use super::*;

    #[cfg(feature = "sqlite")]
    pub use rusqlite::{self, OptionalExtension, Row, ToSql, types};

    #[cfg(feature = "sqlite")]
    pub use sqlite::{
        Connection, Db, Error, M, Migrations, apply_default_pragmas, attach_default_functions,
        migrate,
    };
}

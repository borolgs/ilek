use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
};

pub use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
pub use rusqlite_migration::{M, Migrations};
use tokio::sync::oneshot;

type Call = Box<dyn FnOnce(&mut Connection) + Send>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("{0}")]
    ConnectionThread(String),
}

#[derive(Debug, Clone)]
pub struct Db {
    tx: mpsc::Sender<Call>,
}

impl Db {
    /// Initializes an open connection, then moves it to a dedicated thread.
    ///
    /// `init` runs synchronously on the calling thread, before any calls can
    /// reach the connection. Use this during application startup.
    ///
    /// `open_*` convenience constructors are planned. For now, open the
    /// connection yourself and configure it in `init`:
    ///
    /// ```
    /// use ilek_kit::db::{self, Connection, Db, M, Migrations};
    ///
    /// let migrations = Migrations::new(vec![M::up(
    ///     "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
    /// )]);
    ///
    /// let db = Db::new(Connection::open_in_memory()?, |mut conn| {
    ///     db::apply_default_pragmas(&conn)?;
    ///     db::attach_default_functions(&conn)?;
    ///     db::migrate(&mut conn, &migrations)?;
    ///     Ok(conn)
    /// })?;
    /// # Ok::<(), db::Error>(())
    /// ```
    ///
    /// Use [`Connection::open`] instead for a file-backed database.
    pub fn new<F>(conn: Connection, init: F) -> Result<Self, Error>
    where
        F: FnOnce(Connection) -> Result<Connection, Error>,
    {
        let conn = init(conn)?;
        Ok(Self::spawn(conn))
    }

    fn spawn(mut conn: Connection) -> Self {
        let (tx, rx) = mpsc::channel::<Call>();

        thread::spawn(move || {
            while let Ok(call) = rx.recv() {
                if catch_unwind(AssertUnwindSafe(|| call(&mut conn))).is_err()
                    && !conn.is_autocommit()
                {
                    let _ = conn.execute_batch("ROLLBACK");
                }
            }
        });

        Self { tx }
    }

    /// Run `f` on the connection thread and wait for its result.
    pub async fn call<F, R>(&self, f: F) -> Result<R, Error>
    where
        F: FnOnce(&mut Connection) -> Result<R, Error> + Send + 'static,
        R: Send + 'static,
    {
        let (tx, rx) = oneshot::channel();

        self.tx
            .send(Box::new(move |conn| {
                let _ = tx.send(f(conn));
            }))
            .map_err(|_| Error::ConnectionThread("db connection thread has stopped".into()))?;

        rx.await.map_err(|_| {
            Error::ConnectionThread("db call panicked on the connection thread".into())
        })?
    }
}

/// Applies pending migrations up to the latest version in `migrations`.
pub fn migrate(conn: &mut Connection, migrations: &Migrations) -> Result<(), Error> {
    migrations.to_latest(conn)?;
    Ok(())
}

/// Applies the default SQLite pragmas.
pub fn apply_default_pragmas(conn: &Connection) -> Result<(), rusqlite::Error> {
    // https://phiresky.github.io/blog/2020/sqlite-performance-tuning/
    honker_core::apply_default_pragmas(conn)?;
    conn.pragma_update(None, "mmap_size", "30000000000")?;

    Ok(())
}

/// Registers Honker's SQL functions and `unicode_lower(text)`.
pub fn attach_default_functions(conn: &Connection) -> Result<(), rusqlite::Error> {
    honker_core::attach_honker_functions(conn)?;

    conn.create_scalar_function(
        "unicode_lower",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            Ok(ctx
                .get::<Option<String>>(0)?
                .map(|text| text.to_lowercase()))
        },
    )?;

    Ok(())
}

use std::{
    ops::ControlFlow,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
};

pub use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
pub use rusqlite_migration::{M, Migrations};
use tokio::sync::oneshot;

#[cfg(test)]
mod tests;

type Call = Box<dyn FnOnce(&mut Connection) -> ControlFlow<()> + Send>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("the sqlite connection thread has stopped")]
    Closed,
    #[error("the sqlite call panicked")]
    Panicked,
    #[error("the sqlite call left a transaction open")]
    TransactionLeftOpen,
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
                if call(&mut conn).is_break() {
                    break;
                }
            }
        });

        Self { tx }
    }

    /// Runs `f` on the DB thread without an implicit transaction.
    ///
    /// Rolls back left-open transactions before replying, turning `Ok` into
    /// [`Error::TransactionLeftOpen`]. Failed cleanup stops the executor.
    /// Dropping the future doesn't cancel submitted work.
    /// Use [`Self::call_as`] to return your own error type from `f`.
    pub async fn call<F, R>(&self, f: F) -> Result<R, Error>
    where
        F: FnOnce(&mut Connection) -> Result<R, Error> + Send + 'static,
        R: Send + 'static,
    {
        self.call_as(f).await
    }

    /// Like [`Self::call`], with application errors that implement `From<Error>`.
    ///
    /// ```
    /// use ilek_kit::db;
    ///
    /// #[derive(derive_more::From)]
    /// enum AppError {
    ///     NameTaken,
    ///     #[from(db::Error, db::rusqlite::Error)]
    ///     Db(db::Error),
    /// }
    ///
    /// # #[tokio::main(flavor = "current_thread")]
    /// # async fn main() {
    /// # let db = db::Db::new(db::Connection::open_in_memory().unwrap(), Ok).unwrap();
    /// let result: Result<(), AppError> =
    ///     db.call_as(|_| Err(AppError::NameTaken)).await;
    /// assert!(matches!(result, Err(AppError::NameTaken)));
    /// # }
    /// ```
    pub async fn call_as<F, R, E>(&self, f: F) -> Result<R, E>
    where
        F: FnOnce(&mut Connection) -> Result<R, E> + Send + 'static,
        R: Send + 'static,
        E: From<Error> + Send + 'static,
    {
        let (tx, rx) = oneshot::channel();

        self.tx
            .send(Box::new(move |conn| {
                let result = catch_unwind(AssertUnwindSafe(|| f(conn)))
                    .unwrap_or_else(|_| Err(Error::Panicked.into()));

                let mut next = ControlFlow::Continue(());

                let result = if conn.is_autocommit() {
                    result
                } else {
                    match conn.execute_batch("ROLLBACK") {
                        Ok(()) if conn.is_autocommit() => {
                            result.and_then(|_| Err(Error::TransactionLeftOpen.into()))
                        }
                        Ok(()) => {
                            next = ControlFlow::Break(());
                            Err(Error::TransactionLeftOpen.into())
                        }
                        Err(error) => {
                            next = ControlFlow::Break(());
                            Err(Error::Sqlite(error).into())
                        }
                    }
                };

                let _ = tx.send(result);
                next
            }))
            .map_err(|_| Error::Closed)?;

        rx.await.map_err(|_| Error::Closed)?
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

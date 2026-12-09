use super::db::{self, Connection, Db};
use async_trait::async_trait;
use rusqlite::{OptionalExtension, params};
use time::OffsetDateTime;
use tower_sessions_core::{
    ExpiredDeletion, SessionStore,
    session::{Id, Record},
    session_store,
};

pub(super) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS tower_sessions (
        id TEXT PRIMARY KEY NOT NULL,
        data BLOB NOT NULL,
        expiry_date INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS tower_sessions_expiry_date_idx
        ON tower_sessions (expiry_date);
";

/// A `tower-sessions` store using a clone of your application's [`Db`].
///
/// Requires both `sqlite` and `sessions`. Call [`migrate`](crate::db::migrate)
/// during DB initialization to create the session table and expiry index.
///
/// Given an initialized `db` and a signing `key` loaded from your configuration:
///
/// ```
/// use ilek_kit::sessions::{SessionManagerLayer, SqliteStore};
/// # fn example(db: ilek_kit::db::Db, key: ilek_kit::sessions::cookie::Key) {
/// let sessions = SessionManagerLayer::new(SqliteStore::new(db.clone()))
///     .with_signed(key);
/// # }
/// ```
///
/// Keep the signing key stable across restarts to preserve signed cookies.
/// Configure cookie settings and expiry through `SessionManagerLayer`.
/// Session saves are separate DB calls, not part of your handler's transaction.
///
/// Expired records aren't returned by `load`, but rows remain until cleanup.
/// No maintenance task starts automatically; call [`ExpiredDeletion::delete_expired`]
/// from your own maintenance task.
#[derive(Debug, Clone)]
pub struct SqliteStore {
    db: Db,
}

impl SqliteStore {
    /// Uses an initialized DB handle without opening a connection or migrating.
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)]
    Db(#[from] db::Error),
    #[error(transparent)]
    Encode(#[from] rmp_serde::encode::Error),
    #[error(transparent)]
    Decode(#[from] rmp_serde::decode::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Db(error.into())
    }
}

impl From<Error> for session_store::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Db(error) => Self::Backend(error.to_string()),
            Error::Encode(error) => Self::Encode(error.to_string()),
            Error::Decode(error) => Self::Decode(error.to_string()),
        }
    }
}

fn save_record(conn: &Connection, record: &Record, data: &[u8]) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO tower_sessions (id, data, expiry_date) VALUES (?1, ?2, ?3)
         ON CONFLICT(id) DO UPDATE SET
             data = excluded.data,
             expiry_date = excluded.expiry_date",
        params![
            record.id.to_string(),
            data,
            record.expiry_date.unix_timestamp()
        ],
    )?;
    Ok(())
}

#[async_trait]
impl SessionStore for SqliteStore {
    async fn create(&self, record: &mut Record) -> session_store::Result<()> {
        let mut candidate = record.clone();
        let id = self
            .db
            .call_as(move |conn| {
                let tx = conn.transaction()?;

                while tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM tower_sessions WHERE id = ?1)",
                    [candidate.id.to_string()],
                    |row| row.get::<_, bool>(0),
                )? {
                    candidate.id = Id::default();
                }

                let data = rmp_serde::to_vec(&candidate)?;
                save_record(&tx, &candidate, &data)?;
                tx.commit()?;

                Ok::<_, Error>(candidate.id)
            })
            .await?;

        record.id = id;
        Ok(())
    }

    async fn save(&self, record: &Record) -> session_store::Result<()> {
        let record = record.clone();
        let data = rmp_serde::to_vec(&record).map_err(Error::from)?;

        self.db
            .call(move |conn| {
                save_record(conn, &record, &data)?;
                Ok(())
            })
            .await
            .map_err(Error::from)?;

        Ok(())
    }

    async fn load(&self, session_id: &Id) -> session_store::Result<Option<Record>> {
        let session_id = session_id.to_string();
        let data = self
            .db
            .call(move |conn| {
                Ok(conn
                    .query_row(
                        "SELECT data FROM tower_sessions WHERE id = ?1 AND expiry_date > ?2",
                        params![session_id, OffsetDateTime::now_utc().unix_timestamp()],
                        |row| row.get::<_, Vec<u8>>(0),
                    )
                    .optional()?)
            })
            .await
            .map_err(Error::from)?;

        match data {
            Some(data) => Ok(Some(rmp_serde::from_slice(&data).map_err(Error::from)?)),
            None => Ok(None),
        }
    }

    async fn delete(&self, session_id: &Id) -> session_store::Result<()> {
        let session_id = session_id.to_string();

        self.db
            .call(move |conn| {
                conn.execute("DELETE FROM tower_sessions WHERE id = ?1", [session_id])?;
                Ok(())
            })
            .await
            .map_err(Error::from)?;

        Ok(())
    }
}

#[async_trait]
impl ExpiredDeletion for SqliteStore {
    async fn delete_expired(&self) -> session_store::Result<()> {
        self.db
            .call(|conn| {
                conn.execute(
                    "DELETE FROM tower_sessions WHERE expiry_date < ?1",
                    [OffsetDateTime::now_utc().unix_timestamp()],
                )?;
                Ok(())
            })
            .await
            .map_err(Error::from)?;

        Ok(())
    }
}

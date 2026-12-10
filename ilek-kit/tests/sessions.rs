#![cfg(all(feature = "sqlite", feature = "sessions"))]

use ilek_kit::{
    db::{self, Connection, Db},
    sessions::{
        ExpiredDeletion, SessionStore, SqliteStore,
        session::{Id, Record},
    },
};
use time::{Duration, OffsetDateTime};

fn create_store(conn: Connection) -> (Db, SqliteStore) {
    let db = Db::new(conn, |mut conn| {
        let migrations =
            db::Migrations::new(vec![db::M::up("CREATE TABLE app (id INTEGER PRIMARY KEY)")]);
        db::migrate(&mut conn, &migrations)?;
        Ok(conn)
    })
    .unwrap();
    let store = SqliteStore::new(db.clone());
    (db, store)
}

fn record() -> Record {
    Record {
        id: Id::default(),
        data: [("user_id".to_owned(), 42.into())].into(),
        expiry_date: OffsetDateTime::now_utc() + Duration::days(1),
    }
}

#[tokio::test]
async fn create_save_load_and_delete() {
    let (_, store) = create_store(Connection::open_in_memory().unwrap());
    let mut record = record();

    assert_eq!(store.load(&record.id).await.unwrap(), None);
    store.create(&mut record).await.unwrap();
    assert_eq!(store.load(&record.id).await.unwrap(), Some(record.clone()));

    record.data.insert("user_id".into(), 43.into());
    record.expiry_date += Duration::days(1);
    store.save(&record).await.unwrap();
    assert_eq!(store.load(&record.id).await.unwrap(), Some(record.clone()));

    store.delete(&record.id).await.unwrap();
    assert_eq!(store.load(&record.id).await.unwrap(), None);
}

#[tokio::test]
async fn id_collision_keeps_both_records() {
    let (_, store) = create_store(Connection::open_in_memory().unwrap());
    let mut first = record();
    store.create(&mut first).await.unwrap();

    let mut second = first.clone();
    second.data.insert("user_id".into(), 43.into());
    store.create(&mut second).await.unwrap();

    assert_ne!(first.id, second.id);
    assert_eq!(store.load(&first.id).await.unwrap(), Some(first));
    assert_eq!(store.load(&second.id).await.unwrap(), Some(second));
}

#[tokio::test]
async fn expired_records_are_hidden_and_deleted() {
    let (db, store) = create_store(Connection::open_in_memory().unwrap());
    let live = record();
    let mut expired = record();
    expired.expiry_date = OffsetDateTime::now_utc() - Duration::days(1);
    store.save(&live).await.unwrap();
    store.save(&expired).await.unwrap();

    assert_eq!(store.load(&expired.id).await.unwrap(), None);
    store.delete_expired().await.unwrap();

    // Loading alone can't distinguish a deleted row from a hidden expired row.
    let count: i64 = db
        .call(|conn| {
            Ok(conn.query_row("SELECT count(*) FROM tower_sessions", [], |row| row.get(0))?)
        })
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(store.load(&live.id).await.unwrap(), Some(live));
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn reset_clears_sessions_and_keeps_the_existing_store_usable() {
    let (db, store) = create_store(Connection::open_in_memory().unwrap());
    let mut previous = record();
    store.create(&mut previous).await.unwrap();

    db.call(|conn| {
        conn.execute_batch("CREATE TEMP TABLE pragma_table_list (name, type, schema)")?;
        let migrations = db::Migrations::new(vec![db::M::up(
            "CREATE TABLE IF NOT EXISTS app (id INTEGER PRIMARY KEY)",
        )]);
        db::reset(conn, &migrations)?;
        let index_exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema
             WHERE type = 'index' AND name = 'tower_sessions_expiry_date_idx')",
            [],
            |row| row.get(0),
        )?;
        assert!(index_exists);
        Ok(())
    })
    .await
    .unwrap();

    assert_eq!(store.load(&previous.id).await.unwrap(), None);
    let mut next = record();
    store.create(&mut next).await.unwrap();
    assert_eq!(store.load(&next.id).await.unwrap(), Some(next));
}

#[tokio::test]
async fn loads_an_upstream_row_after_migration() {
    let conn = Connection::open_in_memory().unwrap();

    // Written by tower-sessions-rusqlite-store 0.15.0 with rmp-serde 1.3.1.
    // Keep these bytes fixed so encoder changes can't hide a compatibility break.
    conn.execute_batch(
        "CREATE TABLE tower_sessions (
            id TEXT PRIMARY KEY NOT NULL,
            data BLOB NOT NULL,
            expiry_date INTEGER NOT NULL
        );
        INSERT INTO tower_sessions VALUES (
            'KgAAAAAAAAAAAAAAAAAAAA',
            X'93C4100000000000000000000000000000002A81A7757365725F69642A99CD08340100000000000000',
            4102444800
        );",
    )
    .unwrap();

    let (_, store) = create_store(conn);
    let expected = Record {
        id: Id(42),
        data: [("user_id".to_owned(), 42.into())].into(),
        expiry_date: OffsetDateTime::from_unix_timestamp(4_102_444_800).unwrap(),
    };
    assert_eq!(store.load(&expected.id).await.unwrap(), Some(expected));
}

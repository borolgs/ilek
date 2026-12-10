#![cfg(all(feature = "sqlite", feature = "testing"))]

use ilek_kit::db::{
    self, Connection, Error, M, Migrations,
    rusqlite::{
        self,
        hooks::{AuthAction, AuthContext, Authorization},
    },
};

#[test]
fn reset_rebuilds_schema_and_migration_seeds() -> Result<(), Error> {
    let mut conn = migrated_connection()?;
    conn.execute_batch(
        r#"INSERT INTO notes VALUES (2, 'extra');
           CREATE TABLE "odd"";name" (id INTEGER);
           CREATE VIEW "odd"";view" AS SELECT * FROM "odd"";name";
           CREATE TABLE sqliteXextra (id INTEGER);"#,
    )?;

    db::reset(&mut conn, &migrations())?;

    let fresh = migrated_connection()?;
    assert_eq!(schema(&conn)?, schema(&fresh)?);
    assert_eq!(version(&conn)?, 2);
    assert!(foreign_keys(&conn)?);
    let rows = conn
        .prepare("SELECT id, body FROM notes_v")?
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    assert_eq!(rows, [(1, "seed".to_owned())]);

    conn.execute("DELETE FROM notes", [])?;
    db::reset(&mut conn, &migrations())?;
    let body: String = conn.query_row("SELECT body FROM notes", [], |row| row.get(0))?;
    assert_eq!(body, "seed");
    Ok(())
}

#[test]
fn reset_preserves_disabled_foreign_keys() -> Result<(), Error> {
    let mut conn = migrated_connection()?;
    conn.pragma_update(None, "foreign_keys", false)?;

    db::reset(&mut conn, &migrations())?;

    assert!(!foreign_keys(&conn)?);
    Ok(())
}

#[test]
fn reset_rebuilds_virtual_tables_without_dropping_shadow_tables_separately() -> Result<(), Error> {
    let mut conn = Connection::open_in_memory()?;
    let migrations = Migrations::new(vec![M::up(
        "CREATE VIRTUAL TABLE search USING fts5(body);
         INSERT INTO search (body) VALUES ('seed');",
    )]);
    db::migrate(&mut conn, &migrations)?;
    conn.execute("INSERT INTO search (body) VALUES ('extra')", [])?;

    db::reset(&mut conn, &migrations)?;

    let count: i64 = conn.query_row("SELECT count(*) FROM search", [], |row| row.get(0))?;
    assert_eq!(count, 1);
    let body: String = conn.query_row(
        "SELECT body FROM search WHERE search MATCH 'seed'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(body, "seed");
    Ok(())
}

#[test]
fn main_tables_cannot_shadow_schema_discovery() -> Result<(), Error> {
    assert_unshadowable_discovery("main")
}

#[test]
fn temporary_tables_cannot_shadow_schema_discovery() -> Result<(), Error> {
    assert_unshadowable_discovery("temp")
}

#[test]
fn attached_tables_cannot_shadow_schema_discovery() -> Result<(), Error> {
    assert_unshadowable_discovery("other")
}

#[test]
fn reset_rejects_an_open_transaction_without_changing_it() -> Result<(), Error> {
    let mut conn = migrated_connection()?;
    let before = schema(&conn)?;
    conn.execute_batch("BEGIN; INSERT INTO notes VALUES (2, 'pending')")?;

    assert!(matches!(
        db::reset(&mut conn, &migrations()),
        Err(Error::ResetInTransaction)
    ));

    assert!(!conn.is_autocommit());
    assert!(foreign_keys(&conn)?);
    assert_eq!(schema(&conn)?, before);
    assert_eq!(version(&conn)?, 2);
    let count: i64 = conn.query_row("SELECT count(*) FROM notes", [], |row| row.get(0))?;
    assert_eq!(count, 2);
    conn.execute_batch("ROLLBACK")?;
    Ok(())
}

#[test]
fn a_drop_error_restores_foreign_keys_and_rolls_back_schema_changes() -> Result<(), Error> {
    let mut conn = migrated_connection()?;
    let before = schema(&conn)?;
    conn.authorizer(Some(|context: AuthContext<'_>| {
        if matches!(context.action, AuthAction::DropTable { .. }) {
            Authorization::Deny
        } else {
            Authorization::Allow
        }
    }))?;

    let result = db::reset(&mut conn, &migrations());

    assert!(matches!(result, Err(Error::Sqlite(_))));
    assert!(foreign_keys(&conn)?);
    assert!(conn.is_autocommit());
    assert_eq!(schema(&conn)?, before);
    assert_eq!(version(&conn)?, 2);
    conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
    db::reset(&mut conn, &migrations())?;
    Ok(())
}

#[test]
fn a_migration_error_keeps_foreign_keys_enabled_and_can_be_retried() -> Result<(), Error> {
    let mut conn = migrated_connection()?;
    let invalid = Migrations::new(vec![M::up(
        "CREATE TABLE parent (id INTEGER PRIMARY KEY);
         CREATE TABLE child (parent_id INTEGER REFERENCES parent(id));
         INSERT INTO child VALUES (99);",
    )]);

    let result = db::reset(&mut conn, &invalid);

    assert!(matches!(result, Err(Error::Migration(_))));
    assert!(foreign_keys(&conn)?);
    assert!(conn.is_autocommit());
    assert_eq!(version(&conn)?, 0);
    db::reset(&mut conn, &migrations())?;
    assert_eq!(schema(&conn)?, schema(&migrated_connection()?)?);
    Ok(())
}

fn assert_unshadowable_discovery(schema: &str) -> Result<(), Error> {
    let mut conn = Connection::open_in_memory()?;
    let migrations = Migrations::new(vec![M::up(
        "CREATE TABLE IF NOT EXISTS main.notes (id INTEGER)",
    )]);
    db::migrate(&mut conn, &migrations)?;
    conn.execute_batch(
        "INSERT INTO main.notes VALUES (1);
         CREATE TEMP TABLE notes (id INTEGER);
         INSERT INTO temp.notes VALUES (2);
         ATTACH DATABASE ':memory:' AS other;
         CREATE TABLE other.notes (id INTEGER);
         INSERT INTO other.notes VALUES (3);",
    )?;
    conn.execute_batch(&format!(
        "CREATE TABLE {schema}.pragma_table_list (name TEXT, type TEXT, schema TEXT)"
    ))?;

    db::reset(&mut conn, &migrations)?;

    let state: (i64, i64, i64) = conn.query_row(
        "SELECT (SELECT count(*) FROM main.notes),
                (SELECT id FROM temp.notes), (SELECT id FROM other.notes)",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    assert_eq!(state, (0, 2, 3));
    Ok(())
}

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(
            "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
             CREATE VIEW notes_v AS SELECT id, body FROM notes;",
        ),
        M::up("INSERT INTO notes VALUES (1, 'seed')"),
    ])
}

fn migrated_connection() -> Result<Connection, Error> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", true)?;
    db::migrate(&mut conn, &migrations())?;
    Ok(conn)
}

fn schema(conn: &Connection) -> rusqlite::Result<Vec<(String, String, Option<String>)>> {
    conn.prepare("SELECT type, name, sql FROM main.sqlite_schema ORDER BY type, name")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect()
}

fn version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
}

fn foreign_keys(conn: &Connection) -> rusqlite::Result<bool> {
    conn.pragma_query_value(None, "foreign_keys", |row| row.get(0))
}

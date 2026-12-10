use rusqlite::config::DbConfig;

use super::db::{Connection, Error, Migrations, migrate};

/// Rebuilds `main` through [`migrate`], clearing data and sessions (`testing` only).
///
/// Preserves the connection and SQL functions; leaves temp and attached databases alone.
/// Stop requests and workers first. Only migration seeds are restored.
///
/// Rejects active transactions and restores foreign keys before migration.
/// Not atomic: a failed migration can leave an empty database.
pub fn reset(conn: &mut Connection, migrations: &Migrations<'_>) -> Result<(), Error> {
    if !conn.is_autocommit() {
        return Err(Error::ResetInTransaction);
    }

    let foreign_keys = conn.db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, false)?;

    let result = drop_schema(conn);

    // Unlike PRAGMA, this restores foreign keys even if rollback left a transaction open.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, foreign_keys)?;
    result?;

    migrate(conn, migrations)
}

fn drop_schema(conn: &mut Connection) -> Result<(), Error> {
    let tx = conn.transaction()?;
    // A direct PRAGMA can't be shadowed by application tables.
    let mut objects = tx
        .prepare("PRAGMA main.table_list")?
        .query_map([], |row| {
            Ok((row.get::<_, String>("name")?, row.get::<_, String>("type")?))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    // Virtual tables own their shadow tables; don't drop those separately.
    objects.retain(|(name, kind)| {
        !name.starts_with("sqlite_") && matches!(kind.as_str(), "table" | "view" | "virtual")
    });
    objects.sort_unstable_by_key(|(_, kind)| kind != "view");
    for (name, kind) in objects {
        let kind = if kind == "view" { "VIEW" } else { "TABLE" };
        let name = name.replace('"', "\"\"");
        tx.execute_batch(&format!("DROP {kind} main.\"{name}\";"))?;
    }
    tx.pragma_update(Some("main"), "user_version", 0)?;
    tx.commit()?;
    Ok(())
}

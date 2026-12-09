#![cfg(feature = "sqlite")]

use std::{
    future::{Future, poll_fn},
    pin::Pin,
    sync::mpsc,
    task::Poll,
    time::Duration,
};

use ilek_kit::db::{
    Connection, Db, Error,
    rusqlite::{
        self,
        hooks::{AuthAction, AuthContext, Authorization, TransactionOperation},
    },
};
use tokio::{sync::oneshot, time::timeout};

const TEST_TIMEOUT: Duration = Duration::from_secs(10);

enum AppError {
    Db(Error),
    Rejected(String),
}

impl From<Error> for AppError {
    fn from(error: Error) -> Self {
        Self::Db(error)
    }
}

async fn poll_once<F: Future>(mut future: Pin<&mut F>) -> Poll<F::Output> {
    poll_fn(|cx| Poll::Ready(future.as_mut().poll(cx))).await
}

fn test_db() -> Db {
    Db::new(
        Connection::open_in_memory().expect("open database"),
        |conn| {
            conn.execute_batch("CREATE TABLE notes (id INTEGER PRIMARY KEY)")?;
            Ok(conn)
        },
    )
    .expect("initialize database")
}

async fn assert_rows(db: &Db, expected: i64) {
    let (autocommit, count) = db
        .call(|conn| {
            let count: i64 = conn.query_row("SELECT count(*) FROM notes", [], |row| row.get(0))?;
            Ok((conn.is_autocommit(), count))
        })
        .await
        .expect("query after call");
    assert!(autocommit, "the next call must not inherit a transaction");
    assert_eq!(count, expected);
}

#[tokio::test]
async fn a_leaked_transaction_cannot_report_success() {
    let db = test_db();
    let result = db
        .call_as(|conn| -> Result<(), AppError> {
            conn.execute_batch("BEGIN; INSERT INTO notes VALUES (1)")
                .map_err(Error::from)?;
            Ok(())
        })
        .await;

    assert!(matches!(
        result,
        Err(AppError::Db(Error::TransactionLeftOpen))
    ));
    assert_rows(&db, 0).await;
}

#[tokio::test]
async fn a_leaked_transaction_is_rolled_back_without_replacing_the_error() {
    let db = test_db();
    let result = db
        .call_as(|conn| -> Result<(), AppError> {
            conn.execute_batch("BEGIN; INSERT INTO notes VALUES (1)")
                .map_err(Error::from)?;
            Err(AppError::Rejected("name is taken".into()))
        })
        .await;

    assert!(matches!(
        result,
        Err(AppError::Rejected(message)) if message == "name is taken"
    ));
    assert_rows(&db, 0).await;
}

#[tokio::test]
async fn a_panic_rolls_back_and_the_connection_remains_usable() {
    let db = test_db();
    let result = db
        .call_as(|conn| -> Result<(), AppError> {
            conn.execute_batch("BEGIN; INSERT INTO notes VALUES (1)")
                .map_err(Error::from)?;
            panic!("test call panic");
        })
        .await;

    assert!(matches!(result, Err(AppError::Db(Error::Panicked))));
    assert_rows(&db, 0).await;
}

#[tokio::test]
async fn an_error_does_not_undo_an_autocommitted_write() {
    let db = test_db();
    let result = db
        .call(|conn| -> Result<(), Error> {
            conn.execute("INSERT INTO notes VALUES (1)", [])?;
            Err(rusqlite::Error::InvalidQuery.into())
        })
        .await;

    assert!(matches!(
        result,
        Err(Error::Sqlite(rusqlite::Error::InvalidQuery))
    ));
    assert_rows(&db, 1).await;
}

#[tokio::test]
async fn cleanup_finishes_before_the_reply() {
    let db = test_db();
    let (started_tx, started_rx) = oneshot::channel();
    let (release_tx, release_rx) = mpsc::channel();

    let mut call = Box::pin(db.call(move |conn| -> Result<(), Error> {
        let mut started_tx = Some(started_tx);
        conn.rollback_hook(Some(move || {
            if let Some(tx) = started_tx.take() {
                tx.send(()).expect("signal rollback");
                release_rx.recv().expect("release rollback");
            }
        }))?;
        conn.execute_batch("BEGIN; INSERT INTO notes VALUES (1)")?;
        Err(rusqlite::Error::InvalidQuery.into())
    }));

    assert!(poll_once(call.as_mut()).await.is_pending());
    timeout(TEST_TIMEOUT, started_rx)
        .await
        .expect("rollback starts")
        .expect("rollback signal");

    let before_cleanup = poll_once(call.as_mut()).await;
    release_tx.send(()).expect("release rollback");
    assert!(before_cleanup.is_pending(), "reply arrived before cleanup");

    assert!(matches!(
        call.await,
        Err(Error::Sqlite(rusqlite::Error::InvalidQuery))
    ));
    assert_rows(&db, 0).await;
}

#[tokio::test]
async fn an_abandoned_call_still_cleans_up_its_transaction() {
    let db = test_db();
    let (release_tx, release_rx) = mpsc::channel();
    let mut call = Box::pin(db.call(move |conn| {
        release_rx.recv().expect("release call");
        conn.execute_batch("BEGIN; INSERT INTO notes VALUES (1)")?;
        Ok(())
    }));

    assert!(poll_once(call.as_mut()).await.is_pending());
    drop(call);
    release_tx.send(()).expect("release call");

    assert_rows(&db, 0).await;
}

#[tokio::test]
async fn an_abandoned_call_still_commits_its_write() {
    let db = test_db();
    let (release_tx, release_rx) = mpsc::channel();
    let mut call = Box::pin(db.call(move |conn| {
        release_rx.recv().expect("release call");
        conn.execute("INSERT INTO notes VALUES (1)", [])?;
        Ok(())
    }));

    assert!(poll_once(call.as_mut()).await.is_pending());
    drop(call);
    release_tx.send(()).expect("release call");

    assert_rows(&db, 1).await;
}

#[tokio::test]
async fn a_failed_rollback_stops_queued_and_later_calls() {
    let db = test_db();
    let (release_tx, release_rx) = mpsc::channel();
    let mut failing = Box::pin(db.call_as(move |conn| -> Result<(), AppError> {
        conn.execute_batch("BEGIN; INSERT INTO notes VALUES (1)")
            .map_err(Error::from)?;
        conn.authorizer(Some(|context: AuthContext<'_>| {
            if matches!(
                context.action,
                AuthAction::Transaction {
                    operation: TransactionOperation::Rollback
                }
            ) {
                Authorization::Deny
            } else {
                Authorization::Allow
            }
        }))
        .map_err(Error::from)?;
        release_rx.recv().expect("release failed call");
        Ok(())
    }));

    assert!(poll_once(failing.as_mut()).await.is_pending());
    let mut queued = Box::pin(db.call_as(|_| -> Result<(), AppError> {
        panic!("queued call must not execute after cleanup failure");
    }));
    assert!(poll_once(queued.as_mut()).await.is_pending());
    release_tx.send(()).expect("release failed call");

    let result = timeout(TEST_TIMEOUT, failing)
        .await
        .expect("failed call returns");
    assert!(matches!(
        result,
        Err(AppError::Db(Error::Sqlite(rusqlite::Error::SqliteFailure(code, _))))
            if code.code == rusqlite::ErrorCode::AuthorizationForStatementDenied
    ));
    assert!(matches!(
        timeout(TEST_TIMEOUT, queued)
            .await
            .expect("queued call returns"),
        Err(AppError::Db(Error::Closed))
    ));
    assert!(matches!(
        db.call_as(|_| Ok(())).await,
        Err(AppError::Db(Error::Closed))
    ));
}

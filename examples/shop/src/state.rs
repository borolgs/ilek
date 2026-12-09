use axum::extract::{FromRef, FromRequestParts, State};
use ilek::ReqCtx;
use ilek_kit::{db::Db, sessions::Session};

#[derive(FromRef, Clone)]
pub struct AppState {
    pub db: Db,
}

#[derive(Debug, Clone, FromRequestParts, ReqCtx)]
#[from_request(state(AppState))]
pub struct Ctx {
    #[from_request(via(State))]
    pub db: Db,
    pub session: Session,
}

#[cfg(test)]
impl Ctx {
    pub fn for_test(db: Db) -> Self {
        let session = Session::new(
            None,
            std::sync::Arc::new(ilek_kit::sessions::SqliteStore::new(db.clone())),
            None,
        );
        Self { db, session }
    }
}

pub fn ctx() -> Ctx {
    Ctx::current()
}

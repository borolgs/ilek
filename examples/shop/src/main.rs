use std::sync::LazyLock;

use axum::{Router, middleware};
use ilek::agent::Skill;
use ilek_kit::sessions::{SessionManagerLayer, SqliteStore, cookie::Key};

use crate::{
    db::open_in_memory,
    state::{AppState, Ctx},
};

mod db;
mod models;
mod pages;
mod state;

const ADDR: &str = "127.0.0.1:4005";

/// Every page's head carries it; the router serves it at `/llms.txt`.
static SKILL: LazyLock<Skill> = LazyLock::new(|| {
    Skill::new(
        "A shop: the catalog at GET /, the cart drawer at GET /cart, product admin at GET /admin/products, \
         material admin at GET /admin/materials. No login. Keep cookies between requests \
         (curl -b cookies.txt -c cookies.txt) to keep the same cart. A product's materials is \
         one field holding a JSON array, [{\"value\": \"<id>\", \"label\": \"<name>\"}], \
         ids and names from POST /admin/materials/options.",
    )
    .name("shop")
    .description("Drive the shop's catalog and admin pages over HTTP with curl.")
    .index(pages::catalog::actions())
    .index(pages::admin_products::actions())
    .index(pages::admin_materials::actions())
});

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let db = open_in_memory();
    let sessions = SessionManagerLayer::new(SqliteStore::new(db.clone()))
        .with_name("shop.session")
        .with_secure(false)
        .with_signed(Key::generate());

    let state = AppState { db };

    let router = Router::new()
        .merge(pages::catalog::router())
        .merge(pages::admin_products::router())
        .merge(pages::admin_materials::router())
        .merge(SKILL.router())
        .merge(ilek::assets_router!())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            Ctx::middleware,
        ))
        .layer(sessions)
        .with_state(state);

    let addr = std::env::var("SHOP_ADDR").unwrap_or_else(|_| ADDR.to_owned());
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    tracing::info!("listening on http://{addr}/");

    axum::serve(listener, router).await.expect("server error");
}

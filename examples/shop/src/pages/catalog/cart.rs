use axum::{Router, http::StatusCode};
use ilek::{
    HxPartialResponse, RouterExt, Selector, SyncStrategy, action,
    maud::html,
    partial, route,
    ui::basecoatui::{Action, Category, Toast},
};
use ilek_kit::sessions::session::Id;

use super::{
    queries::{self, Cart},
    ui,
};
use crate::{
    pages::shared::{DETAIL, TOASTER},
    state::{AppState, ctx},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .view(show)
        .action(add)
        .action(adjust_quantity)
        .action(remove)
        .action(clear)
}

#[route("/cart")]
pub struct CartPath;

#[action("/cart/add")]
pub struct AddToCart {
    pub id: i64,
}

#[action("/cart/quantity")]
pub struct AdjustQuantity {
    pub id: i64,
    pub delta: i64,
}

#[action("/cart/remove")]
pub struct RemoveItem {
    pub id: i64,
}

#[action("/cart/clear")]
pub struct ClearCart {}

pub async fn ensure_cart() -> anyhow::Result<String> {
    let session = ctx().session;
    if let Some(id) = session.get::<String>("cart_id").await? {
        return Ok(id);
    }

    let id = Id::default().to_string();
    session.insert("cart_id", &id).await?;
    Ok(id)
}

pub async fn count() -> anyhow::Result<i64> {
    let Some(id) = ctx().session.get::<String>("cart_id").await? else {
        return Ok(0);
    };
    Ok(ctx()
        .db
        .call(move |conn| queries::cart_count(conn, &id))
        .await?)
}

async fn show(_: CartPath) -> HxPartialResponse {
    let cart_id = match ensure_cart().await {
        Ok(id) => id,
        Err(error) => {
            tracing::error!("start cart session: {error:#}");
            return partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            };
        }
    };

    let loaded = ctx()
        .db
        .call_as(move |conn| queries::load_cart(conn, &cart_id))
        .await;

    match loaded {
        Ok(cart) => partial! {
            DETAIL.header(ui::cart_header()).content(ui::cart_lines(&cart)).footer(ui::cart_footer(&cart)),
            ui::cart_badge(cart.count),
        },
        Err(error) => {
            tracing::error!("load cart: {error:#}");
            partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            }
        }
    }
}

async fn add(AddToCart { id }: AddToCart) -> HxPartialResponse {
    let cart_id = match ensure_cart().await {
        Ok(id) => id,
        Err(error) => {
            tracing::error!("start cart session: {error:#}");
            return partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            };
        }
    };

    let added: anyhow::Result<Option<Cart>> = ctx()
        .db
        .call_as(move |conn| {
            let tx = conn.transaction()?;
            if !queries::add_to_cart(&tx, &cart_id, id)? {
                return Ok(None);
            }
            let cart = queries::load_cart(&tx, &cart_id)?;
            tx.commit()?;
            Ok(Some(cart))
        })
        .await;

    match added {
        Ok(Some(cart)) => {
            let name = cart
                .items
                .iter()
                .find(|item| item.id == id)
                .map_or("Item", |item| item.name.as_str());
            partial! {
                ui::cart_badge(cart.count),
                TOASTER.toast(Toast {
                    action: Some(Action::Custom(html! {
                        button.btn type="button" data-toast-action hx-get=(CartPath)
                            hx-target=(Selector::from(DETAIL))
                            hx-sync=(SyncStrategy::QueueAll.on("body")) { "View cart" }
                    })),
                    ..Toast::new(Category::Success, "Added to your cart", name)
                }),
            }
        }
        Ok(None) => partial! {
            StatusCode::UNPROCESSABLE_ENTITY,
            TOASTER.error("Cart unchanged", "The item is unavailable or already at the quantity limit."),
        },
        Err(error) => {
            tracing::error!("add to cart {id}: {error:#}");
            partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            }
        }
    }
}

async fn adjust_quantity(AdjustQuantity { id, delta }: AdjustQuantity) -> HxPartialResponse {
    if !matches!(delta, -1 | 1) {
        return partial! {
            StatusCode::UNPROCESSABLE_ENTITY,
            TOASTER.error("Invalid quantity change", "Add or remove one item at a time."),
        };
    }

    let cart_id = match ensure_cart().await {
        Ok(id) => id,
        Err(error) => {
            tracing::error!("start cart session: {error:#}");
            return partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            };
        }
    };

    let adjusted: anyhow::Result<Option<Cart>> = ctx()
        .db
        .call_as(move |conn| {
            let tx = conn.transaction()?;
            if !queries::adjust_cart_quantity(&tx, &cart_id, id, delta)? {
                return Ok(None);
            }
            let cart = queries::load_cart(&tx, &cart_id)?;
            tx.commit()?;
            Ok(Some(cart))
        })
        .await;

    match adjusted {
        Ok(Some(cart)) => partial! {
            DETAIL.header(ui::cart_header()).content(ui::cart_lines(&cart)).footer(ui::cart_footer(&cart)),
            ui::cart_badge(cart.count),
        },
        Ok(None) => partial! {
            StatusCode::UNPROCESSABLE_ENTITY,
            TOASTER.error("Cart unchanged", "The item is unavailable or already at the quantity limit."),
        },
        Err(error) => {
            tracing::error!("adjust cart quantity {id}: {error:#}");
            partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            }
        }
    }
}

async fn remove(RemoveItem { id }: RemoveItem) -> HxPartialResponse {
    let cart_id = match ensure_cart().await {
        Ok(id) => id,
        Err(error) => {
            tracing::error!("start cart session: {error:#}");
            return partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            };
        }
    };

    let removed: anyhow::Result<Cart> = ctx()
        .db
        .call_as(move |conn| {
            let tx = conn.transaction()?;
            queries::remove_cart_item(&tx, &cart_id, id)?;
            let cart = queries::load_cart(&tx, &cart_id)?;
            tx.commit()?;
            Ok(cart)
        })
        .await;

    match removed {
        Ok(cart) => partial! {
            DETAIL.header(ui::cart_header()).content(ui::cart_lines(&cart)).footer(ui::cart_footer(&cart)),
            ui::cart_badge(cart.count),
        },
        Err(error) => {
            tracing::error!("remove cart item {id}: {error:#}");
            partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            }
        }
    }
}

async fn clear(_: ClearCart) -> HxPartialResponse {
    let cart_id = match ensure_cart().await {
        Ok(id) => id,
        Err(error) => {
            tracing::error!("start cart session: {error:#}");
            return partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            };
        }
    };

    let cleared: anyhow::Result<Cart> = ctx()
        .db
        .call_as(move |conn| {
            let tx = conn.transaction()?;
            queries::clear_cart(&tx, &cart_id)?;
            let cart = queries::load_cart(&tx, &cart_id)?;
            tx.commit()?;
            Ok(cart)
        })
        .await;

    match cleared {
        Ok(cart) => partial! {
            DETAIL.header(ui::cart_header()).content(ui::cart_lines(&cart)).footer(ui::cart_footer(&cart)),
            ui::cart_badge(cart.count),
        },
        Err(error) => {
            tracing::error!("clear cart: {error:#}");
            partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Reload the cart before trying again."),
            }
        }
    }
}

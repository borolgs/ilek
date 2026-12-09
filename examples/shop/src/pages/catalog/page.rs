use axum::http::StatusCode;
use axum_extra::extract::Query;
use ilek::maud::{Markup, html};

use crate::pages::{
    catalog::{
        cart,
        list::catalog_index,
        routes::{CatalogPath, SearchCatalog},
    },
    shared::{layout, page_error},
};

pub async fn catalog(
    _: CatalogPath,
    Query(search): Query<SearchCatalog>,
) -> Result<Markup, (StatusCode, &'static str)> {
    cart::ensure_cart().await.map_err(|error| {
        tracing::error!("start cart session: {error:#}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not start your cart session.",
        )
    })?;

    layout(
        "Shop",
        html! { (ilek::assets!()) },
        html! {
            h1 class="text-3xl font-semibold tracking-tight" { "The shelf" }
            p class="text-muted-foreground mt-3" {
                "Things for the kitchen and the table, made to be used for a long time."
            }

            (catalog_index(search).await)
        },
    )
    .await
    .map_err(page_error)
}

use axum::http::StatusCode;
use axum_extra::extract::Query;
use ilek::maud::{Markup, html};

use crate::pages::{
    admin_products::{
        list::products_index,
        routes::{ProductsPath, SearchProducts},
    },
    shared::{layout, page_error},
};

pub async fn products(
    _: ProductsPath,
    Query(search): Query<SearchProducts>,
) -> Result<Markup, (StatusCode, &'static str)> {
    layout(
        "Products",
        html! { (ilek::assets!()) },
        html! {
            h1 class="text-3xl font-semibold tracking-tight" { "Products" }
            p class="text-muted-foreground mt-3" {
                "Everything on the shelf. Edit in place, or add something new."
            }

            (products_index(search).await)
        },
    )
    .await
    .map_err(page_error)
}

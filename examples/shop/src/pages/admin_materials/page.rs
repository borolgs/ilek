use axum::http::StatusCode;
use axum_extra::extract::Query;
use ilek::maud::{Markup, html};

use crate::pages::{
    admin_materials::{
        list::materials_index,
        routes::{MaterialsPath, SearchMaterials},
    },
    shared::{layout, page_error},
};

pub async fn materials(
    _: MaterialsPath,
    Query(search): Query<SearchMaterials>,
) -> Result<Markup, (StatusCode, &'static str)> {
    layout(
        "Materials",
        html! { (ilek::assets!()) },
        html! {
            h1 class="text-3xl font-semibold tracking-tight" { "Materials" }
            p class="text-muted-foreground mt-3" {
                "What things are made of. A product picks from this list."
            }

            (materials_index(search).await)
        },
    )
    .await
    .map_err(page_error)
}

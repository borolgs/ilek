use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use ilek::{
    maud::{Markup, html},
    partial,
    ui::basecoatui::Drawer,
};

use crate::{
    pages::{
        catalog::{
            queries::{Material, Product, product_by_slug, product_materials},
            routes::QuickViewPath,
            ui::{ArtSize, DETAIL, add_to_cart_button, art},
        },
        shared::{TOASTER, price},
    },
    state::ctx,
};

pub async fn quick_view(QuickViewPath { slug }: QuickViewPath) -> Response {
    let found = ctx()
        .db
        .call({
            let slug = slug.clone();
            move |conn| {
                let Some(product) = product_by_slug(conn, &slug)? else {
                    return Ok(None);
                };
                let materials = product_materials(conn, product.id)?;

                Ok(Some((product, materials)))
            }
        })
        .await;

    match found {
        Ok(Some((product, materials))) => DETAIL
            .header(html! {
                h2 { (product.name) }
                p { (product.category.label()) " · " (price(product.price_cents)) }
            })
            .content(product_details(&product, &materials))
            .footer(html! {
                @if product.in_stock {
                    span.badge data-variant="secondary" { "In stock" }
                } @else {
                    span.badge data-variant="outline" { "Sold out" }
                }
                (add_to_cart_button(product.id, product.in_stock))
                (close_button())
            })
            .into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            DETAIL
                .header(html! {
                    h2 { "Not found" }
                    p { "It is not on the shelf any more." }
                })
                .content(html! {
                    div.alert data-variant="destructive" {
                        h3 { "No such product" }
                        section { p { "It may have been taken down. Close this and refresh." } }
                    }
                })
                .footer(close_button()),
        )
            .into_response(),
        Err(err) => {
            tracing::error!("quick view {slug}: {err:#}");

            partial! {
                StatusCode::INTERNAL_SERVER_ERROR,
                TOASTER.error("That didn't go through", "Try again in a moment."),
            }
            .into_response()
        }
    }
}

fn product_details(product: &Product, materials: &[Material]) -> Markup {
    html! {
        (art(product.category, ArtSize::QuickView))
        p class="mt-4 text-balance" { (product.tagline) }

        h3 class="mt-8 text-sm font-medium" { "Made of" }
        @if materials.is_empty() {
            p class="text-muted-foreground mt-2 text-sm" { "Nobody wrote it down." }
        } @else {
            dl class="mt-2 grid gap-2 text-sm" {
                @for material in materials {
                    div {
                        dt class="font-medium" { (material.name) }
                        dd class="text-muted-foreground" { (material.care) }
                    }
                }
            }
        }
    }
}

fn close_button() -> Markup {
    html! {
        button.btn data-variant="outline" type="button"
            onclick=(Drawer::cancel()) { "Close" }
    }
}

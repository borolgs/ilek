use anyhow::Context;
use axum::http::StatusCode;
use ilek::{
    maud::{DOCTYPE, Markup, html},
    ui::basecoatui::{Drawer, HEAD, Toaster},
};

use crate::pages::{
    admin_materials::MaterialsPath,
    admin_products::ProductsPath,
    catalog::{CatalogPath, cart, cart_button},
};

pub const TOASTER: Toaster = Toaster::new();
pub const DETAIL: Drawer = Drawer::new("catalog-detail").content_class("px-4 pb-4");

pub async fn layout(title: &str, head: Markup, body: Markup) -> anyhow::Result<Markup> {
    let count = cart::count().await.context("load cart count")?;
    Ok(html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " · brolly" }
                (HEAD)
                (head)
                (crate::SKILL.script())
            }
            body class="bg-background text-foreground min-h-svh antialiased" {
                header class="bg-background border-border sticky top-0 z-10 flex items-center gap-2 border-b px-6 py-3" {
                    a class="mr-auto font-medium tracking-tight" href=(CatalogPath) { "☂ brolly" }
                    (cart_button(count))
                    a.btn data-variant="ghost" data-size="sm" href=(ProductsPath) { "Products" }
                    a.btn data-variant="ghost" data-size="sm" href=(MaterialsPath) { "Materials" }
                }
                main class="mx-auto max-w-6xl px-6 py-12" { (body) }
                (DETAIL.shell())
                (TOASTER.shell())
            }
        }
    })
}

pub fn page_error(error: anyhow::Error) -> (StatusCode, &'static str) {
    tracing::error!("render page: {error:#}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Could not load this page.",
    )
}

/// `4200` → `"$42.00"`.
pub fn price(cents: i64) -> String {
    format!("${}", dollars(cents))
}

/// `4200` → `"42.00"`.
pub fn dollars(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// `"42"`, `"42.5"`, `"42.00"` → `Some(4200)`.
pub fn parse_dollars(input: &str) -> Option<i64> {
    let input = input.trim();
    let (whole, frac) = input.split_once('.').unwrap_or((input, ""));

    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() && frac.is_empty() || frac.len() > 2 || !digits(whole) || !digits(frac) {
        return None;
    }

    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let frac: i64 = if frac.is_empty() {
        0
    } else {
        format!("{frac:0<2}").parse().ok()?
    };

    whole.checked_mul(100)?.checked_add(frac)
}

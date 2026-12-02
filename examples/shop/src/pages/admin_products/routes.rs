use axum::Router;
use ilek::{After, RouterExt, action, route};

use crate::{
    models::{Category, ProductSort, Selection},
    pages::admin_products::{delete, edit, list, page},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .view(page::products)
        .action(list::products_search)
        .view(edit::new_product)
        .view(edit::edit_product)
        .action(edit::create_product)
        .action(edit::update_product)
        .action(delete::confirm_delete_product)
        .action(delete::delete_product)
}

/// The page's actions for the root skill in `main.rs`.
pub fn actions() -> String {
    ilek::skill![
        SearchProducts,
        CreateProduct,
        UpdateProduct,
        ConfirmDeleteProduct,
        DeleteProduct,
    ]
}

#[route("/admin/products")]
pub struct ProductsPath;

/// The matching product rows; a row's Edit is GET /admin/products/{id}/edit.
#[derive(Default)]
#[action("/admin/products/search")]
pub struct SearchProducts {
    pub category: Option<Category>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub q: String,
    #[serde(default)]
    pub sort: ProductSort,
    #[cursor]
    pub after: Option<After<i64>>,
}

#[route("/admin/products/new")]
pub struct NewProductPath;

#[route("/admin/products/{id}/edit")]
pub struct EditProductPath {
    pub id: i64,
}

/// A toast; the rows reload.
#[action("/admin/products/create")]
pub struct CreateProduct {
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub price: String,
    pub category: Category,
    #[serde(default)]
    pub materials: Selection,
    #[serde(default)]
    pub in_stock: bool,
}

/// The product's row and a toast.
#[action("/admin/products/update")]
pub struct UpdateProduct {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub price: String,
    pub category: Option<Category>,
    #[serde(default)]
    pub materials: Selection,
    #[serde(default)]
    pub in_stock: bool,
}

/// A dialog whose Delete button posts /admin/products/delete.
#[action("/admin/products/delete/confirm")]
pub struct ConfirmDeleteProduct {
    pub id: i64,
}

/// Removes the row; a toast confirms.
#[action("/admin/products/delete")]
pub struct DeleteProduct {
    pub id: i64,
}

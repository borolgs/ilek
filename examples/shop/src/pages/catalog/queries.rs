use anyhow::Context;
use ilek::{After, Page};
use ilek_kit::db::{self, Connection, OptionalExtension, Row, rusqlite};

use crate::models::{Category, ProductSort};

pub const PAGE_SIZE: usize = 8;

pub struct ProductQuery {
    pub category: Option<Category>,
    pub q: String,
    pub sort: ProductSort,
    pub after: Option<After<i64>>,
}

pub struct Product {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub category: Category,
    pub price_cents: i64,
    pub in_stock: bool,
}

pub struct Material {
    pub name: String,
    pub care: String,
}

const PRODUCT_COLUMNS: &str = "id, slug, name, tagline, category, price_cents, in_stock";

fn product(row: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        slug: row.get(1)?,
        name: row.get(2)?,
        tagline: row.get(3)?,
        category: row.get(4)?,
        price_cents: row.get(5)?,
        in_stock: row.get(6)?,
    })
}

pub fn search_products(
    conn: &Connection,
    query: &ProductQuery,
) -> Result<Page<Product, After<i64>>, db::Error> {
    let pattern = query
        .q
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");

    // Each sort is one ascending key, so a page continues after the last row's (key, id).
    let (key, after_key) = match query.sort {
        ProductSort::Shelf => ("id", "cast(?3 as integer)"),
        ProductSort::PriceAsc => ("price_cents", "cast(?3 as integer)"),
        ProductSort::PriceDesc => ("-price_cents", "cast(?3 as integer)"),
        ProductSort::Name => ("name collate nocase", "?3"),
    };

    let after = query.after.as_ref();

    let mut stmt = conn.prepare(&format!(
        "select {PRODUCT_COLUMNS}, cast({key} as text) from products
             where (?1 is null or category = ?1)
               and (name like '%' || ?2 || '%' escape '\\'
                 or tagline like '%' || ?2 || '%' escape '\\')
               and (?4 is null or ({key}, id) > ({after_key}, ?4))
             order by {key}, id
             limit ?5"
    ))?;

    let rows = stmt
        .query_map(
            (
                query.category,
                &pattern,
                after.map(|after| &after.key),
                after.map(|after| after.id),
                PAGE_SIZE as i64 + 1,
            ),
            |row| Ok((product(row)?, row.get::<_, String>(7)?)),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let page = Page::from_rows(rows, PAGE_SIZE, |(product, key)| After {
        id: product.id,
        key: key.clone(),
    });

    Ok(page.map(|(product, _)| product))
}

pub fn product_by_slug(conn: &Connection, slug: &str) -> Result<Option<Product>, db::Error> {
    let product = conn
        .query_row(
            &format!("select {PRODUCT_COLUMNS} from products where slug = ?1"),
            (slug,),
            product,
        )
        .optional()?;

    Ok(product)
}

pub fn product_materials(conn: &Connection, product_id: i64) -> Result<Vec<Material>, db::Error> {
    let mut stmt = conn.prepare(
        "select name, care from materials
             where id in (select material_id from product_materials where product_id = ?1)
             order by name",
    )?;

    let materials = stmt
        .query_map((product_id,), |row| {
            Ok(Material {
                name: row.get(0)?,
                care: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(materials)
}

pub const MAX_CART_QUANTITY: i64 = 99;

pub struct CartItem {
    pub id: i64,
    pub name: String,
    pub price_cents: i64,
    pub qty: i64,
    pub in_stock: bool,
    pub subtotal_cents: i64,
}

#[derive(Default)]
pub struct Cart {
    pub items: Vec<CartItem>,
    pub total_cents: i64,
    pub count: i64,
}

pub fn cart_count(conn: &Connection, cart_id: &str) -> Result<i64, db::Error> {
    Ok(conn.query_row(
        "SELECT coalesce(sum(qty), 0) FROM cart_items WHERE cart_id = ?1",
        [cart_id],
        |row| row.get(0),
    )?)
}

pub fn load_cart(conn: &Connection, cart_id: &str) -> anyhow::Result<Cart> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.price_cents, c.qty, p.in_stock
         FROM cart_items c JOIN products p ON p.id = c.product_id
         WHERE c.cart_id = ?1 ORDER BY p.id",
    )?;
    let mut rows = stmt.query([cart_id])?;
    let mut cart = Cart::default();

    while let Some(row) = rows.next()? {
        let price_cents: i64 = row.get(2)?;
        let qty: i64 = row.get(3)?;
        let subtotal_cents = price_cents
            .checked_mul(qty)
            .context("cart subtotal overflow")?;
        cart.total_cents = cart
            .total_cents
            .checked_add(subtotal_cents)
            .context("cart total overflow")?;
        cart.count = cart.count.checked_add(qty).context("cart count overflow")?;
        cart.items.push(CartItem {
            id: row.get(0)?,
            name: row.get(1)?,
            price_cents,
            qty,
            in_stock: row.get(4)?,
            subtotal_cents,
        });
    }

    Ok(cart)
}

pub fn add_to_cart(conn: &Connection, cart_id: &str, id: i64) -> Result<bool, db::Error> {
    Ok(conn.execute(
        "INSERT INTO cart_items (cart_id, product_id, qty)
         SELECT ?1, id, 1 FROM products WHERE id = ?2 AND in_stock = 1
         ON CONFLICT(cart_id, product_id) DO UPDATE SET qty = cart_items.qty + 1
         WHERE cart_items.qty < ?3",
        (cart_id, id, MAX_CART_QUANTITY),
    )? > 0)
}

pub fn adjust_cart_quantity(
    conn: &Connection,
    cart_id: &str,
    id: i64,
    delta: i64,
) -> Result<bool, db::Error> {
    if delta == -1
        && conn.execute(
            "DELETE FROM cart_items WHERE cart_id = ?1 AND product_id = ?2 AND qty = 1",
            (cart_id, id),
        )? > 0
    {
        return Ok(true);
    }
    Ok(conn.execute(
        "UPDATE cart_items SET qty = qty + ?3
         WHERE cart_id = ?1 AND product_id = ?2 AND qty + ?3 BETWEEN 1 AND ?4
           AND (?3 < 0 OR EXISTS(SELECT 1 FROM products WHERE id = ?2 AND in_stock = 1))",
        (cart_id, id, delta, MAX_CART_QUANTITY),
    )? > 0)
}

pub fn remove_cart_item(conn: &Connection, cart_id: &str, id: i64) -> Result<(), db::Error> {
    conn.execute(
        "DELETE FROM cart_items WHERE cart_id = ?1 AND product_id = ?2",
        (cart_id, id),
    )?;
    Ok(())
}

pub fn clear_cart(conn: &Connection, cart_id: &str) -> Result<(), db::Error> {
    conn.execute("DELETE FROM cart_items WHERE cart_id = ?1", [cart_id])?;
    Ok(())
}

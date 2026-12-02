//! Helpers for inspecting response bodies in tests, behind the `testing`
//! feature.
//!
//! ```
//! use axum::response::IntoResponse;
//! use ilek::{maud::html, testing};
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() {
//! let response = html! { ul id="todos" { li { "milk" } } }.into_response();
//!
//! let doc = testing::html(response).await;
//! assert!(testing::has(&doc, "#todos li"));
//! # }
//! ```
//!
//! [`scraper`] is re-exported for other queries.

use axum::{
    body::{Body, to_bytes},
    http::Response,
};
pub use scraper;
use serde::de::DeserializeOwned;

/// Returns `true` if `selector` matches any element in `html`.
pub fn has(html: &scraper::Html, selector: &str) -> bool {
    let sel = scraper::Selector::parse(selector).unwrap();
    html.select(&sel).next().is_some()
}

/// Parses the response body as an HTML document.
pub async fn html(res: Response<Body>) -> scraper::Html {
    scraper::Html::parse_document(&text(res).await)
}

/// Collects the response body as text, replacing malformed UTF-8.
pub async fn text(res: Response<Body>) -> String {
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    String::from_utf8_lossy(&body).to_string()
}

/// Deserializes the JSON response body.
pub async fn json<T>(res: Response<Body>) -> T
where
    T: DeserializeOwned,
{
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice::<T>(&body).unwrap()
}

#[cfg(test)]
mod tests {
    use axum::{Json, response::IntoResponse};

    use super::*;

    #[tokio::test]
    async fn text_and_json_read_the_whole_body() {
        assert_eq!(text("milk".into_response()).await, "milk");

        let ids: Vec<u32> = json(Json([1, 2]).into_response()).await;
        assert_eq!(ids, [1, 2]);
    }
}

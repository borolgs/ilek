//! Request construction and response inspection, behind the `testing` feature.
//!
//! Keep login setup in your app and send requests with `tower::ServiceExt::oneshot`.
//! [`with_cookies`] replays cookies from a response; [`action_request`] turns a
//! typed action into an ordinary axum request. Neither helper sends requests or
//! keeps client state.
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
    http::{
        self, HeaderMap, HeaderName, HeaderValue, Method, Request, Response,
        header::{CONTENT_TYPE, COOKIE, SET_COOKIE},
        request::Builder,
    },
};
pub use scraper;
use serde::de::DeserializeOwned;

use crate::{Action, Href};

/// An error while preparing a test request.
#[derive(Debug, thiserror::Error)]
pub enum RequestError {
    /// The action's fields couldn't be encoded as a form.
    #[error("couldn't encode action form: {0}")]
    FormEncoding(#[from] serde_html_form::ser::Error),
    /// The request builder or a cookie header contains invalid HTTP data.
    #[error("couldn't build request: {0}")]
    Http(#[from] http::Error),
    /// A `Set-Cookie` header doesn't start with a nonempty `name=value` pair.
    #[error("Set-Cookie header has no name=value pair")]
    InvalidCookie,
}

/// Copies `Set-Cookie` pairs into one request `Cookie` header, replacing existing cookies.
///
/// Without `Set-Cookie`, leaves the builder unchanged. Ignores cookie attributes.
pub fn with_cookies(mut builder: Builder, response: &HeaderMap) -> Result<Builder, RequestError> {
    let mut cookies = Vec::new();
    for value in response.get_all(SET_COOKIE) {
        let pair = value
            .as_bytes()
            .split(|byte| *byte == b';')
            .next()
            .unwrap_or_default()
            .trim_ascii();
        let Some(separator) = pair.iter().position(|byte| *byte == b'=') else {
            return Err(RequestError::InvalidCookie);
        };
        let (name, _) = pair.split_at(separator);
        if name.is_empty() {
            return Err(RequestError::InvalidCookie);
        }

        HeaderName::from_bytes(name).map_err(http::Error::from)?;
        if !cookies.is_empty() {
            cookies.extend_from_slice(b"; ");
        }
        cookies.extend_from_slice(pair);
    }
    if !cookies.is_empty() {
        let cookie = HeaderValue::from_bytes(&cookies).map_err(http::Error::from)?;
        if let Some(headers) = builder.headers_mut() {
            headers.insert(COOKIE, cookie);
        }
    }
    Ok(builder)
}

/// Builds a form POST from a [`#[action]`](macro@crate::action), including its app's base path.
///
/// Preserves other headers and extensions; doesn't add htmx headers.
///
/// ```
/// use axum::http::{Request, header::COOKIE};
/// use ilek::{action, testing};
///
/// #[action("/save")]
/// struct Save {
///     name: String,
/// }
///
/// let request = testing::action_request(
///     Request::builder().header(COOKIE, "session=test"),
///     Save { name: "Tea & coffee".into() },
/// )?;
/// # Ok::<_, testing::RequestError>(())
/// ```
pub fn action_request<A: Action>(
    mut builder: Builder,
    action: A,
) -> Result<Request<Body>, RequestError> {
    let body = serde_html_form::to_string(&action)?;
    builder = builder
        .method(Method::POST)
        .uri(Href::new(A::BASE_PATH, &action).to_string());
    if let Some(headers) = builder.headers_mut() {
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
    }
    Ok(builder.body(Body::from(body))?)
}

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

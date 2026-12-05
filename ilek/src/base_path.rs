use axum::{Router, http::Uri, response::Redirect, routing::get};

/// Normalizes and validates `ILEK_BASE_PATH` at compile time.
/// Missing, empty, and `/` values mean no base path; trailing slashes are removed.
pub const fn base_path(raw: Option<&'static str>) -> &'static str {
    let Some(raw) = raw else { return "" };
    let bytes = raw.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'/' {
        end -= 1;
    }
    if end == 0 {
        return "";
    }
    if bytes[0] != b'/' {
        panic!("base path must start with `/`, like `/app`");
    }
    raw.split_at(end).0
}

/// Mounts `router` at `base` and redirects bare `base` requests to `base/`.
#[track_caller]
pub fn mount<S: Clone + Send + Sync + 'static>(base: &str, router: Router<S>) -> Router<S> {
    if base.is_empty() {
        return router;
    }
    let root = format!("{base}/");
    let redirect = move |uri: Uri| async move {
        match uri.query() {
            Some(query) => Redirect::permanent(&format!("{root}?{query}")),
            None => Redirect::permanent(&root),
        }
    };
    Router::new()
        .nest(&format!("{base}/"), router)
        .route(base, get(redirect))
}

/// The app's base path, `""` when there is none.
///
/// Set it with [`Config::base_path`](crate::Config) in `build.rs`, or set
/// `ILEK_BASE_PATH` when using [`Config::default`](crate::Config::default).
/// Trailing slashes are dropped; anything else must start with `/`.
/// Routes stay unprefixed: [`mount!`](macro@crate::mount) nests them, and
/// [`#[action]`](macro@crate::action), [`assets!`](crate::assets),
/// [`asset!`](crate::asset) and [`href!`](macro@crate::href) prefix the URLs
/// they emit.
///
/// ```
/// assert_eq!(ilek::base_path!(), "");
/// ```
#[macro_export]
macro_rules! base_path {
    () => {
        const { $crate::__private::base_path(::core::option_env!("ILEK_BASE_PATH")) }
    };
}

/// Serves `router` under [`base_path!`]: its `/` becomes `{base}/`, and the
/// bare `{base}` redirects there. Without a base path, `router` is returned
/// as is.
///
/// ```
/// use axum::Router;
///
/// let router: Router = ilek::mount!(Router::new());
/// ```
#[macro_export]
macro_rules! mount {
    ($router:expr) => {
        $crate::__private::mount($crate::base_path!(), $router)
    };
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        extract::{MatchedPath, OriginalUri, State},
        http::{HeaderValue, Method, Request, StatusCode, header::LOCATION},
        middleware::{self, Next},
        routing::post,
    };
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn normalizes_the_raw_value() {
        let cases = [
            (None, ""),
            (Some(""), ""),
            (Some("/"), ""),
            (Some("/app"), "/app"),
            (Some("/app/"), "/app"),
            (Some("/app//"), "/app"),
        ];
        for (raw, want) in cases {
            assert_eq!(base_path(raw), want, "{raw:?}");
        }
    }

    #[test]
    #[should_panic(expected = "must start with `/`")]
    fn rejects_a_relative_base() {
        base_path(Some("app"));
    }

    #[tokio::test]
    async fn url_matching_and_redirects() {
        let app = Router::new()
            .route("/", get(|| async { "root" }))
            .route("/x", get(|| async { "child" }));
        let cases = [
            ("", "/", 200, None, "root"),
            ("/app", "/app", 308, Some("/app/"), ""),
            (
                "/app",
                "/app?q=a%2Fb&q=two",
                308,
                Some("/app/?q=a%2Fb&q=two"),
                "",
            ),
            ("/app", "/app?", 308, Some("/app/?"), ""),
            ("/app", "/app/", 200, None, "root"),
            ("/app", "/app/?q=a%2Fb&q=two", 200, None, "root"),
            ("/app", "/app/?", 200, None, "root"),
            ("/app", "/app/x", 200, None, "child"),
            ("/app", "/x", 404, None, ""),
            ("/app", "/application/x", 404, None, ""),
            ("/app", "/app/x/", 404, None, ""),
        ];
        let mut replies = Vec::new();
        for (base, uri, ..) in cases {
            replies.push(send(mount(base, app.clone()), Method::GET, uri).await);
        }
        let expected = cases.map(|(_, _, code, location, body)| {
            (
                code,
                location.map(HeaderValue::from_static),
                body.to_owned(),
            )
        });
        assert_eq!(replies, expected);
    }

    #[tokio::test]
    async fn matched_paths_reach_handlers_and_middleware() {
        let matched = |path: MatchedPath| async move { path.as_str().to_owned() };
        let app = Router::new()
            .route("/", get(matched))
            .route("/items/{id}", get(matched));
        let inspect =
            middleware::from_fn(move |path: MatchedPath, _: Request<Body>, _: Next| matched(path));
        let routers = [
            mount("/app", app.clone()),
            mount("/app", app.clone().layer(inspect.clone())),
            mount("/app", app).layer(inspect),
        ];
        let cases = [("/app/", "/app/"), ("/app/items/42", "/app/items/{id}")];
        let expected: Vec<_> = cases
            .repeat(routers.len())
            .into_iter()
            .map(|(_, path)| (200, None, path.to_owned()))
            .collect();
        let mut replies = Vec::new();
        for router in routers {
            for (uri, _) in cases {
                replies.push(send(router.clone(), Method::GET, uri).await);
            }
        }
        assert_eq!(replies, expected);
    }

    #[tokio::test]
    async fn fallback_inheritance() {
        let app = Router::new().route("/present", get(|| async { "present" }));
        let outer = || async { (StatusCode::IM_A_TEAPOT, "outer") };
        let inner = || async { (StatusCode::NOT_FOUND, "inner") };
        let inherited = mount("/app", app.clone()).fallback(outer);
        let overridden = mount("/app", app.fallback(inner)).fallback(outer);
        let mut replies = Vec::new();
        for router in [inherited, overridden] {
            for uri in ["/app/", "/app/missing"] {
                replies.push(send(router.clone(), Method::GET, uri).await);
            }
        }
        let expected = [
            (418, "outer"),
            (418, "outer"),
            (404, "inner"),
            (404, "inner"),
        ]
        .map(|(code, body)| (code, None, body.to_owned()));
        assert_eq!(replies, expected);
    }

    #[tokio::test]
    async fn root_post_behavior() {
        let router =
            mount("/app", Router::new().route("/", post(echo))).with_state("configured state");
        let preserved = "configured state|/app/?x=a%2Fb&x=two|/?x=a%2Fb&x=two|payload";
        let cases = [
            (Method::POST, "/app?x=a%2Fb&x=two", 405, ""),
            (Method::POST, "/app/?x=a%2Fb&x=two", 201, preserved),
            (Method::GET, "/app/", 405, ""),
        ];
        let mut replies = Vec::new();
        for (method, uri, ..) in &cases {
            replies.push(send(router.clone(), method.clone(), uri).await);
        }
        assert_eq!(
            replies,
            cases.map(|(_, _, code, body)| (code, None, body.to_owned()))
        );
    }

    async fn send(router: Router, method: Method, uri: &str) -> (u16, Option<HeaderValue>, String) {
        let body = if method == Method::POST {
            "payload"
        } else {
            ""
        };
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::from(body))
            .expect("valid request");
        let response = router.oneshot(request).await.expect("infallible router");
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, 1024).await.expect("test response body");
        (
            parts.status.as_u16(),
            parts.headers.get(LOCATION).cloned(),
            String::from_utf8(body.to_vec()).expect("UTF-8 response"),
        )
    }

    async fn echo(
        State(state): State<&'static str>,
        OriginalUri(original): OriginalUri,
        uri: Uri,
        body: String,
    ) -> (StatusCode, String) {
        (
            StatusCode::CREATED,
            format!("{state}|{original}|{uri}|{body}"),
        )
    }
}

#![cfg(feature = "testing")]

use std::{collections::BTreeMap, error::Error};

use axum::{
    Json, Router,
    body::{Body, to_bytes},
    http::{
        HeaderMap, HeaderValue, Method, Request, StatusCode, Version,
        header::{CONTENT_TYPE, COOKIE, LOCATION, SET_COOKIE},
    },
    response::IntoResponse,
};
use ilek::{Action, RouterExt, action, hx::HX_REQUEST, testing};
use tower::ServiceExt;

#[action("/save")]
#[derive(Debug, PartialEq)]
struct Save {
    name: String,
    tags: Vec<String>,
    note: Option<String>,
}

fn save() -> Save {
    Save {
        name: "Tea & coffee = café + чай".into(),
        tags: vec!["a&b".into(), "x=y".into()],
        note: None,
    }
}

#[tokio::test]
async fn action_round_trips_through_oneshot() {
    async fn handler(form: Save) -> Json<Save> {
        Json(form)
    }

    let app = ilek::mount!(Router::new().action(handler));
    let request = testing::action_request(Request::builder(), save()).unwrap();

    assert_eq!(Save::BASE_PATH, ilek::base_path!());
    assert_eq!(request.uri().path(), format!("{}/save", ilek::base_path!()));

    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(testing::json::<Save>(response).await, save());
}

#[tokio::test]
async fn action_sets_form_fields_and_preserves_builder_context() {
    let request = testing::action_request(
        Request::builder()
            .method(Method::GET)
            .uri("/ignored")
            .version(Version::HTTP_2)
            .header(CONTENT_TYPE, "application/json")
            .header(COOKIE, "session=one")
            .header("x-test", "kept")
            .header(HX_REQUEST, "true")
            .extension(42_u32),
        save(),
    )
    .unwrap();

    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.uri().path(), format!("{}/save", ilek::base_path!()));
    assert_eq!(request.version(), Version::HTTP_2);
    assert_eq!(request.extensions().get::<u32>(), Some(&42));
    assert_eq!(request.headers()[COOKIE], "session=one");
    assert_eq!(request.headers()["x-test"], "kept");
    assert_eq!(request.headers()[HX_REQUEST], "true");
    assert_eq!(request.headers().get_all(CONTENT_TYPE).iter().count(), 1);
    assert_eq!(
        request.headers()[CONTENT_TYPE],
        "application/x-www-form-urlencoded"
    );
    let body = to_bytes(request.into_body(), 1024).await.unwrap();
    assert_eq!(serde_html_form::from_bytes::<Save>(&body).unwrap(), save());
}

#[action("/")]
struct Empty {}

#[tokio::test]
async fn empty_action_has_an_empty_body_and_no_implicit_htmx_headers() {
    let request = testing::action_request(Request::builder(), Empty {}).unwrap();
    assert_eq!(request.uri().path(), format!("{}/", ilek::base_path!()));
    assert!(!request.headers().contains_key(HX_REQUEST));
    assert!(
        to_bytes(request.into_body(), 1024)
            .await
            .unwrap()
            .is_empty()
    );
}

#[test]
fn action_propagates_builder_errors() {
    let error = testing::action_request(
        Request::builder().header("x-invalid", "line\nbreak"),
        Empty {},
    )
    .unwrap_err();
    assert!(matches!(error, testing::RequestError::Http(_)));
    assert!(error.source().is_some());
}

#[action("/nested")]
struct Nested {
    values: BTreeMap<String, String>,
}

#[test]
fn action_returns_form_serialization_errors() {
    let error = testing::action_request(
        Request::builder(),
        Nested {
            values: BTreeMap::from([("key".into(), "value".into())]),
        },
    )
    .unwrap_err();
    assert!(matches!(error, testing::RequestError::FormEncoding(_)));
    assert!(error.source().is_some());
}

#[test]
fn cookie_replay_joins_all_pairs_and_discards_attributes() {
    let response = HeaderMap::from_iter([
        (
            SET_COOKIE,
            HeaderValue::from_static("Session=abc==; Path=/; HttpOnly; Secure; SameSite=Lax"),
        ),
        (
            SET_COOKIE,
            HeaderValue::from_static("csrf=two; Expires=Wed, 21 Oct 2037 07:28:00 GMT"),
        ),
        (LOCATION, HeaderValue::from_static("/after-login")),
    ]);
    let request = testing::with_cookies(
        Request::builder()
            .method(Method::PATCH)
            .uri("/chosen")
            .header(COOKIE, "old=one")
            .header(COOKIE, "old=two")
            .header("x-test", "kept")
            .extension(42_u32),
        &response,
    )
    .unwrap()
    .body(Body::empty())
    .unwrap();

    assert_eq!(request.headers()[COOKIE], "Session=abc==; csrf=two");
    assert_eq!(request.headers().get_all(COOKIE).iter().count(), 1);
    assert_eq!(request.headers()["x-test"], "kept");
    assert_eq!(request.method(), Method::PATCH);
    assert_eq!(request.uri(), "/chosen");
    assert_eq!(request.extensions().get::<u32>(), Some(&42));
    assert!(!request.headers().contains_key(SET_COOKIE));
    assert!(!request.headers().contains_key(LOCATION));
    assert_eq!(response.get_all(SET_COOKIE).iter().count(), 2);
}

#[test]
fn no_response_cookies_leave_existing_request_cookies_alone() {
    let request = testing::with_cookies(
        Request::builder().header(COOKIE, "keep=me"),
        &HeaderMap::new(),
    )
    .unwrap()
    .body(Body::empty())
    .unwrap();
    assert_eq!(request.headers()[COOKIE], "keep=me");
}

#[test]
fn no_response_cookies_dont_add_an_empty_header() {
    let request = testing::with_cookies(Request::builder(), &HeaderMap::new())
        .unwrap()
        .body(Body::empty())
        .unwrap();
    assert!(!request.headers().contains_key(COOKIE));
}

#[test]
fn cookie_replay_preserves_empty_values_without_simulating_deletion() {
    let response =
        HeaderMap::from_iter([(SET_COOKIE, HeaderValue::from_static("session=; Max-Age=0"))]);
    let request = testing::with_cookies(Request::builder(), &response)
        .unwrap()
        .body(Body::empty())
        .unwrap();
    assert_eq!(request.headers()[COOKIE], "session=");
}

macro_rules! invalid_cookie {
    ($name:ident, $value:literal) => {
        #[test]
        fn $name() {
            let response = HeaderMap::from_iter([(SET_COOKIE, HeaderValue::from_static($value))]);
            assert!(testing::with_cookies(Request::builder(), &response).is_err());
        }
    };
}

invalid_cookie!(cookie_without_equals_is_rejected, "session; Path=/");
invalid_cookie!(cookie_without_name_is_rejected, "=secret; Path=/");
invalid_cookie!(invalid_cookie_name_is_rejected, "bad name=secret");
invalid_cookie!(empty_cookie_header_is_rejected, "");

#[test]
fn cookie_replay_doesnt_hide_an_existing_builder_error() {
    let response = HeaderMap::from_iter([(SET_COOKIE, HeaderValue::from_static("session=one"))]);
    let builder = testing::with_cookies(Request::builder().uri("invalid uri"), &response).unwrap();
    assert!(builder.body(Body::empty()).is_err());
}

#[action("/login")]
struct Login {
    username: String,
    password: String,
}

#[tokio::test]
async fn app_owned_login_can_prepare_the_next_action_request() {
    async fn login(form: Login) -> axum::response::Response {
        if form.username != "test@example.com" || form.password != "test" {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        (
            StatusCode::SEE_OTHER,
            HeaderMap::from_iter([
                (
                    SET_COOKIE,
                    HeaderValue::from_static("session=logged-in; Path=/; HttpOnly"),
                ),
                (SET_COOKIE, HeaderValue::from_static("csrf=token; Path=/")),
                (LOCATION, HeaderValue::from_static("/")),
            ]),
        )
            .into_response()
    }
    async fn protected(headers: HeaderMap, form: Save) -> axum::response::Response {
        if headers.get(COOKIE) != Some(&HeaderValue::from_static("session=logged-in; csrf=token")) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        Json(form).into_response()
    }

    let app = ilek::mount!(Router::new().action(login).action(protected));
    let login = app
        .clone()
        .oneshot(
            testing::action_request(
                Request::builder(),
                Login {
                    username: "test@example.com".into(),
                    password: "test".into(),
                },
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::SEE_OTHER);

    let builder = testing::with_cookies(Request::builder(), login.headers()).unwrap();
    let response = app
        .oneshot(testing::action_request(builder, save()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(testing::json::<Save>(response).await, save());
}

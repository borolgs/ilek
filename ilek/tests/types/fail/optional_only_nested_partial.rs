use axum::response::IntoResponse;
use ilek::{HxPartialResponse, maud::html, partial};

fn main() {
    let _ = partial!(Some(partial!("#status" => html! { "saved" }))).into_response();
    let _ = partial!(None::<HxPartialResponse>).into_response();
}

use axum::response::IntoResponse;
use ilek::HxPartial;

fn main() {
    let _ = HxPartial::new().into_response();
}

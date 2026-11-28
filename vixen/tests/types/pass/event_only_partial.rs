use axum::response::IntoResponse;
use vixen::{HxPartial, HxPartialResponse, hx::HxEvent, partial};

fn main() {
    let _ = partial!(HxEvent::new("saved")).into_response();
    let _: HxPartialResponse = HxPartial::new().event("saved");
}

use axum::response::IntoResponse;
use vixen::{
    HxPartial, HxPartialResponse,
    markers::{Empty, Filled, HasMain},
    maud::html,
    partial,
};

fn nested() -> HxPartialResponse {
    partial!("#status" => html! { "saved" })
}

fn main() {
    let _ = partial!(partial!("#status" => html! { "saved" })).into_response();
    let _: HxPartialResponse = HxPartial::new().extend(nested());
    let _: HxPartial<Filled, HasMain> = HxPartial::new().main(html! { "main" }).extend(nested());

    let _: HxPartial<Empty> = partial!(Some(nested()));
    let _: HxPartial<Empty> = partial!(None::<HxPartialResponse>);
    let _ =
        partial!(_ => html! { "main" }, Some(nested()), None::<HxPartialResponse>).into_response();
}

use axum::Router;
use ilek::route;

#[route("/")]
struct Root;

fn main() {
    let _: &'static str = ilek::base_path!();
    let _: Router = ilek::mount!(Router::new());
    let _: String = ilek::href!(Root).to_string();
}

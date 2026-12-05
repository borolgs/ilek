use axum::Router;
use ilek::route;

#[route("/")]
struct Root;

fn main() {
    let _: &'static str = ilek::base_path!();
    let _: Router = ilek::mount!(Router::new());
    let router = Router::<String>::new().with_state(String::new());
    let _: Router = ilek::mount!(router);
    let router = ilek::mount!(Router::<String>::new());
    let _: Router = router.with_state(String::new());
    let _: String = ilek::href!(Root).to_string();
}

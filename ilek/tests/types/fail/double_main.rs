use maud::html;
use ilek::HxPartial;

fn main() {
    let _ = HxPartial::new().main(html! { "one" }).main(html! { "two" });
}

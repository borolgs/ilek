use ilek::fragment;

#[fragment]
fn todo_list() -> ilek::maud::Markup {
    ilek::maud::html! { ul { li { "todo" } } }
}

fn main() {}

use ilek::fragment;

#[fragment("no spaces")]
fn todo_list() -> ilek::maud::Markup {
    ilek::maud::html! { ul id=(Self) {} }
}

fn main() {}

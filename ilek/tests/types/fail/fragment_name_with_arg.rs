use ilek::fragment;

#[fragment("todo", id)]
fn todo(id: u64) -> ilek::maud::Markup {
    ilek::maud::html! { li id=(Self) {} }
}

fn main() {}

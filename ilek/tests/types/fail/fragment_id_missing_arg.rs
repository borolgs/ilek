use ilek::{fragment, id};

#[id]
struct TodoId(u64);

#[fragment(TodoId)]
fn todo() -> ilek::maud::Markup {
    ilek::maud::html! { li id=(Self) {} }
}

fn main() {}

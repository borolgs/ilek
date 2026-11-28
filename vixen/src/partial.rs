use std::marker::PhantomData;

use axum::{
    http::{HeaderValue, StatusCode},
    response::IntoResponse,
};
use maud::{Markup, Render, html};

use crate::{
    Id,
    hx::{HX_RESWAP, HX_TRIGGER, HxEvent, SwapOption, trigger_header},
};

/// An htmx response containing an optional swap for the request target,
/// targeted `<hx-partial>` swaps, and client-side events.
///
/// Most code uses [`partial!`](crate::partial!); `HxPartial` is the builder
/// behind it.
///
/// ```
/// use vixen::{HxPartial, hx::SwapOption, id, maud::html};
///
/// #[id]
/// struct NotesId;
///
/// let response = HxPartial::new()
///     .main(html! { "swapped into the request target" }) // optional
///     .target(NotesId, html! { li { "a note" } })
///     .target_swap("#toaster", SwapOption::BeforeEnd, html! { "saved" });
///
/// assert_eq!(
///     response.render().into_string(),
///     concat!(
///         "swapped into the request target",
///         r##"<hx-partial hx-target="#notes"><li>a note</li></hx-partial>"##,
///         r##"<hx-partial hx-target="#toaster" hx-swap="beforeend">saved</hx-partial>"##,
///     )
/// );
/// ```
///
/// # Type state
///
/// `S` tracks whether content or an event has been added. `M` tracks whether
/// the main body is set. The marker types are exported from
/// [`markers`](crate::markers). Only `HxPartial<Filled, M>` implements
/// `IntoResponse`, and [`main`](HxPartial::main) is available only while `M` is
/// [`NoMain`]. Empty responses and a second main body therefore fail to compile.
///
/// Use [`HxPartialResponse`] when a handler needs a concrete return type for a
/// response with targeted parts or events, but no main body.
pub struct HxPartial<S = Empty, M = NoMain> {
    state: State,
    _state: PhantomData<fn() -> (S, M)>,
}

/// A concrete handler return type for targeted parts or events with no main
/// body. Event-only responses leave the request target untouched.
///
/// A [`Part`] converts directly into this type, so a branch can end in
/// `.into()`:
///
/// ```
/// use vixen::{HxPartialResponse, Part, maud::html};
///
/// fn saved() -> HxPartialResponse {
///     Part::new("#status", html! { "saved" }).into()
/// }
/// ```
///
/// The concrete type for a response with a main body is
/// `HxPartial<Filled, HasMain>`; it is usually returned as `impl IntoResponse`.
pub type HxPartialResponse = HxPartial<Filled>;

/// Type state before any content or event has been added.
pub struct Empty;
/// Type state after content or an event has been added.
pub struct Filled;

/// Type state before the main body has been set.
pub struct NoMain;
/// Type state after the main body has been set.
pub struct HasMain;

struct State {
    main: Option<Markup>,
    parts: Vec<Part>,
    events: Vec<HxEvent>,
    status: StatusCode,
}

/// Markup for one element with a typed id.
///
/// `Fragment<T>` renders as plain markup. In a [`partial!`](crate::partial!)
/// response, it targets its id with an `outerHTML` swap.
/// [`#[fragment]`](macro@crate::fragment) constructs it automatically;
/// [`Fragment::new`] is for markup the attribute can't wrap, such as a method's.
///
/// ```
/// use vixen::{Fragment, id, maud::html, partial};
///
/// #[id]
/// struct TodoId(u32);
///
/// struct Todo {
///     id: u32,
///     title: &'static str,
/// }
///
/// impl Todo {
///     fn view(&self) -> Fragment<TodoId> {
///         let id = TodoId(self.id);
///         Fragment::new(&id, html! { li id=(id) { (self.title) } })
///     }
/// }
///
/// let todo = Todo { id: 7, title: "milk" };
/// assert_eq!(html! { (todo.view()) }.into_string(), r#"<li id="todo-7">milk</li>"#);
/// let todo = Todo { title: "oat milk", ..todo };
/// assert_eq!(
///     partial!(todo.view()).render().into_string(),
///     concat!(
///         r##"<hx-partial hx-target="#todo-7" hx-swap="outerHTML">"##,
///         r#"<li id="todo-7">oat milk</li></hx-partial>"#,
///     )
/// );
/// ```
///
/// A fragment also converts into [`Part`], [`Parts`] or [`Markup`].
pub struct Fragment<T: Id> {
    sel: Selector,
    markup: Markup,
    _id: PhantomData<fn() -> T>,
}

impl<T: Id> Fragment<T> {
    /// Wraps markup whose root element has `id`.
    pub fn new(id: &T, markup: Markup) -> Self {
        Self {
            sel: id.sel(),
            markup,
            _id: PhantomData,
        }
    }
}

impl<T: Id> Render for Fragment<T> {
    fn render_to(&self, buffer: &mut String) {
        buffer.push_str(&self.markup.0);
    }
}

impl<T: Id> From<Fragment<T>> for Part {
    fn from(value: Fragment<T>) -> Self {
        Part::new(value.sel, value.markup).swap(SwapOption::OuterHtml)
    }
}

impl<T: Id> From<Fragment<T>> for Parts {
    fn from(value: Fragment<T>) -> Self {
        Part::from(value).into()
    }
}

impl<T: Id> From<Fragment<T>> for Markup {
    fn from(value: Fragment<T>) -> Self {
        value.markup
    }
}

/// Content for an htmx target, with an optional swap strategy.
pub struct Part {
    target: Selector,
    swap: Option<SwapOption>,
    content: Markup,
}

impl Part {
    /// Creates a part for `target`.
    pub fn new(target: impl Into<Selector>, content: Markup) -> Self {
        Part {
            target: target.into(),
            swap: None,
            content,
        }
    }

    /// Inserts `content` before `target` (`beforebegin`).
    pub fn before_begin(target: impl Into<Selector>, content: impl Into<Markup>) -> Self {
        Self::new(target, content.into()).swap(SwapOption::BeforeBegin)
    }

    /// Inserts `content` before the first child of `target` (`afterbegin`).
    pub fn after_begin(target: impl Into<Selector>, content: impl Into<Markup>) -> Self {
        Self::new(target, content.into()).swap(SwapOption::AfterBegin)
    }

    /// Inserts `content` after the last child of `target` (`beforeend`).
    pub fn before_end(target: impl Into<Selector>, content: impl Into<Markup>) -> Self {
        Self::new(target, content.into()).swap(SwapOption::BeforeEnd)
    }

    /// Inserts `content` after `target` (`afterend`).
    pub fn after_end(target: impl Into<Selector>, content: impl Into<Markup>) -> Self {
        Self::new(target, content.into()).swap(SwapOption::AfterEnd)
    }

    /// Removes `target` (`delete`).
    pub fn delete(target: impl Into<Selector>) -> Self {
        Self::new(target, html! {}).swap(SwapOption::Delete)
    }

    /// Sets the swap strategy.
    pub fn swap(mut self, swap: SwapOption) -> Self {
        self.swap = Some(swap);
        self
    }

    /// Returns the content without its `<hx-partial>` wrapper, for rendering
    /// the same content as part of a full page.
    pub fn render(self) -> Markup {
        self.content
    }
}

impl Render for Part {
    fn render_to(&self, buffer: &mut String) {
        buffer.push_str(&self.content.0);
    }
}

impl IntoResponse for Part {
    fn into_response(self) -> axum::response::Response {
        HxPartial::from(self).into_response()
    }
}

/// A collection of [`Part`]s.
pub struct Parts {
    /// Parts in response order.
    pub parts: Vec<Part>,
}

impl From<Part> for Parts {
    fn from(part: Part) -> Self {
        Self { parts: vec![part] }
    }
}

impl From<Part> for HxPartial<Filled> {
    fn from(part: Part) -> Self {
        HxPartial::new().part(part)
    }
}

impl From<Vec<Part>> for Parts {
    fn from(parts: Vec<Part>) -> Self {
        Self { parts }
    }
}

/// A CSS selector used by `hx-target` and `hx-sync`.
///
/// APIs that target an element accept `impl Into<Selector>`. Strings are kept
/// as written (`"#list"`, `"closest form"`). Types declared with
/// [`#[id]`](macro@crate::id), including ids generated by
/// [`#[fragment]`](macro@crate::fragment), convert to their `#id` selector.
#[derive(Clone)]
pub struct Selector(pub String);

impl From<Selector> for String {
    fn from(value: Selector) -> Self {
        value.0
    }
}

impl<T: Id> From<T> for Selector {
    fn from(id: T) -> Self {
        id.sel()
    }
}

impl From<&str> for Selector {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for Selector {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl Render for Selector {
    fn render_to(&self, buffer: &mut String) {
        self.0.render_to(buffer);
    }
}

impl<S, M> HxPartial<S, M> {
    fn cast<S2, M2>(self) -> HxPartial<S2, M2> {
        HxPartial {
            state: self.state,
            _state: PhantomData,
        }
    }
}

impl HxPartial<Empty, NoMain> {
    /// Creates an empty builder. Add content or an event before returning it.
    pub fn new() -> Self {
        HxPartial {
            state: State {
                main: None,
                parts: Vec::new(),
                events: Vec::new(),
                status: StatusCode::OK,
            },
            _state: PhantomData,
        }
    }
}

impl Default for HxPartial<Empty, NoMain> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> HxPartial<S, NoMain> {
    /// Sets the markup for the request's original target. It is rendered
    /// outside the `<hx-partial>` blocks.
    ///
    /// Omit the main body to leave the requesting element untouched. This
    /// method can only be called once.
    pub fn main(mut self, content: impl Into<Markup>) -> HxPartial<Filled, HasMain> {
        self.state.main = Some(content.into());
        self.cast()
    }
}

impl<S, M> HxPartial<S, M> {
    /// One `<hx-partial>` block, aimed at `target`.
    ///
    /// ```html
    /// <hx-partial hx-target="#notes">...</hx-partial>
    /// ```
    pub fn target(self, target: impl Into<Selector>, content: Markup) -> HxPartial<Filled, M> {
        self.part(Part::new(target, content))
    }

    /// One `<hx-partial>` block, aimed at `target` with the swap spelled out.
    ///
    /// ```html
    /// <hx-partial hx-target="#toast" hx-swap="beforeend">...</hx-partial>
    /// ```
    pub fn target_swap(
        self,
        target: impl Into<Selector>,
        swap: SwapOption,
        content: Markup,
    ) -> HxPartial<Filled, M> {
        self.part(Part::new(target, content).swap(swap))
    }

    /// Adds a preconfigured [`Part`].
    pub fn part(mut self, part: impl Into<Part>) -> HxPartial<Filled, M> {
        self.state.parts.push(part.into());
        self.cast()
    }

    /// Adds a group of response parts.
    pub fn parts(mut self, parts: impl Into<Parts>) -> HxPartial<Filled, M> {
        self.state.parts.extend(parts.into().parts);
        self.cast()
    }

    /// Adds a part, event, or other bare [`partial!`](crate::partial!) entry.
    pub fn entry<E: PartialEntry>(self, entry: E) -> HxPartial<E::State<S>, M> {
        entry.add_to(self)
    }

    /// Adds an event to the response's `HX-Trigger` header.
    ///
    /// Payloads are preserved. Missing data is sent as JSON `null`; this
    /// requires htmx 4.0.1 or later. An event makes the builder returnable even
    /// without markup. Event-only responses have an empty body and set
    /// `HX-Reswap: none` to leave the request target untouched. The status
    /// remains `200 OK` unless explicitly set with [`status`](Self::status).
    ///
    /// ```
    /// use axum::{http::StatusCode, response::IntoResponse};
    /// use vixen::HxPartial;
    ///
    /// let response = HxPartial::new().event("todos:refresh").into_response();
    ///
    /// assert_eq!(response.status(), StatusCode::OK);
    /// assert_eq!(response.headers()["hx-reswap"], "none");
    /// assert_eq!(response.headers()["hx-trigger"], r#"{"todos:refresh":null}"#);
    /// ```
    pub fn event(mut self, event: impl Into<HxEvent>) -> HxPartial<Filled, M> {
        self.state.events.push(event.into());
        self.cast()
    }

    /// Sets the response status; htmx 4 swaps 4xx/5xx too, so an error partial
    /// can carry its status.
    pub fn status(mut self, status: StatusCode) -> Self {
        self.state.status = status;
        self
    }

    /// Appends another response's targeted parts and events in order.
    ///
    /// Keeps this response's main body and status; `other`'s status is ignored.
    pub fn extend(mut self, other: HxPartial<Filled, NoMain>) -> HxPartial<Filled, M> {
        for event in other.state.events {
            self.state.events.push(event);
        }

        for part in other.state.parts {
            self.state.parts.push(part);
        }

        self.cast()
    }
}

impl<M> HxPartial<Filled, M> {
    /// Renders the main body first, followed by one `<hx-partial>` block per
    /// part in insertion order. Converting the value into a response adds the
    /// events to `HX-Trigger`. An event-only response renders as empty markup;
    /// use `IntoResponse` to send its headers and suppress the target swap.
    pub fn render(self) -> Markup {
        html! {
            @if let Some(main) = self.state.main {
                (main)
            }
            @for Part { target, swap, content } in self.state.parts {
                hx-partial hx-target=(target) hx-swap=[swap.map(SwapOption::as_str)] {
                    (content)
                }
            }
        }
    }
}

impl<M> IntoResponse for HxPartial<Filled, M> {
    fn into_response(mut self) -> axum::response::Response {
        let events = std::mem::take(&mut self.state.events);
        let trigger = match trigger_header(events) {
            Ok(trigger) => trigger,
            Err(error) => {
                return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response();
            }
        };
        let event_only =
            trigger.is_some() && self.state.main.is_none() && self.state.parts.is_empty();
        let mut response = (self.state.status, self.render()).into_response();
        if let Some(value) = trigger {
            response.headers_mut().insert(HX_TRIGGER, value);
        }
        if event_only {
            // An empty body alone can clear or delete the request target.
            response
                .headers_mut()
                .insert(HX_RESWAP, HeaderValue::from_static("none"));
        }
        response
    }
}

/// A type accepted by [`partial!`](crate::partial!) without `=>`.
pub trait PartialEntry {
    /// The content state after adding this entry. Use [`Filled`] when the entry
    /// adds content or an event; optional entries and statuses preserve `S`.
    type State<S>;

    /// Adds this entry to a partial response.
    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Self::State<S>, M>;
}

impl PartialEntry for Part {
    type State<S> = Filled;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Filled, M> {
        partial.part(self)
    }
}

impl PartialEntry for Parts {
    type State<S> = Filled;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Filled, M> {
        partial.parts(self)
    }
}

impl PartialEntry for Vec<Part> {
    type State<S> = Filled;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Filled, M> {
        partial.parts(self)
    }
}

impl PartialEntry for Option<Part> {
    type State<S> = S;

    fn add_to<S, M>(self, mut partial: HxPartial<S, M>) -> HxPartial<S, M> {
        partial.state.parts.extend(self);
        partial
    }
}

impl<T: Id> PartialEntry for Fragment<T> {
    type State<S> = Filled;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Filled, M> {
        partial.part(self)
    }
}

impl<T: Id> PartialEntry for Option<Fragment<T>> {
    type State<S> = S;

    fn add_to<S, M>(self, mut partial: HxPartial<S, M>) -> HxPartial<S, M> {
        partial.state.parts.extend(self.map(Part::from));
        partial
    }
}

impl PartialEntry for HxEvent {
    type State<S> = Filled;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Filled, M> {
        partial.event(self)
    }
}

impl PartialEntry for StatusCode {
    type State<S> = S;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<S, M> {
        partial.status(self)
    }
}

impl PartialEntry for Option<StatusCode> {
    type State<S> = S;

    fn add_to<S, M>(self, mut partial: HxPartial<S, M>) -> HxPartial<S, M> {
        if let Some(status) = self {
            partial.state.status = status;
        }
        partial
    }
}

impl PartialEntry for HxPartial<Filled> {
    type State<S> = Filled;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<Filled, M> {
        partial.extend(self)
    }
}

impl PartialEntry for Option<HxPartial<Filled>> {
    type State<S> = S;

    fn add_to<S, M>(self, partial: HxPartial<S, M>) -> HxPartial<S, M> {
        if let Some(other) = self {
            return partial.extend(other).cast();
        }

        partial
    }
}

/// Builds an [`HxPartial`] response.
///
/// Each entry can be:
///
/// - `_ => content` for the main response body;
/// - `target => content` for a targeted swap;
/// - `(target, swap) => content` for a targeted swap with an explicit strategy;
/// - a [`Fragment`](crate::Fragment) for an `outerHTML` swap targeting its
///   element;
/// - a [`Part`], an optional `Part`, or a collection such as [`Parts`] or
///   `Vec<Part>`;
/// - an [`HxEvent`](crate::hx::HxEvent) for the `HX-Trigger` header;
/// - a [`StatusCode`](axum::http::StatusCode), or an optional one, for the
///   response status;
/// - any other type that implements [`PartialEntry`].
///
/// The main body, when present, must come first. At least one entry must add
/// content or an event. Event-only responses send `HX-Trigger` with an empty
/// body and `HX-Reswap: none`, preserving the request target. They default to
/// `200 OK`; an explicit status is kept. An explicit empty main body still
/// follows the request's swap strategy.
///
/// ```
/// use vixen::{
///     Part, fragment,
///     hx::{HxEvent, SwapOption},
///     id,
///     maud::{Markup, html},
///     partial,
/// };
///
/// #[fragment]
/// fn review_list() -> Markup {
///     html! { ul id=(Self) { li { "Sturdy." } } }
/// }
///
/// #[id]
/// struct ShelfCountId;
///
/// fn toast(text: &str) -> Part {
///     Part::before_end("#toaster", html! { (text) })
/// }
///
/// let response = partial!(
///     _ => html! { div.alert { "Thanks!" } },
///     review_list(),
///     ShelfCountId => html! { "12" },
///     ("#reviews", SwapOption::AfterBegin) => html! { li { "Sturdy." } },
///     toast("Saved"),
///     HxEvent::new("reviews:refresh"),
/// );
/// ```
#[macro_export]
macro_rules! partial {
    (@acc $p:expr;) => {
        $p
    };
    (@acc $p:expr; ($target:expr, $swap:expr) => $content:expr $(, $($rest:tt)*)?) => {
        $crate::partial!(@acc $p.target_swap($target, $swap, $content); $($($rest)*)?)
    };
    (@acc $p:expr; $target:expr => $content:expr $(, $($rest:tt)*)?) => {
        $crate::partial!(@acc $p.target($target, $content); $($($rest)*)?)
    };
    (@acc $p:expr; $entry:expr $(, $($rest:tt)*)?) => {
        $crate::partial!(@acc $p.entry($entry); $($($rest)*)?)
    };
    (_ => $main:expr $(, $($rest:tt)*)?) => {
        $crate::partial!(@acc $crate::HxPartial::new().main($main); $($($rest)*)?)
    };
    ($($entry:tt)+) => {
        $crate::partial!(@acc $crate::HxPartial::new(); $($entry)+)
    };
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use serde_json::{Value, json};

    use super::*;

    fn toast() -> Part {
        Part::new("#toaster", html! { "saved" }).swap(SwapOption::BeforeEnd)
    }

    fn rows() -> Markup {
        html! { tr { td { "row" } } }
    }

    fn both() -> Parts {
        vec![Part::new("#rows", rows()), toast()].into()
    }

    fn trigger(response: impl IntoResponse) -> Option<Value> {
        let response = response.into_response();
        let header = response.headers().get("hx-trigger")?;
        Some(serde_json::from_slice(header.as_bytes()).unwrap())
    }

    #[test]
    fn a_bare_part_and_a_targeted_entry_render_in_order() {
        let html = partial!(toast(), "#rows" => rows()).render().into_string();
        assert_eq!(
            html,
            concat!(
                r##"<hx-partial hx-target="#toaster" hx-swap="beforeend">saved</hx-partial>"##,
                r##"<hx-partial hx-target="#rows"><tr><td>row</td></tr></hx-partial>"##,
            )
        );
    }

    #[test]
    fn a_tuple_target_spells_out_the_swap() {
        let html = partial!(("#rows", SwapOption::AfterEnd) => rows())
            .render()
            .into_string();
        assert_eq!(
            html,
            r##"<hx-partial hx-target="#rows" hx-swap="afterend"><tr><td>row</td></tr></hx-partial>"##
        );
    }

    #[test]
    fn constructors_set_the_swap() {
        let html = partial!(
            Part::before_begin("#rows", html! { "1" }),
            Part::after_begin("#rows", html! { "2" }),
            Part::before_end("#rows", html! { "3" }),
            Part::after_end("#rows", html! { "4" }),
            Part::delete("#row-5"),
        )
        .render()
        .into_string();
        assert_eq!(
            html,
            concat!(
                r##"<hx-partial hx-target="#rows" hx-swap="beforebegin">1</hx-partial>"##,
                r##"<hx-partial hx-target="#rows" hx-swap="afterbegin">2</hx-partial>"##,
                r##"<hx-partial hx-target="#rows" hx-swap="beforeend">3</hx-partial>"##,
                r##"<hx-partial hx-target="#rows" hx-swap="afterend">4</hx-partial>"##,
                r##"<hx-partial hx-target="#row-5" hx-swap="delete"></hx-partial>"##,
            )
        );
    }

    #[test]
    fn entries_evaluate_in_order() {
        let mut n = 0;
        let mut next = || {
            n += 1;
            Part::new(format!("#p{n}"), html! {})
        };
        let html = partial!(next(), next()).render().into_string();
        assert_eq!(
            html,
            concat!(
                r##"<hx-partial hx-target="#p1"></hx-partial>"##,
                r##"<hx-partial hx-target="#p2"></hx-partial>"##,
            )
        );
    }

    #[test]
    fn an_absent_part_renders_nothing() {
        let html = partial!(None::<Part>, "#rows" => rows(), Some(toast()))
            .render()
            .into_string();
        assert_eq!(
            html,
            concat!(
                r##"<hx-partial hx-target="#rows"><tr><td>row</td></tr></hx-partial>"##,
                r##"<hx-partial hx-target="#toaster" hx-swap="beforeend">saved</hx-partial>"##,
            )
        );
    }

    #[test]
    fn events_are_sent_with_data() {
        let close = HxEvent {
            name: "dialog:close".to_owned(),
            data: Some(json!({ "id": "m" })),
        };
        let nulled = HxEvent {
            name: "nulled".to_owned(),
            data: Some(Value::Null),
        };
        let response = partial!(close, toast(), HxEvent::new("rows:refresh"), nulled);
        assert_eq!(
            trigger(response),
            Some(json!({ "dialog:close": { "id": "m" }, "rows:refresh": null, "nulled": null }))
        );
    }

    #[tokio::test]
    async fn only_event_only_responses_suppress_swapping() {
        let response = partial!(HxEvent::new("saved")).into_response();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[HX_RESWAP], "none");
        assert_eq!(response.headers()[HX_TRIGGER], r#"{"saved":null}"#);
        assert!(!response.headers().contains_key(crate::hx::HX_RETARGET));
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(body.is_empty());

        for response in [
            partial!(_ => html! {}, HxEvent::new("saved")).into_response(),
            partial!("#status" => html! {}, HxEvent::new("saved")).into_response(),
        ] {
            assert!(!response.headers().contains_key(HX_RESWAP));
        }
    }

    #[test]
    fn a_response_without_events_has_no_trigger() {
        assert_eq!(trigger(partial!(toast())), None);
    }

    #[test]
    fn a_status_entry_sets_the_response_status() {
        let response = partial!(StatusCode::UNPROCESSABLE_ENTITY, toast()).into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn an_optional_status_applies_only_when_present() {
        let none: Option<StatusCode> = None;
        let response = partial!(none, toast()).into_response();
        assert_eq!(response.status(), StatusCode::OK);

        let response = partial!(Some(StatusCode::NOT_FOUND), toast()).into_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn nested_partials_fill_an_empty_builder() {
        let nested = || partial!(StatusCode::CREATED, "#status" => html! { "saved" });
        for response in [partial!(nested()), HxPartial::new().extend(nested())] {
            let response = response.into_response();
            assert_eq!(response.status(), StatusCode::OK);
            let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            assert_eq!(
                body.as_ref(),
                br##"<hx-partial hx-target="#status">saved</hx-partial>"##
            );
        }
    }

    #[tokio::test]
    async fn nested_partials_preserve_outer_response_and_order() {
        let outer = || {
            partial!(
                _ => html! { "main" },
                StatusCode::BAD_REQUEST,
                "#before" => html! { "before" },
                HxEvent::new_with_data("changed", 0).unwrap(),
            )
        };
        let nested = || {
            partial!(
                StatusCode::CREATED,
                "#nested" => html! { "nested" },
                HxEvent::new_with_data("changed", 1).unwrap(),
            )
        };
        for (response, present) in [
            (outer().entry(nested()), true),
            (outer().entry(Some(nested())), true),
            (outer().entry(None::<HxPartialResponse>), false),
        ] {
            let response = response
                .target("#after", html! { "after" })
                .event("after")
                .into_response();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            let events: Value =
                serde_json::from_slice(response.headers()[HX_TRIGGER].as_bytes()).unwrap();
            assert_eq!(
                events,
                json!({ "changed": i32::from(present), "after": null })
            );
            let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            let nested = if present {
                r##"<hx-partial hx-target="#nested">nested</hx-partial>"##
            } else {
                ""
            };
            assert_eq!(
                body.as_ref(),
                format!(
                    concat!(
                        "main",
                        r##"<hx-partial hx-target="#before">before</hx-partial>"##,
                        "{}",
                        r##"<hx-partial hx-target="#after">after</hx-partial>"##,
                    ),
                    nested
                )
                .as_bytes()
            );
        }
    }

    #[test]
    fn parts_spread_in_place() {
        let html = partial!(toast(), both()).render().into_string();
        assert_eq!(
            html,
            concat!(
                r##"<hx-partial hx-target="#toaster" hx-swap="beforeend">saved</hx-partial>"##,
                r##"<hx-partial hx-target="#rows"><tr><td>row</td></tr></hx-partial>"##,
                r##"<hx-partial hx-target="#toaster" hx-swap="beforeend">saved</hx-partial>"##,
            )
        );
    }
}

#![doc = include_str!("../README.md")]
//!
//! ## Quick reference
//!
//! | To | Use |
//! |---|---|
//! | define a page route | [`#[route]`](macro@route) |
//! | define an htmx endpoint and call it from markup | [`#[action]`](macro@action), [`HxAction`], [`SyncStrategy`] |
//! | register pages and actions on a router | [`RouterExt`] |
//! | share an element ID between a page and its responses | [`#[id]`](macro@id), [`Selector`] |
//! | render and replace an element by its typed ID | [`#[fragment]`](macro@fragment), [`Fragment`] |
//! | return main and targeted swaps with response events | [`partial!`], [`HxPartial`], [`Part`], [`Parts`] |
//! | paginate search results on scroll | [`Paged`], [`PagedAction`], [`Page`], [`After`] |
//! | read or replace the page's query string in an action | [`HxCurrentQuery`], [`replace_query`] |
//! | bundle and serve page-local TS and CSS | [`assets!`], [`assets_router!`], and [`build`] in `build.rs` |
//! | resolve a static file to its content-hashed URL | [`asset!`] |
//! | serve the app under a base path | [`Config::base_path`], [`mount!`], [`href!`], [`base_path!`] |
//! | access an extractor anywhere in a request | [`#[derive(ReqCtx)]`](derive@ReqCtx) |
//! | provide HTTP instructions for agents | `ilek::agent::Skill` and `ilek::skill!`, behind the `agent` feature |
//! | render Basecoat toasts, drawers, dialogs and comboboxes | [`ui`], behind the `basecoatui` feature |
//! | build test requests and inspect response bodies | `ilek::testing`, behind the `testing` feature |
//!
//! ## Re-exports
//!
//! ilek re-exports the view-layer crates it builds on so the app can use the
//! same versions:
//!
//! - [`maud`] 0.27, with its `axum` feature, provides `html!` and `Markup`.
//!   Because `html!` expands to `extern crate maud;`, any crate that invokes
//!   it must also depend on `maud` directly.
//! - [`routing`] re-exports `axum_extra::routing` 0.12 for the `TypedPath`
//!   derives used by [`#[route]`](macro@route) and [`#[action]`](macro@action).
//!   Register handlers with [`RouterExt`].
//!
//! [`build`] and [`Config`] come from `ilek-bundler`, the `build.rs`
//! half. To call them, list `ilek` under `[build-dependencies]` as well.
//!
//! The `kit` feature re-exports the SQLite and session helpers from `ilek-kit`
//! as `ilek::db` and `ilek::sessions`. This feature is disabled by default.
//! Enable `testing` alongside `kit` for `ilek::db::reset`; `testing` alone
//! doesn't enable the kit.

#![warn(missing_docs)]

// Lets unit tests use the macros, which emit `::ilek::` paths.
#[cfg(test)]
extern crate self as ilek;

// Public for paths emitted by `assets_router!`.
#[doc(hidden)]
pub mod assets;

mod action;
#[cfg(feature = "agent")]
pub mod agent;
mod base_path;
mod href;
pub mod hx;
mod id;
mod paged;
mod partial;
mod query;
mod router;
#[cfg(feature = "testing")]
pub mod testing;
pub mod ui;
// Keep their docs above. Depending on whether rustdoc inlines a re-export,
// docs here are either hidden or appended to the original item's docs.
pub use axum_extra::routing;
pub use href::{Asset, Href};
pub use id::Id;
pub use ilek_bundler::{Config, build};
#[cfg(feature = "kit")]
pub use ilek_kit::{db, sessions};
pub use maud;
pub use paged::{After, Page, Paged, PagedAction};
pub use query::{HxCurrentQuery, replace_query};

pub use partial::{Fragment, HxPartial, HxPartialResponse, Part, PartialEntry, Parts, Selector};
pub use router::{LastElementIs, RouterExt};

// Docs live on the definitions, where IDE hover finds them.
pub use ilek_macros::{ReqCtx, action, asset, assets, assets_router, fragment, id, route};

pub mod markers {
    //! Type-state markers used by [`HxPartial`](crate::HxPartial).
    //!
    //! `S` tracks whether content or an event has been added; `M` tracks whether
    //! the response has a main body. These states keep empty responses and duplicate main
    //! bodies from compiling. Users do not construct the markers themselves.

    pub use crate::partial::{Empty, Filled, HasMain, NoMain};
}

pub use action::{Action, HxAction, HxSync, SyncStrategy};

#[doc(hidden)]
pub mod __private {
    pub use {serde, serde_json, tokio};

    pub use crate::action::ActionForm;
    pub use crate::base_path::{base_path, mount};
}

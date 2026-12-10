# Changelog

## Unreleased

### Added

- `ilek-kit` crate with a cloneable async SQLite handle, application
  migrations, and a `tower-sessions` store sharing the same connection.
  Available as `ilek::db` and `ilek::sessions` through ilek's opt-in
  `kit` feature.
  `db::migrate` initializes session storage when `sessions` is enabled.
  The crate isn't published yet.
- Session-backed cart in `examples/shop`, with add, quantity update, remove,
  and clear actions.
- Added `testing::action_request` and `testing::with_cookies` for typed form
  POSTs and response-cookie replay, behind the `testing` feature.
- Added the `Action` trait, implemented by `#[action]`, carrying the defining
  app's base path for request construction.

## 0.5.0 - 2026-12-02

The library becomes `ilek`, with `ilek-macros` and `ilek-bundler` as its
companion packages. Build environment variables change from `VIXEN_*`
to `ILEK_*`.

### Added

- All htmx 4 core header constants and `SwapOption::{TextContent, InnerMorph, OuterMorph, OuterSync}` in `hx`.
- `partial!` accepts optional fragments (`Option<Fragment<T>>`), skipping `None`.
- Added event-only `partial!` and `HxPartial` responses with `HX-Reswap: none`
  to preserve the request target; adding an event now produces `Filled`, while
  an empty builder still can't be returned.
- Added `HxPartial::extend` and nested `HxPartial<Filled>` or
  `Option<HxPartial<Filled>>` entries in `partial!`, preserving the outer
  response's main body and status.
- `examples/ilek-preview`: interactive examples running in the browser through
  a WASM-compiled axum router, with Rust source beside the UI and an optional
  animated walkthrough of the code and response swaps.

### Changed

- Replaced `axum-htmx` with ilek's own `hx` module. Kept `SwapOption`,
  `HxEvent`, `HxCurrentUrl`, and `HxReplaceUrl`; removed the other re-exports.
- Requires htmx 4.0.1+; examples use 4.0.2. Event payloads preserve `null`
  instead of replacing it with `{}`.

### Fixed

- Unicode event names and payloads are escaped as ASCII JSON in `HX-Trigger`.

## 0.4.0 - 2026-10-21

### Added

- `Part::{before_begin, after_begin, before_end, after_end, delete}`: a part with that swap.
- `name::sel()` beside `name::slot()` for a `#[fragment]` with a static id.
- `replace_query` to mirror any action's search in the page's query string.
- `HxPartial::status` and `StatusCode` or `Option<StatusCode>` entries in `partial!`: an error partial with its status, which htmx 4 still swaps.
- `agent::Skill` and `agent::SKILL` behind the `agent` feature: curl instructions for agents, embedded with `.script()` or served at `/llms.txt` with `.router()`; `.index()` adds a page's actions, `.name()`, `.description()` and `.rewrite()` adjust the text.
- `skill!` and `Name::skill()` from `#[action]`: an action index, one `POST /path {field?: Type, ..}` line per action, with the values of a `strum::VariantNames` enum, `[]` for `Vec<T>`, `cursor` for the `#[cursor]` field and the first line of the struct's doc comment as what the action returns. Debug builds panic when serde rejects a listed value.
- The agent skill at `/llms.txt` in `examples/todos`, `examples/backlog` and `examples/shop`.

### Changed

- `Paged::replace_url(&search)` drops the `href` argument and writes a relative `?query`.
- `Paged` pages start with an HTML comment naming the row count and the next page's `hx-action`, for agents.
- `#[action]` reads a POST without a content type as a form: `curl -X POST` with no data is an empty form, not a 415.

## 0.3.0 - 2026-10-10

### Added

- `#[id]` on a one-field tuple struct: a dynamic id, `TodoId(7)` is `todo-7`.
- `#[fragment(CartId)]` and `#[fragment(TodoId(todo.id))]`: a fragment with an existing `#[id]` struct, static or dynamic.
- `ui::basecoatui::Combobox`, with client-side filtering or server-side search.
- `Paged` for cursor-based pagination on scroll.
- `#[cursor]` to derive `PagedAction` from an optional `#[action]` field.
- `Paged::table::<COLS>()` for Basecoat table bodies.
- `Paged::replace_url` to mirror the search in the browser URL.
- `After<I>` and `Page::from_rows` helpers for keyset pagination.
- `Page::map` for converting page items without changing the cursor.
- `HxCurrentQuery` to read the page's query string from `HX-Current-URL`.
- `HxAction::vals` for merging serializable values into `hx-vals`.
- `#[derive(ReqCtx)]` for request-local access to an axum extractor.
- A `testing` feature with response body helpers.
- `maybe_<field>(Option<T>)` setters on `#[action]` builders.
- `partial!` accepts `HxEvent` entries, using `{}` for missing payloads to work around htmx 4.0.0's null-detail bug.
- `partial!` accepts optional parts (`Option<Part>`).
- `HxPartial::event` and `HxPartial::entry`, the builder methods behind those entries.
- `Dialog::cancel` and `Drawer::cancel`, an `onclick` script for a close button.
- `examples/shop`, demonstrating `Paged`, `Combobox` and `ReqCtx`.
- `examples/backlog`, demonstrating inline editing, a sortable `Paged` table and `HxCurrentQuery`.

### Changed

- `Id::sel(&self)` replaces the `ID` and `SEL` consts, which `#[id]` types lose too.
- `Fragment::new` takes the id: `Fragment::new(&id, markup)`.
- `Selector` renders escaped.
- Bare `partial!` entries now use `PartialEntry` rather than implicit `Into<Parts>` conversions.
- `#[action]` no longer accepts Serde field renaming.

### Fixed

- Empty `Drawer` and `Dialog` slots on close to prevent stale form values.

## 0.2.0 - 2026-09-27

### Added

- Base-path support through `Config::base_path` or `VIXEN_BASE_PATH`, with
  `base_path!`, `mount!`, `href!` and `HxAction::base`.
- Prefix handling for URLs rendered by `#[action]`, `assets!` and `#[route]`.
- A base-path example in `examples/config`.
- `VIXEN_<FIELD>` environment defaults for every `Config` field.
- `asset!` for compile-time-checked URLs to static files with hashed names,
  picked up by `Config::static_glob`.
- `RouterExt::{view, action}` register routes from the first and last handler
  arguments.

### Changed

- Renamed `#[view_path]` to `#[route]`.
- Re-exported `build` and `Config` at the `vixen` crate root instead of under
  `vixen::bundler`; `build` now takes `Config` by value.
- `assets!()` now expands to `Markup`.
- New `Config` fields break struct literals without `..Default::default()`.

## 0.1.2 - 2026-09-26

### Added

- `basecoatui` feature: `vixen::ui::basecoatui` with `Toaster`, `Drawer` and `Dialog`.
- `#[fragment]` exposes `<name>::slot()`, an empty placeholder to swap into later.
- `partial!` accepts `(target, swap) => content`.

### Changed

- `HxPartial::main` and `HxPartial::part` take `impl Into<Markup>` / `impl Into<Part>`.
- `Fragment` converts into `Markup` instead of `HxPartialResponse`.

## 0.1.1 - 2026-09-24

### Added

- `#[fragment]`: markup that works both inline and as a `partial!` part.
- `Id` trait for `#[id]` types.
- `examples/components`.

## 0.1.0 - 2026-09-22

Initial release.

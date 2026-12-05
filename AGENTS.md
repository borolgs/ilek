# ilek

An axum-based library for rapid web development, currently scoped to the **view
layer**: axum + maud + htmx. A thin glue layer over the `axum-*` ecosystem —
experimental, opinionated, and still moving.

Cargo workspace, resolver 3, edition 2024, stable toolchain, MSRV 1.97.
syn is **3.x**.

The packages are `ilek`, `ilek-macros`, and `ilek-bundler` (what `-p`
takes). Cargo names their crates `ilek`, `ilek_macros`, and `ilek_bundler`.
Macros emit `::ilek::` paths, so consumers must use the dependency name `ilek`.

## Tooling

Use mise tasks; see `README.md#development` for first-time setup.
`mise run check` matches CI; `mise run fmt` applies formatting and safe Biome
fixes. Run individual checks with `mise run lint`, `mise run test`, or
`mise run check:wasm`. Use `mise exec -- <command>` for ad hoc commands.
Keep tool pins in `mise.toml`, except Rust's version, components, and targets
in `rust-toolchain.toml`; mise reads that file. Regenerate `mise.lock` with
`mise lock` after changing pins.

## Layout

- `site/` — the Zola site with an embedded WASM preview.
  Build and preview commands: `site/AGENTS.md`.
- `ilek/` — the facade crate. Its own types (`HxPartial`, `HxAction`, …) and
  the macros sit at the root. `ilek::hx` owns the htmx 4 header constants
  and the types ilek uses; it doesn't add `Vary` automatically. The facade re-exports
  `ilek::maud`, `axum_extra::routing` as `ilek::routing`, and
  `ilek_bundler::{build, Config}`. Use htmx 4.0.1+ (examples pin 4.0.2).
  Runtime support for the macros lives here
  (`action`, `fragment`, `partial`, `assets`, `base_path`); `agent` is the skill
  an agent needs to drive the app with curl: `Skill`, `SKILL` and `skill!`.
  Features: `agent` for `ilek::agent` and `Name::skill()`, `basecoatui` for
  `ilek::ui::basecoatui`, `testing` for `ilek::testing`.
- `ilek-macros/` — proc macros: `#[action]`, `#[route]`, `#[id]`,
  `#[fragment]`, `#[derive(ReqCtx)]`, `assets!`, `asset!`, `assets_router!`.
  Its `agent` feature is a passthrough from ilek's, since a proc macro cannot
  see the facade's features; `#[action]` emits `Name::skill()` with it.
- `ilek-bundler/` — the `build.rs` helper behind `ilek::{build, Config}`.
  Apps also list `ilek` under `[build-dependencies]`. It runs Bun over
  per-page entry points and passes `ILEK_MANIFEST` to rustc, plus
  `ILEK_BASE_PATH` when `Config::base_path` is set.
- `examples/todos/` — a small app: a todo list in `pages/todos/mod.rs` with
  its `index.ts` beside it, and the agent skill at `/llms.txt`.
  `mise run dev todos` → <http://127.0.0.1:4001/>.
- `examples/counter/` — the smallest app: a counter in one `main.rs` with
  `index.ts` and `index.css` beside it; `build.rs` points `entry_glob` at
  `src/index.ts`. `mise run dev counter` → <http://127.0.0.1:4002/>.
- `examples/config/` — demonstrates `Config::base_path`, `ilek::mount!` and
  `asset!`.
  `mise run dev config` → <http://127.0.0.1:4004/config/>.
- `examples/components/` — the `basecoatui` toaster, drawer and dialog.
  `mise run dev components` → <http://127.0.0.1:4003/>.
- `examples/shop/` — a catalog plus product and material admin pages over
  in-memory SQLite, demonstrating `Paged`, `Combobox`, `ReqCtx` and a three-page
  agent skill at `/llms.txt`.
  `mise run dev shop` → <http://127.0.0.1:4005/>.
- `examples/backlog/` — a one-page issue tracker over in-memory SQLite,
  demonstrating inline cell editing, a sortable `Paged` table,
  `HxCurrentQuery` and the agent skill at `/llms.txt`.
  `mise run dev backlog` → <http://127.0.0.1:4006/>.

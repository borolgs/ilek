# config

A ilek app served under a base path, `/config`.

Requires Rust and Bun. Run from the repository root:

```bash
bun install --frozen-lockfile
cargo run -p config   # http://127.0.0.1:4004/config/
```

## What it shows

- `base_path: "/config"` in `build.rs`. Without that override,
  `Config::default()` reads `ILEK_BASE_PATH`.
- `ilek::mount!(router)` serves `/config/` and redirects `/config` there.
  Routes stay unprefixed.
- `Ping::action()`, `assets!()`, `asset!("./assets/ship.png")` and
  `a href=(HomePath)` all render `/config/…` URLs. `href!(HomePath)` does the
  same outside markup, e.g. for `Redirect::to`.

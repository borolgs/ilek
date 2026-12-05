# ilek

Rapid server-driven UI development with axum and htmx. A concise, typed Rust API
with full access to htmx and modern frontend tools.

[Website](https://borolgs.github.io/ilek/) · [API reference](https://docs.rs/ilek/latest/ilek/)

[![Try the interactive ilek demo](https://borolgs.github.io/ilek/demo.gif)](https://borolgs.github.io/ilek/#try-it-out)
[Try the interactive demo](https://borolgs.github.io/ilek/#try-it-out)

## The ideas behind ilek

1. **Views are rendered right in the handlers.** Write HTML in Rust with
   [maud](https://github.com/lambda-fairy/maud).
    - ilek provides two helper macros: [`#[id]`][id] and [`#[fragment]`][fragment].
    - Optional [Basecoat](#basecoat) components are available under
      `ilek::ui::basecoatui` with the `basecoatui` feature.

2. **htmx 4 handles frontend interactivity.** ilek adds two basic
   abstractions:
    - [`#[action]`][action] uses one type for the route, its form fields, and
      the markup that calls it.
    - [`partial!`][partial] combines a main swap, targeted parts, and
      client-side events in one response.

3. **TS and CSS live next to the page they belong to.** Server-driven UI
   shouldn't mean managing frontend assets by hand.
    - [`ilek::build`][build] finds the entry points, bundles their TS and CSS
      with Bun, and passes the asset manifest to Rust.
    - [`assets!`][assets] emits the `<script>` and `<link>` tags for the current
      page.
    - [`asset!`][asset] resolves page-local static files to content-hashed URLs.
    - [`assets_router!`][assets_router] embeds the bundled files in the binary
      and returns an axum router that serves them.

   Bun is needed to build the app, not to run it.

The first two ideas fit in one file:

```rust
use std::sync::atomic::{AtomicI64, Ordering};

use axum::{Router, response::IntoResponse};
use ilek::{
    RouterExt, action, fragment,
    maud::{Markup, html},
    partial, route,
};

static COUNT: AtomicI64 = AtomicI64::new(0);

#[route("/")]
struct HomePath;

async fn home(_: HomePath) -> Markup {
    let count = COUNT.load(Ordering::Relaxed);
    html! {
        (heading(count))
        button hx-action=(Add::action().by(-1)) { "−" }
        (counter(count))
        button hx-action=(Add::action().by(1)) { "+" }
    }
}

#[action("/add")]
struct Add {
    by: i64,
}

async fn add(Add { by }: Add) -> impl IntoResponse {
    let count = COUNT.fetch_add(by, Ordering::Relaxed) + by;

    partial! {
        counter(count),
        heading(count),
    }
}

#[fragment]
fn heading(count: i64) -> Markup {
    let title = match count {
        0 => "Zero",
        n if n % 2 == 0 => "Even",
        _ => "Odd",
    };
    html! { h1 id=(Self) { (title) } }
}

#[fragment]
fn counter(count: i64) -> Markup {
    html! { output id=(Self) { (count) } }
}

fn router() -> Router {
    Router::new().view(home).action(add)
}
```

`Add` is both a route and a form extractor. `Add::action()` renders the htmx
attributes used by the buttons; [`.action(add)`][router-ext] registers the
handler. A `#[fragment]` renders its element in page markup and an `outerHTML`
update in `partial!`.
[`examples/counter`][counter] adds surrounding page markup and bundles htmx.

## Installation

Add ilek together with the crates its macros need to resolve in the calling
crate:

```toml
[dependencies]
ilek = "0.5"
axum = "0.8"
axum-extra = "0.12"
maud = "0.27"

[build-dependencies]
ilek = "0.5"  # only for build.rs below
```

### Page-local assets

[Bun](https://bun.sh) must be on `PATH` while the app builds.

```bash
bun init
bun add htmx.org@4
```

```rust,ignore
// build.rs
fn main() {
    ilek::build(ilek::Config::default());
}
```

By default, [`build`][build] bundles every `src/pages/**/{page,index}.ts`, so a page is a
directory:

```text
src/pages/todos/
├── mod.rs      # handlers
├── index.ts    # import 'htmx.org'; import './index.css';
├── index.css
└── assets/     # files referenced by asset!
```

```rust,ignore
// src/pages/todos/mod.rs — <script> and <link> for the entry next to this file
head { (ilek::assets!()) }

// src/pages/todos/mod.rs — content-hashed URL for a nearby file
img src=(ilek::asset!("./assets/logo.svg"));

// src/main.rs — serves the bundle from the binary under /assets/
Router::new().merge(pages::todos::router()).merge(ilek::assets_router!())
```

### Config

[`Config`][config] controls bundling. `Config::default()` reads
`ILEK_<FIELD>` variables from the build environment.

| Field | Default | Purpose |
|---|---|---|
| `base_path` | none | URL prefix |
| `bun_cmd` | `bun` | Bun executable |
| `root` | `src` | prefix stripped from entry paths |
| `entry_glob` | `src/pages/**/{page,index}.ts` | input files |
| `static_glob` | `src/**/assets/**/*.{svg,png,jpg,jpeg,gif,webp,avif,ico}` | files copied for `asset!` |
| `assets_prefix` | `assets` | bundle directory and URL |
| `config` | `build.ts` | Bun config |

```rust,ignore
// build.rs
fn main() {
    ilek::build(ilek::Config {
        entry_glob: "src/index.ts".into(),
        ..Default::default()
    });
}
```

The default `build.ts`, next to `Cargo.toml`, exports `Bun.build` options or a
function returning them. Use it for plugins, `define` and extra `entrypoints`;
ilek owns `root`, `outdir`, `metafile` and `naming`. Leave `publicPath` unset.

Set `base_path` to `"/app"`, keep routes unprefixed, and wrap the router in
`ilek::mount!`. The root is `/app/`; `/app` redirects there. Route, action,
and asset macros prefix their URLs; use [`href!`][href] for string contexts.
See [`examples/config`][config-example].

### Basecoat

Enable `basecoatui` to render [Basecoat](https://basecoatui.com) components
from Rust:

```toml
[dependencies]
ilek = { version = "0.5", features = ["basecoatui"] }
```

The components use the `basecoat-css` npm package and Tailwind:

```bash
bun add basecoat-css
bun add -d tailwindcss bun-plugin-tailwind
```

Enable Tailwind in [`build.ts`](#config):

```ts
// build.ts
import tailwind from 'bun-plugin-tailwind';

export default { entrypoints: [], plugins: [tailwind] };
```

Import the styles from the page's CSS:

```css
/* src/pages/index.css */
@import "tailwindcss";
@import "basecoat-css";
@source "../";
```

Load htmx, the Basecoat scripts, and that stylesheet from the page entry:

```ts
// src/pages/index.ts
import 'htmx.org';
import 'basecoat-css/basecoat';
import 'basecoat-css/toast';
import './index.css';
```

Place `HEAD` before the page's assets and render one `Toaster` shell in the
body. An action can return a toast alongside other partial updates:

```rust,ignore
use ilek::ui::basecoatui::{HEAD, Toaster};

const TOASTER: Toaster = Toaster::new();

async fn home(_: HomePath) -> Markup {
    html! {
        head { (HEAD) (ilek::assets!()) }
        body {
            (counter(0))
            button hx-action=(Add::action().by(1)) { "+" }
            (TOASTER.shell())
        }
    }
}

async fn add(Add { by }: Add) -> impl IntoResponse {
    let count = COUNT.fetch_add(by, Ordering::Relaxed) + by;

    partial! {
        counter(count),
        TOASTER.success("Added", format!("Now at {count}.")),
    }
}
```

See [`examples/components`][components] for the complete setup.

### Agents

> [!WARNING]
> Agent support is a very early proof of concept, still taking shape.
> Expect the API and approach to change.

With the `agent` feature, agents can use the app with curl. They call the same
endpoints as htmx and read the HTML responses:

```toml
[dependencies]
ilek = { version = "0.5", features = ["agent"] }
```

[`Skill`][skill] contains instructions for reading responses and calling
actions, plus notes about your app. Each page lists its actions with
[`skill!`][skill-macro]; the root adds them with one `.index()` per page,
embeds the text in every page head and serves it at `/llms.txt`:

```rust,ignore
// src/pages/todos/mod.rs — the page lists its actions
pub fn actions() -> String {
    ilek::skill![SearchTodos, AddTodo, ToggleTodo]
}

// src/main.rs — the app note and the index
static SKILL: LazyLock<Skill> = LazyLock::new(|| {
    Skill::new("A todo list on one page at GET /. No login.")
        .index(pages::todos::actions())
});

Router::new()
    .merge(pages::todos::router())
    .merge(SKILL.router()) // GET /llms.txt

// src/pages/todos/mod.rs — inside the page handler, beside index.ts
crate::shared::layout(ilek::assets!(), content)

// src/shared.rs — every page head carries the skill
pub fn layout(assets: Markup, content: Markup) -> Markup {
    html! {
        html {
            head { (crate::SKILL.script()) (assets) }
            body { (content) }
        }
    }
}
```

`assets!()` resolves assets relative to its Rust source file, so the call stays
with the page rather than in the shared layout.

The index lists each action's route and form fields, then the first line of the
struct's doc comment as what it returns: `?` marks optional fields,
`[]` marks repeated values, and `cursor` marks pagination fields. Enums with
`strum::VariantNames` list their allowed values; debug builds panic when serde
rejects one, so `#[strum(serialize_all)]` must match `#[serde(rename_all)]`.

Use `.name()` and `.description()` to set the frontmatter for a saved `SKILL.md`,
or `.rewrite()` to edit the generated text.

#### Example prompt

With [`examples/todos`][todos] running (`mise run dev todos`), give an agent
with shell access a task and the instructions URL:

```text
Read http://127.0.0.1:4001/llms.txt and use curl to work with the app.
Add a high-priority todo called "Review the agent docs", then mark it done.
Check that it appears in the completed list.
```

See [`examples/todos`][todos] and [`examples/backlog`][backlog] for complete apps
with agent instructions.

## htmx 4 compatibility

ilek requires htmx **4.0.1 or later**.

## Crates

| crate | what |
|---|---|
| [`ilek`][ilek] | the facade crate, imported as `ilek` — provides `hx` for htmx 4 headers and types; re-exports `maud`, `axum_extra::routing`, the bundler's `build` and `Config`, plus the macros |
| [`ilek-macros`][ilek-macros] | [`#[action]`][action], [`#[route]`][route], [`#[id]`][id], [`#[fragment]`][fragment], [`#[derive(ReqCtx)]`][req-ctx], [`assets!`][assets], [`asset!`][asset], [`assets_router!`][assets_router] |
| [`ilek-bundler`][ilek-bundler] | the `build.rs` helper behind `ilek::build` and `ilek::Config`; bundles per-page TS and CSS with Bun and copies static files under hashed names |

## Development

```bash
# https://mise.jdx.dev/getting-started.html
curl -fsSL https://mise.run | sh

mise trust
mise install --locked
mise run setup

mise tasks                  # list commands
mise run fmt                # format Rust; format and safely fix frontend files
mise run lint               # Rust formatting, native Clippy, Biome, TypeScript
mise run test               # Rust tests, doctests, and Bun tests
mise run check              # all CI checks, including WASM and API docs
mise run build              # native workspace
mise run dev backlog        # http://127.0.0.1:4006/
mise run preview:serve      # standalone WASM demo: http://127.0.0.1:4007/
mise run site:serve         # documentation site: http://127.0.0.1:1111/
```

## Examples

[`examples/counter`][counter] — a counter in one `main.rs` that fits on a
screen, with its `index.ts` and `index.css` beside it. Start here.

[`examples/todos`][todos] — a todo list on one page: every macro once, a
search kept in the URL, and a per-page `index.ts`.

[`examples/components`][components] — the `basecoatui` toaster, drawer and
dialog, styled with Tailwind.

[`examples/config`][config-example] — demonstrates `Config::base_path`,
`mount!`, and prefixed action, asset, and page links.

[`examples/shop`][shop] — a catalog and two admin pages over in-memory SQLite,
with cursor-paginated [`Paged`][paged] lists, client-filtered and
server-searched comboboxes, and request-local database access through `ReqCtx`.

[`examples/backlog`][backlog] — a one-page issue tracker over in-memory SQLite,
with inline cell editing, a sortable [`Paged`][paged] table, bulk actions,
undoable deletes, and an agent skill at `/llms.txt`.

```bash
mise run dev counter       # http://127.0.0.1:4002/
mise run dev todos         # http://127.0.0.1:4001/
mise run dev components    # http://127.0.0.1:4003/
mise run dev config        # http://127.0.0.1:4004/config/
mise run dev shop          # http://127.0.0.1:4005/
mise run dev backlog       # http://127.0.0.1:4006/
```

[action]: https://docs.rs/ilek/latest/ilek/attr.action.html
[route]: https://docs.rs/ilek/latest/ilek/attr.route.html
[router-ext]: https://docs.rs/ilek/latest/ilek/trait.RouterExt.html
[id]: https://docs.rs/ilek/latest/ilek/attr.id.html
[fragment]: https://docs.rs/ilek/latest/ilek/attr.fragment.html
[partial]: https://docs.rs/ilek/latest/ilek/macro.partial.html
[paged]: https://docs.rs/ilek/latest/ilek/struct.Paged.html
[req-ctx]: https://docs.rs/ilek/latest/ilek/derive.ReqCtx.html
[assets]: https://docs.rs/ilek/latest/ilek/macro.assets.html
[asset]: https://docs.rs/ilek/latest/ilek/macro.asset.html
[assets_router]: https://docs.rs/ilek/latest/ilek/macro.assets_router.html
[href]: https://docs.rs/ilek/latest/ilek/macro.href.html
[build]: https://docs.rs/ilek/latest/ilek/fn.build.html
[config]: https://docs.rs/ilek/latest/ilek/struct.Config.html
[skill]: https://docs.rs/ilek/latest/ilek/agent/struct.Skill.html
[skill-macro]: https://docs.rs/ilek/latest/ilek/macro.skill.html
[ilek]: https://docs.rs/ilek/latest/ilek/
[ilek-macros]: https://docs.rs/ilek-macros/latest/ilek_macros/
[ilek-bundler]: https://docs.rs/ilek-bundler/latest/ilek_bundler/
[counter]: https://github.com/borolgs/ilek/tree/main/examples/counter
[todos]: https://github.com/borolgs/ilek/tree/main/examples/todos
[components]: https://github.com/borolgs/ilek/tree/main/examples/components
[config-example]: https://github.com/borolgs/ilek/tree/main/examples/config
[shop]: https://github.com/borolgs/ilek/tree/main/examples/shop
[backlog]: https://github.com/borolgs/ilek/tree/main/examples/backlog

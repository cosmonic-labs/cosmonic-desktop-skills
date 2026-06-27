# Recipes — copy-paste skeletons for a Rust HTTP component

Everything here builds clean to `wasm32-wasip2` and matches the conventions used across the existing
Desktop apps. **Copy these instead of reading an existing project to re-derive the idioms.** For a
ready-made starting point, `cp -r assets/skeletons/rust-http <abs>/<project-name>` and edit.

Jump to: [project files](#1-project-files) · [strict lints](#2-the-strict-lints-read-before-writing-code)
· [HTTP skeleton](#3-minimal-http-server-skeleton) · [outbound HTTP](#4-calling-an-external-api-outbound-http)
· [date math](#5-date-math-no-chrono) · [Workload manifests](#6-the-two-canonical-workload-manifests)
· [crates](#7-crates-that-build-to-wasm32-wasip2)

---

## 1. Project files

A Path-B Rust HTTP project is exactly these five files (plus generated `Cargo.lock` / `wkg.lock`):

```
<project>/
  Cargo.toml
  .wash/config.yaml
  wit/world.wit
  src/lib.rs
  src/index.html        # only if you serve a UI
```

**`Cargo.toml`** — the canonical strict shape (the `[workspace.lints]` block is load-bearing; see §2):

```toml
[package]
name = "my-app"          # crate name; underscores in the .wasm filename
edition = "2024"
version = "0.1.0"

[lints]
workspace = true

[workspace]

[workspace.lints.rust]
warnings = "deny"
unsafe_code = "deny"

[workspace.lints.clippy]
unwrap_used = 'deny'
expect_used = 'deny'
panic = 'deny'
indexing_slicing = 'deny'

[lib]
crate-type = ["cdylib"]

[dependencies]
wstd = "0.6"
# serde_json = "1"      # add for JSON
# urlencoding = "2"     # add for query/URL decoding

[profile.release]       # smaller artifacts
lto = true
opt-level = "s"
strip = true
```

**`.wash/config.yaml`** — note `component_path` uses the crate name with **underscores**:

```yaml
build:
  command: cargo build --target wasm32-wasip2 --release
  component_path: target/wasm32-wasip2/release/my_app.wasm
```

**`wit/world.wit`** — an HTTP server that uses `wstd`'s `#[http_server]` macro needs an **empty
world**; the macro wires `wasi:http/incoming-handler` for you:

```wit
package wasmcloud:myapp;

// wasi:http/incoming-handler is exported via wstd's #[http_server] proc macro,
// so it does not appear explicitly here.
world myapp {
}
```

(If you instead hand-write `wit_bindgen` bindings, declare the exports/imports explicitly — see the
`http-kv-handler` row in `templates.md`.)

---

## 2. The strict lints (read before writing code)

The `Cargo.toml` above **denies** `unwrap`, `expect`, `panic`, and `indexing_slicing`, and treats all
warnings as errors. This is deliberate — a panicking component returns a 500 with no useful message.
Write to satisfy these from the start or `wash build` fails:

| Don't | Do |
|---|---|
| `vec[i]`, `&s[a..b]` | `vec.get(i)` / `s.get(a..b)` (returns `Option`), or iterate |
| `opt.unwrap()`, `res.unwrap()` | `let Some(x) = opt else { return ... }`, `?`, `.unwrap_or(default)`, `.map_or(...)` |
| `.expect("msg")` | same as above |
| `panic!`, `todo!`, `unreachable!` | return an error `Response` / `Result::Err` |
| array index in a loop | `.iter().enumerate()`, `.zip()`, `.find_map()` |

`a.get(i)` on a `Vec`/slice is a **method** returning `Option` — that's allowed; only the `[]`
operator is denied. `serde_json::Value::get("key")` is likewise fine.

---

## 3. Minimal HTTP server skeleton

Routing, a static page, and reusable `text()` / `json_error()` helpers. This is the 80% case.

```rust
use wstd::http::{Body, Request, Response, StatusCode};

#[wstd::http_server]
async fn main(req: Request<Body>) -> Result<Response<Body>, wstd::http::Error> {
    match req.uri().path() {
        "/" => Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/html; charset=utf-8")
            .body(INDEX_HTML.into())
            .map_err(Into::into),
        "/api/hello" => text(StatusCode::OK, "hello\n"),
        _ => text(StatusCode::NOT_FOUND, "not found\n"),
    }
}

fn text(status: StatusCode, msg: &str) -> Result<Response<Body>, wstd::http::Error> {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .body(msg.to_string().into())
        .map_err(Into::into)
}

/// JSON error helper (needs `serde_json`). Never panics, so it's safe in any branch.
fn json_error(status: StatusCode, msg: &str) -> Response<Body> {
    let body = serde_json::json!({ "error": msg }).to_string();
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

const INDEX_HTML: &str = include_str!("index.html");   // drop the `const`/include if no UI
```

**Read a query parameter** (URL-decoded; needs `urlencoding`):

```rust
fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        let k = parts.next()?;
        if k == key {
            let raw = parts.next().unwrap_or("");
            return Some(
                urlencoding::decode(raw).map(|c| c.into_owned()).unwrap_or_else(|_| raw.to_string()),
            );
        }
    }
    None
}
// usage: let q = req.uri().query().unwrap_or(""); let name = query_param(q, "name");
```

---

## 4. Calling an external API (outbound HTTP)

Three things are required and easy to forget:

1. Add the **`outgoing-handler`** host interface to the Workload (§6, egress variant).
2. List every host you call in **`localResources.allowedHosts`** — egress is **deny-by-default**.
3. Use `wstd::http::Client`.

```rust
use wstd::http::{Body, Client, Request};

/// GET `url` and parse the body as JSON. Returns a string error instead of panicking.
async fn get_json(client: &Client, url: &str) -> Result<serde_json::Value, String> {
    let request = Request::get(url).body(Body::empty()).map_err(|e| e.to_string())?;
    let response = client.send(request).await.map_err(|e| e.to_string())?;
    let (parts, mut body) = response.into_parts();
    let bytes = body.contents().await.map_err(|e| e.to_string())?.to_vec();
    if !parts.status.is_success() {
        return Err(format!("upstream HTTP {}", parts.status.as_u16()));
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

// let client = Client::new();
// let data = get_json(&client, "https://api.example.com/v1/thing").await?;
```

**Common free, no-key APIs** (and the exact `allowedHosts` entry):

| Need | URL pattern | `allowedHosts` entry | Notes |
|---|---|---|---|
| US ZIP → lat/lon | `https://api.zippopotam.us/us/{zip}` | `https://api.zippopotam.us` | lat/lon come back as **strings** — `.parse::<f64>()` |
| City → lat/lon | `https://geocoding-api.open-meteo.com/v1/search?name={q}&count=1` | `https://geocoding-api.open-meteo.com` | results under `.results[0]` |
| Weather forecast | `https://api.open-meteo.com/v1/forecast?latitude=&longitude=&hourly=...` | `https://api.open-meteo.com` | forecast horizon ≈ **16 days**; `timezone=auto` returns local times |

---

## 5. Date math (no `chrono`)

`chrono` is heavy and unnecessary. For calendar arithmetic use Howard Hinnant's algorithms (copy this
into `src/` only when you need it — with `warnings = "deny"`, don't carry unused code):

```rust
/// Days since the Unix epoch (1970-01-01) for a Gregorian date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
/// Inverse -> (year, month, day).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}
```
Get "today" from `std::time::SystemTime::now()` → `duration_since(UNIX_EPOCH)` → `secs.div_euclid(86400)`.

---

## 6. The two canonical Workload manifests

`cosmonic_apply_workload` takes a **flat `Workload` JSON object** — top-level `spec.components` and
`spec.hostInterfaces`. It does **not** accept the `spec.template.spec` nesting of a
`WorkloadDeployment` (that fails with `missing field 'components'`). The host naming rule:

> `config.host: <name>.localhost.cosmonic.sh`  →  reachable at  `http://<name>.localhost.cosmonic.sh:8200/`

Local unsigned images need the `desktop.cosmonic.com/unsafe-allow-unsigned: "true"` annotation.

### a) No egress (self-contained: serves HTML / computes locally)

```json
{
  "apiVersion": "runtime.wasmcloud.dev/v1alpha1",
  "kind": "Workload",
  "metadata": {
    "name": "<NAME>",
    "namespace": "default",
    "annotations": { "desktop.cosmonic.com/unsafe-allow-unsigned": "true" }
  },
  "spec": {
    "components": [
      { "name": "<NAME>", "image": "oci-registry.localhost:8200/apps/<NAME>:0.1.0" }
    ],
    "hostInterfaces": [
      {
        "namespace": "wasi", "package": "http", "interfaces": ["incoming-handler"],
        "config": { "host": "<NAME>.localhost.cosmonic.sh" }
      }
    ]
  }
}
```

### b) With egress (calls external APIs)

Adds the outbound `http` interface **and** the `allowedHosts` allowlist. Egress is deny-by-default —
an absent/empty list blocks all outbound calls.

```json
{
  "apiVersion": "runtime.wasmcloud.dev/v1alpha1",
  "kind": "Workload",
  "metadata": {
    "name": "<NAME>",
    "namespace": "default",
    "annotations": { "desktop.cosmonic.com/unsafe-allow-unsigned": "true" }
  },
  "spec": {
    "components": [
      {
        "name": "<NAME>",
        "image": "oci-registry.localhost:8200/apps/<NAME>:0.1.0",
        "localResources": {
          "allowedHosts": ["https://api.open-meteo.com", "https://api.zippopotam.us"]
        }
      }
    ],
    "hostInterfaces": [
      {
        "namespace": "wasi", "package": "http", "interfaces": ["incoming-handler"],
        "config": { "host": "<NAME>.localhost.cosmonic.sh" }
      },
      { "namespace": "wasi", "package": "http", "interfaces": ["outgoing-handler"] }
    ]
  }
}
```

---

## 7. Crates that build to `wasm32-wasip2`

`wasm32-wasip2` has no threads, no direct sockets/filesystem outside WASI, and no
`Date::now`/`Math::random`-style ambient calls. Pure-compute and serialization crates work; anything
that opens its own sockets or spawns threads usually does not (use the WASI/`wstd` equivalent).

**Verified working in Desktop apps:** `wstd`, `serde` / `serde_json`, `urlencoding`, `qrcode`
(`default-features = false, features = ["svg"]`), `axum` + `wstd-axum` (from the `http-handler`
template), `wit-bindgen`.

For anything else, don't guess — see `references/wasm-crate-compat.md` for how to check a crate in
~30 seconds, and the pre-checked top-crates table.

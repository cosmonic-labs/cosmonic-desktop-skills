//! Rust HTTP component skeleton for Cosmonic Desktop.
//!
//! Starting point for a Path-B `wash build` + `cosmonic_apply_workload` project. It demonstrates the
//! three things almost every app needs: serving a static HTML page (`/`), a JSON API endpoint with a
//! URL-decoded query parameter (`/api/echo?msg=hi`), and panic-free error handling under the strict
//! workspace lints. Edit `main`'s routes, drop in your own logic, and replace `index.html`.
//!
//! To call an external API, add `wstd::http::Client` + a `get_json` helper (see
//! `references/recipes.md` §4) and wire the outbound `http` interface + `allowedHosts` in the
//! Workload (`references/recipes.md` §6b).

use wstd::http::{Body, Request, Response, StatusCode};

#[wstd::http_server]
async fn main(req: Request<Body>) -> Result<Response<Body>, wstd::http::Error> {
    match req.uri().path() {
        "/" => Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/html; charset=utf-8")
            .body(INDEX_HTML.into())
            .map_err(Into::into),
        "/api/echo" => echo(req.uri().query().unwrap_or("")),
        _ => text(StatusCode::NOT_FOUND, "not found\n"),
    }
}

/// `GET /api/echo?msg=<text>` — returns the message as JSON. Shows query parsing + JSON output.
fn echo(query: &str) -> Result<Response<Body>, wstd::http::Error> {
    let Some(msg) = query_param(query, "msg") else {
        return Ok(json_error(StatusCode::BAD_REQUEST, "missing ?msg= parameter"));
    };
    let body = serde_json::json!({ "message": msg, "length": msg.chars().count() }).to_string();
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .map_err(Into::into)
}

/// Plain-text response helper.
fn text(status: StatusCode, msg: &str) -> Result<Response<Body>, wstd::http::Error> {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .body(msg.to_string().into())
        .map_err(Into::into)
}

/// JSON error helper. Never panics, so it is safe to call from any branch.
fn json_error(status: StatusCode, msg: &str) -> Response<Body> {
    let body = serde_json::json!({ "error": msg }).to_string();
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

/// Extract a URL-decoded query parameter value by key.
fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        let k = parts.next()?;
        if k == key {
            let raw = parts.next().unwrap_or("");
            return Some(
                urlencoding::decode(raw)
                    .map(|c| c.into_owned())
                    .unwrap_or_else(|_| raw.to_string()),
            );
        }
    }
    None
}

const INDEX_HTML: &str = include_str!("index.html");

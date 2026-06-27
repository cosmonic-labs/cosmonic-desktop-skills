# Will this crate build to `wasm32-wasip2`?

No exhaustive list is possible — but most pure-Rust crates work, the failures cluster around a few
root causes, and you can check any single crate in ~30 seconds.

## The 30-second check

```bash
cargo new --lib /tmp/wasmcheck && cd /tmp/wasmcheck
cargo add <crate>            # add the exact feature set you intend to use
cargo build --target wasm32-wasip2 2>&1 | tail -20
```
If it compiles, it builds. If it fails, the error almost always names one of the root causes below.
(Compiling is necessary but not sufficient — a crate can build yet fail at runtime if it calls an
unsupported host API. For the common pure-compute/serialization crates this is rarely an issue.)

## What makes a crate fail (and the usual fix)

| Root cause | Typical crates | Fix / alternative |
|---|---|---|
| Spawns OS threads | `rayon`, thread-pool crates | single-threaded path, or a feature that disables it |
| Opens its own sockets (mio/tokio net) | `tokio` (net/rt-multi-thread), `reqwest` default | use `wstd` + `wasi:http/outgoing-handler` (recipes §4) |
| C / system libs | `openssl`, `native-tls`, anything `-sys` | `rustls`-based crate, or a pure-Rust equivalent |
| Ambient randomness | crates pulling old `getrandom` | `getrandom` ≥0.2 has a wasi backend; `wasi:random` via the host |
| Ambient wall-clock at init | some time crates | get time from `SystemTime::now()` (host-provided) |
| `std::fs`/path assumptions | crates touching the filesystem | WASI preopens, or avoid |
| Proc-macro that shells out | rare | usually fine — proc-macros run on the host, not in wasm |

Serialization, parsing, math, codecs, templating, and rendering crates (`serde`/`serde_json`,
`qrcode`, `regex`, `image` decoders, `base64`, etc.) are almost always fine.

## Seed table (verified in Desktop apps)

| Crate | Status | Notes |
|---|---|---|
| `wstd` | ✅ | the HTTP server + client surface; always start here |
| `serde`, `serde_json` | ✅ | core JSON |
| `urlencoding` | ✅ | query/URL decode |
| `qrcode` | ✅ | use `default-features = false, features = ["svg"]` to drop the `image` dep |
| `axum` + `wstd-axum` | ✅ | routing (the `http-handler` template) |
| `wit-bindgen` | ✅ | raw bindings (the `http-kv-handler` template) |
| `chrono` | ⚠️ avoid | unnecessary; use the date helpers in `recipes.md` §5 |
| `tokio` (net/rt) | ❌ | no sockets/threads on wasip2; use `wstd` |
| `reqwest` (default) | ❌ | pulls a native TLS/socket stack; use `wstd::http::Client` |

## Should we pre-generate a top-N compatibility list?

**Yes — a curated, automated table of the top ~200 crates is worth it**, because the inputs are
stable (crate APIs change slowly, the wasip2 target is fixed per toolchain) and the payoff is
repeated: it turns "try it and find out" into a lookup, and prevents agents from reaching for
`tokio`/`reqwest` and burning a build cycle to discover they don't work.

Recommended approach — a small CI harness, not hand-maintenance:

1. **Pick the set.** Top ~200 crates by recent downloads from the crates.io dump (filter out obvious
   non-targets: build tools, proc-macro-only, GUI).
2. **Compile-probe each in isolation.** For each crate, generate a throwaway lib that does
   `use <crate>;` (default features, then `--all-features`), run
   `cargo build --target wasm32-wasip2`, record pass/fail + the first error line.
3. **Bucket the result** into ✅ / ⚠️ (builds with non-default features or caveats) / ❌, and capture
   the root cause from the error (map it to the table above).
4. **Run it in CI** on a schedule and on toolchain bumps; emit this `.md` table as an artifact so the
   skill ships a current list. Compile-probing 200 crates is a few minutes of cached CI.

Keep it as a **separate generated table** appended here, with a "generated against rustc X.Y /
wasip2 on <date>" stamp — never hand-edit the generated rows. A runtime smoke layer (does it actually
*work*, not just compile) is a possible phase 2, but compile-probing alone removes ~90% of the
guesswork for the cost of a cron job.

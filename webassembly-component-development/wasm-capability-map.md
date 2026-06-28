# Wasm capability map (curated layer)

> The curated half of the `by-capability.json` index from `wasm-crate-compatibility.md` §7.
> Maps an application **need** → the wasm-correct crate/interface, so Claude can pick by
> capability instead of guessing crate names from stale priors. **Anchored to the platform
> capability surface**: WASI P2 standard interfaces, wasmCloud v2 built-ins, and wasmtime
> built-in host implementations. Everything else is a pure-Rust compute capability.
>
> Compiled into `dist/by-capability.json` by `wasm-probe-rust report`. The **free layer**
> (crates.io categories/keywords per crate, ingested by `sync`) covers the long tail; this
> curated layer covers the ~200 high-value capabilities where the wasm-best choice is
> non-obvious. Dated 2026-06-27. Seed `recommend`/`avoid` are confirmed by the probe harness.

**Core rule.** If a capability is *provided by the host* (Part A), use the **WASI interface**
via a thin binding (`wstd`, `wasi`, `waki`, or the wasmCloud component SDK) — do **not** pull a
native crate that drives its own sockets/threads/FS. If a capability is *pure compute*
(Part B), use the recommended pure-Rust crate. The "avoid" column is the trap: crates that look
right but fail on wasm because they bypass the host.

Legend: **P2/P3** target status of the recommended path · ✅ works · ⚠️ needs feature/config ·
host = provided by runtime, not linked into the component.

---

## Part A — Host-provided capabilities (use the interface)

`Provided by`: **W2** = WASI P2 standard · **wC** = wasmCloud v2 built-in/first-party ·
**wt** = wasmtime built-in host impl.

| Capability | Use (interface + binding) | Avoid | Provided by | Notes |
|------------|---------------------------|-------|-------------|-------|
| HTTP server (incoming) | `wasi:http/incoming-handler` via `wstd`/`wasi`; wasmcloud httpserver | axum, actix-web, warp, rocket, poem | W2 · wC · wt | host owns the listener |
| HTTP client (outgoing) | `wasi:http/outgoing-handler` via `waki`, `wstd` | reqwest, hyper, ureq, isahc, surf | W2 · wC · wt | self-driven sockets fail |
| TLS | `rustls` (compiles) or `wasi:tls` (wt host) | openssl, native-tls, schannel | W2(via http) · wt | rustls = pure-ish; openssl = C |
| TCP sockets | `wasi:sockets/tcp` via `wstd` | std::net::TcpStream (direct), mio, socket2 | W2 · wt | capability-scoped |
| UDP sockets | `wasi:sockets/udp` via `wstd` | mio, std::net::UdpSocket direct | W2 · wt | |
| DNS / name lookup | `wasi:sockets/ip-name-lookup` | hickory-resolver/trust-dns (own sockets) | W2 · wt | |
| Filesystem | `wasi:filesystem` via std::fs / `cap-std` | ambient-path assumptions, walkdir on `/` | W2 · wt | preopened dirs only |
| Wall clock | `wasi:clocks/wall-clock` via std::time / `chrono` | — | W2 · wt | ✅ |
| Monotonic clock | `wasi:clocks/monotonic-clock` via std::time::Instant | — | W2 · wt | ✅ |
| Secure random | `wasi:random/random` via `getrandom`(≥0.2.15)/`rand` | hardware-rng crates, ring's own RNG | W2 · wC(numbergen) · wt | set getrandom backend |
| Insecure/seed random | `wasi:random/insecure` | — | W2 | |
| UUID / GUID | `uuid` (getrandom backend); wasmcloud numbergen | uuid with `v4` and no wasm backend | W2 · wC | |
| Env vars | `wasi:cli/environment` via std::env | — | W2 | ✅ |
| Stdin/stdout/stderr | `wasi:cli` std streams | — | W2 | ✅ |
| Process exit | `wasi:cli/exit` via std::process::exit | — | W2 | ✅ |
| CLI args | `wasi:cli` via std::env::args | — | W2 | ✅ |
| Key-value store | `wasi:keyvalue` via bindings / wasmcloud | redis, sled, rocksdb, memcache | wC · wt | redis = own sockets |
| Blob / object store | `wasi:blobstore` via bindings / wasmcloud | aws-sdk-s3, object_store, opendal(net) | wC | |
| Messaging / pub-sub | `wasmcloud:messaging` (NATS) via bindings | async-nats, lapin, rdkafka, kafka | wC | brokers need host transport |
| SQL database | `wasi:sqldb` / wasmcloud postgres | sqlx, diesel, tokio-postgres, mysql | wC | own DB sockets |
| Embedded SQLite | `wasi:sqldb` (host) | rusqlite, libsqlite3-sys | wC | bundled SQLite is C |
| Config | `wasi:config` via bindings | reading dotfiles ambiently | wC · wt | |
| Secrets | wasmcloud secrets / `wasi:config` | env-var secrets, hardcoded | wC | |
| Logging | `wasi:logging`; `log`/`tracing` facade routed to it | direct-to-file loggers | wC(builtin) · wt | facade ✅ |
| Tracing / OTel export | `wasi:otel` host plugin | opentelemetry-otlp (own grpc via tonic) | wC | |
| ML inference | `wasi-nn` via bindings | candle, tch, ort, ndarray+blas | wt | host runs the model |
| Async runtime | host-driven; `wstd` or `tokio[rt,macros,sync,time]` | tokio (full/net), async-std, smol | W2/W3 | no own reactor |

---

## Part B — Pure-compute capabilities (link the crate)

### Serialization & encoding

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| JSON | serde + serde_json | simd-json (portable but verify) | ✅ |
| YAML | serde_yml (serde_yaml is EOL) | — | ✅ |
| TOML | toml / toml_edit | — | ✅ |
| MessagePack | rmp-serde | — | ✅ |
| CBOR | ciborium | — | ✅ |
| Protobuf (messages) | prost | protobuf-src (C) | ✅ pure |
| gRPC | prost messages + `wasi:http` | tonic (own http2 transport) | transport via host |
| FlatBuffers | flatbuffers | — | ✅ |
| Cap'n Proto | capnp (capnpc at build) | — | ✅ |
| BSON | bson | — | ✅ |
| Bincode | bincode | — | ✅ |
| RON | ron | — | ✅ |
| Base64 | base64 | — | ✅ |
| Hex | hex | — | ✅ |
| URL encode | percent-encoding, form_urlencoded | — | ✅ |
| Byte order | byteorder, bytes | — | ✅ |
| Bitflags | bitflags | — | ✅ |

### Parsing & text

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Parser combinators | winnow, nom | — | ✅ |
| PEG grammar | pest, peg | — | ✅ |
| Lexer | logos | — | ✅ |
| Regex | regex | onig/oniguruma (C) | ✅ |
| Advanced regex | fancy-regex | pcre2 (C) | ✅ |
| CSV | csv | — | ✅ |
| XML | quick-xml, xml-rs | libxml (C) | ✅ |
| HTML parse | scraper / html5ever | — | ✅ |
| Markdown | pulldown-cmark, comrak | — | ✅ |
| INI | rust-ini | — | ✅ |
| Syntax highlight | syntect (`fancy-regex` feature) | syntect+onig | onig is C |
| Templating | minijinja, askama, tera, handlebars | — | ✅ |
| Diff | similar | — | ✅ |
| String similarity | strsim | — | ✅ |
| Fuzzy match | fuzzy-matcher, nucleo | — | ✅ |
| Unicode segmentation | unicode-segmentation | — | ✅ |
| Unicode normalization | unicode-normalization | — | ✅ |
| Unicode width | unicode-width | — | ✅ |
| Text wrapping | textwrap | — | ✅ |
| Case conversion | heck, convert_case | — | ✅ |
| Slug | slug | — | ✅ |
| HTTP types (no transport) | http, httparse | — | ✅ parse only |
| URL parsing | url | — | ✅ |
| MIME | mime, mime_guess | — | ✅ |
| IP / CIDR | ipnet, cidr | — | ✅ |

### Date & time

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Date/time | chrono, time | — | clock via WASI ✅ |
| Timezones | chrono-tz, jiff | tz from /etc ambiently | data baked in |
| Human durations | humantime | — | ✅ |
| Cron parsing | cron, croner | — | ✅ |

### Crypto & hashing

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| SHA-2 | sha2 (RustCrypto) | openssl | ✅ |
| SHA-3 / Keccak | sha3 | — | ✅ |
| MD5 | md-5 | — | ✅ |
| BLAKE3 | blake3 (`pure` feature) | blake3 asm/SIMD on by default | use pure |
| HMAC | hmac | — | ✅ |
| CRC | crc, crc32fast | — | ✅ |
| AEAD | aes-gcm, chacha20poly1305 | openssl, ring-only paths | ✅ RustCrypto |
| Block cipher | aes (RustCrypto) | — | ✅ |
| Ed25519 | ed25519-dalek | — | ✅ |
| X25519 | x25519-dalek | — | ✅ |
| RSA | rsa | openssl | ✅ pure |
| ECDSA | k256, p256 | — | ✅ |
| Password hash | argon2, bcrypt | — | ✅ |
| JWT | jsonwebtoken (verify ring), jwt-simple | jwt libs forcing openssl | ring needs wasi-sdk |
| Random IDs | uuid, ulid, nanoid | — | getrandom backend |

### Compression

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| gzip / deflate | flate2 (`rust_backend`/miniz_oxide) | flate2 `zlib` (C) | pick pure backend |
| zstd decode | ruzstd | zstd / zstd-sys (C) | pure decoder |
| brotli | brotli | — | ✅ pure |
| lz4 | lz4_flex | lz4-sys (C) | ✅ pure |
| snappy | snap | — | ✅ pure |
| xz / lzma | lzma-rs | xz2 / liblzma-sys (C) | ✅ pure |
| zip archives | zip (pure features) | zip + bzip2-sys | avoid C codecs |
| tar | tar | — | ✅ |

### Numeric, math & data structures

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Big integers | num-bigint | gmp/rug (C) | ✅ |
| Rationals/complex | num-rational, num-complex | — | ✅ |
| Decimal | rust_decimal | — | ✅ |
| Linear algebra | nalgebra, glam, cgmath | ndarray + blas-sys/lapack | ✅ pure |
| FFT | rustfft | fftw-sys (C) | ✅ pure |
| Statistics | statrs | — | ✅ |
| Random distributions | rand_distr | — | ✅ |
| Graphs | petgraph | — | ✅ |
| Bitsets | bitvec, fixedbitset | — | ✅ |
| Interval/ranges | — (std) | — | |
| Ordered float | ordered-float | — | ✅ |

### Collections & utilities

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Fast hashmap | hashbrown, ahash, rustc-hash | — | ✅ |
| Insertion-ordered map | indexmap | — | ✅ |
| LRU cache | lru, quick_cache | — | ✅ |
| Small vector | smallvec, tinyvec | — | ✅ |
| Concurrent map | dashmap | — | locks ok, no OS threads |
| Immutable structures | im, rpds | — | ✅ |
| Slot map / arena | slotmap, generational-arena | — | ✅ |
| Lazy statics | once_cell, std OnceLock | lazy_static (ok too) | ✅ |
| Iterator helpers | itertools | — | ✅ |
| Enum helpers | strum | — | ✅ |
| Derive helpers | derive_more | — | ✅ |
| Error library | thiserror, anyhow, eyre, snafu | — | ✅ |
| Futures combinators | futures, futures-util | — | ✅ pure |
| Async trait | async-trait | — | ✅ |
| Pin projection | pin-project | — | ✅ |
| Serialization of bytes | bytes | — | ✅ |

### CLI, config & output (compile; I/O via wasi:cli)

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Arg parsing | clap, argh, pico-args | — | ✅ |
| Colored output | owo-colors, anstream | — | ✅ stdout |
| Progress bars | indicatif | — | timers ok |
| Tables | comfy-table, tabled | — | ✅ |
| Dotenv | dotenvy | — | reads via wasi:filesystem |
| Validation | validator, garde | — | ✅ |
| JSON schema | schemars | jsonschema (verify) | ✅ generate |

### Media (pure-compute codecs)

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Image (multi-format) | image | image + native codec sys-deps | ✅ pure paths |
| PNG | png | — | ✅ |
| JPEG | zune-jpeg, jpeg-decoder | mozjpeg-sys (C) | ✅ |
| WebP | image (webp feature) | libwebp-sys (C) | ✅ |
| Image resize | fast_image_resize | — | portable SIMD |
| QR code | qrcode | — | ✅ |
| SVG render | resvg / usvg | — | ✅ pure |
| Color spaces | palette | — | ✅ |
| Fonts | fontdue, ab_glyph | freetype-sys (C) | ✅ pure |
| Audio decode | symphonia | ffmpeg/-sys codecs | ✅ pure |
| WAV | hound | — | ✅ |

### Protocols & web (data/protocol only)

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| WebSocket protocol | tungstenite over `wasi:sockets` stream | tungstenite default (own TCP) | sans-io framing |
| GraphQL | async-graphql (executor) + `wasi:http` | — | transport via host |
| JSON-RPC | jsonrpsee (core/types) + `wasi:http` | jsonrpsee server (own transport) | |
| OAuth/JWT verify | jwt-simple + `wasi:http` for JWKS | — | fetch via host |
| Email parsing | mail-parser | lettre SMTP (own sockets) | parse ✅, send via host |

### Storage & search (mostly host-only — avoid embedding)

| Capability | Recommend | Avoid | Notes |
|------------|-----------|-------|-------|
| Embedded KV | `wasi:keyvalue` | sled (threads), rocksdb (C) | use host |
| Embedded SQL | `wasi:sqldb` | rusqlite (C), duckdb (C) | use host |
| Full-text search | host service | tantivy (threads+mmap) | ❌ in-component |
| Vector search | host / `wasi-nn` | faiss (C) | |

---

## Maintenance

Keep this file to ~200 capability rows. Part A tracks the platform surface — update it when a
new WASI interface stabilizes or wasmCloud/wasmtime adds a built-in. Part B is the curated
override; let the **free layer** (crates.io categories from the db-dump) carry everything not
worth hand-listing. Every `recommend`/`avoid` here is a seed confirmed by `wasm-probe-rust`
compile-and-test runs (`wasm-crate-compatibility.md` §3, §6).

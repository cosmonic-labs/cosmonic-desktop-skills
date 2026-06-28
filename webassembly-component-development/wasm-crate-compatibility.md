# Pre-testing Rust crates for WebAssembly (wasm32-wasip2 + wasm32-wasip3)

> Design note + seed data for reducing the tokens/time to go from a Claude prompt to a
> working Rust → Wasm app. Goal: turn "burn a build cycle to discover `reqwest` doesn't
> work" into a lookup. Dated: 2026-06-27.

**Two targets, both tested.** Every crate gets a status for **WASI P2** (`wasm32-wasip2`,
stable tier-2) and **WASI P3** (`wasm32-wasip3`, tier-3, WASI 0.3.0 shipped 2026-06-11,
Wasmtime 43+). P3's headline change is native async in the component model (`async func`,
`stream<T>`, `future<T>`), which improves the host-driven networking story — but the target
is still early and components produced under it currently import P2 APIs underneath, so for
most pure-compute crates P2 and P3 results will match today. The divergence shows up around
async I/O. **Always test the latest published version of each crate**; the harness resolves
and records the exact version + toolchain it probed.

## 1. The Rust library domain, in metrics

**Population.** crates.io holds ~190,000 published crates (mid-2026); lib.rs indexes ~280k
entries once version churn is counted. The *effective* set is far smaller: thousands are
one-off single releases, name squats, or abandoned. The set Claude would realistically pull
into a typical app is **a few hundred** crates.

**Popularity measures**, worst → best signal for our purpose:

1. All-time downloads — what crates.io sorts by. Noisy (CI re-downloads, age bias).
2. Recent 90-day downloads — tracks current usage.
3. **Transitive reverse-dependency count** — how many crates depend on it. Best predictor of
   "will Claude reach for it," because it measures structural centrality. Published by lib.rs.

Live reverse-dep anchors: `log` 48,475 · `serde_json` 42,546 · `thiserror`/`syn` ~42k ·
`tokio` 26,618 · `clap` 23,280 · `rustls` 4,624.

**Distribution.** Heavy-tailed — log-normal body with a power-law tail. Raw downloads span
7–8 orders of magnitude. **Mean/σ on raw counts are meaningless** (σ > mean; the tail
dominates). Take `log10(downloads)` first; in log space it is ~bell-shaped and σ bands
become interpretable. With µ ≈ 3.5 (~3,000 downloads), σ ≈ 1.5:

| Band | ≈ downloads | What lives here | Count |
|------|-------------|-----------------|-------|
| µ (median) | ~3,000 | typical niche/abandoned crate | bulk of ~190k |
| +1σ | ~100,000 | competent, moderately used libs | tens of thousands |
| +2σ | ~3,000,000 | well-known (`clap`, `rustls`, `uuid`) | low thousands |
| +3σ | ~100,000,000 | load-bearing core (`serde`, `syn`, `tokio`, `libc`) | a few hundred |

**Coverage math (why pre-generation pays off).** The tail is so heavy that the top
~200–300 crates account for the overwhelming majority of dependency-resolution events.
Pre-testing the `>+2σ` outliers — a rounding error by count — captures ~90%+ of what Claude
actually uses. The inputs (crate APIs, the wasip2 target) move slowly, so a generated table
stays valid for a long time.

## 2. Failure taxonomy (why crates break on wasm32-wasip2)

Failures are NOT random. They cluster around a handful of root causes, almost all visible in
the dependency graph + feature flags *before* compiling:

| Root cause | Signature | Typical fix |
|------------|-----------|-------------|
| OS threads | `std::thread::spawn`, `rayon`, thread pools | single-thread path / feature off; wasi-threads |
| Self-driven sockets / reactor | `tokio` `net`/`rt-multi-thread`, `mio`, `socket2` | use wasi sockets; restrict tokio to `rt`+`macros`+`sync`+`time` |
| C `-sys` libs | `-sys` suffix, `links` key, `build.rs` linking C | wasi-sdk clang, or pure-Rust alternative |
| Ambient randomness/clock | `getrandom` (old), direct RNG at init | getrandom wasip2 backend / 0.2.15+ |
| Direct `std::net` / `std::fs` | raw `TcpStream`, unscoped fs | capability-scoped WASI preview2 APIs |

Pure-compute / serialization crates (serde, regex, nom, image, chrono, uuid) ≈ just work.

**What P3 changes.** Threads are still single-threaded (P3 adds async *concurrency*, not
parallelism) and C `-sys` crates are unchanged — those rows are identical on P2 and P3. The
shift is the *self-driven socket/reactor* row: with native async (`stream`/`future`) in the
component model, host-driven async I/O (`wasi:http`, async `wasi:sockets`) is first-class, so
a crate written against WASI 0.3 async can do networking that simply wasn't expressible on
P2. Crates that bring their *own* reactor (`tokio` net, `mio`) still fail on both — P3 helps
the libraries that target the platform's async, not the ones that bypass it.

## 3. Two modes: reason vs. compile-and-test

The tool has two ways to answer "does this crate work on wasm," trading cost for certainty.

**Reason mode (static, ~instant, no rustc).** Given `crate@version` + features, resolve the
dependency graph from metadata only (`cargo metadata` / the crates.io index — no build) and
scan the resolved tree for the §2 signatures: any `-sys` crate or `links` key (C dep),
`mio`/`socket2`/`tokio` with `net`/`rt-multi-thread` enabled (self-driven sockets),
`rayon`/threadpools (OS threads), old `getrandom` (randomness). Emits a **prediction** —
likely-ok / likely-partial / likely-fail / unknown — with the reason and the offending dep.
It "knows" without compiling from two sources: the taxonomy rules, *and* the compile-mode
results already in the DB (a dep recorded as known-bad propagates up). So reason mode sharpens
as compile mode fills the database — rules plus memoized truth. Inference, not proof.

**Compile-and-test mode (dynamic, ground truth, ~30s/crate/target).** `cargo add <crate>`
(resolves the latest version) in a throwaway lib; build against **both** `wasm32-wasip2` and
`wasm32-wasip3`; default + `--all-features`; bucket ✅/⚠️/❌ per target with the captured error.
Two depths: **compile** (does it link for the target) and **test** (execute in wasmtime 43+ to
confirm it actually *works*, not just links — and to catch P2/P3 divergence that only appears
at runtime, e.g. async I/O). Authoritative, but expensive.

**How they compose — an escalation ladder at query time:**

1. **Lookup** — exact DB match (crate+version+features+toolchain+target)? Return authoritative
   status. Free.
2. **Reason** — no match? Fall back to static inference. Instant; returns a prediction +
   confidence instead of "unknown."
3. **Compile** — high-stakes or explicitly requested? Enqueue a compile-probe to upgrade the
   prediction to truth, then cache it so step 1 hits next time.

Compile mode *produces* truth offline (the CI harness); reason mode *consults* it and covers
the long tail the harness hasn't reached. The skill rides step 1 for the top-N, step 2 for
everything else.

## 4. Approaches — build order (phases, not competing options)

**A — Static seed table (now).** Dated JSON/markdown: crate × {version, P2 status, P3 status,
failing feature, root cause, workaround, known-good alternative}. Claude consumes via
*progressive disclosure*: a compact status line always in context; the detailed per-crate note
lazy-loaded on selection. Seed table in §5.

**B — CI compile-probe harness (keeps A honest).** Don't hand-maintain. A cron/CI job takes
top ~200 by downloads, resolves each to its latest published version, compile-probes against
both `wasm32-wasip2` and `wasm32-wasip3` in isolation, emits a fresh dated artifact recording
the exact crate version + toolchain + target, and re-runs on toolchain/target bumps. Cheap
because inputs move slowly.

**C — Static pre-compile analyzer (the smoke test).** The §3.1 dep-graph rule engine. Handles
crates outside the top-N table and explains *why* something won't work.

**D — MCP lookup service (phase 2).** Host B's output behind an MCP tool:
`wasm_compat(crate, features) → {status, reason, workaround, alt}`. Same data, served instead
of bundled, plus the optional runtime layer.

**Ownership split.** A script/CI owns *generation and truth* (deterministic, no token cost).
Claude owns *consumption and edge reasoning* (alternatives, crates outside the table). Claude
should never burn a build cycle rediscovering a known result.

## 5. Seed compatibility table

Status: ✅ works (default features) · ⚠️ partial (some features off / needs config) ·
❌ does not work without significant patching. **P2** = `wasm32-wasip2`, **P3** =
`wasm32-wasip3`. The Version column is the latest published major at time of writing — the
phase-B harness pins and records the exact resolved version. **These are seed values to be
confirmed by the harness** before being treated as authoritative.

| Crate | Version | P2 | P3 | Note | wasm-friendly alternative |
|-------|---------|----|----|------|---------------------------|
| serde / serde_json | 1.x | ✅ | ✅ | pure compute | — |
| thiserror / anyhow | 2.x / 1.x | ✅ | ✅ | — | — |
| regex | 1.x | ✅ | ✅ | — | — |
| nom / pest | 7.x / 2.x | ✅ | ✅ | parser combinators, pure | — |
| itertools | 0.13.x | ✅ | ✅ | pure | — |
| rayon | 1.x | ❌ | ❌ | needs OS threads (P3 async ≠ parallelism) | serial iterators |
| chrono / time | 0.4.x | ✅ | ✅ | clock via WASI | — |
| uuid | 1.x | ⚠️ | ⚠️ | set `getrandom` backend | — |
| getrandom | 0.2.x | ⚠️ | ⚠️ | needs wasi backend; pin ≥0.2.15 | — |
| rand | 0.8.x | ⚠️ | ⚠️ | works once getrandom backend set | — |
| tokio | 1.x | ⚠️ | ⚠️ | `rt`+`macros`+`sync`+`time` ok; `net`/`rt-multi-thread` ❌ on both | wasi async / host-driven I/O |
| mio | 1.x | ❌ | ❌ | own epoll/kqueue reactor | wasi sockets |
| socket2 | 0.5.x | ❌ | ❌ | raw OS sockets | wasi sockets |
| reqwest | 0.12.x | ❌ | ❌ | drives own sockets+TLS; P3 async doesn't fix self-driven I/O | `wasi:http` via host, `waki` |
| hyper | 1.x | ❌ | ❌ | own I/O driver | `wasi:http` |
| openssl / openssl-sys | 0.10.x | ❌ | ❌ | C lib | `rustls` (mostly pure Rust) |
| ring | 0.17.x | ⚠️ | ⚠️ | needs wasi-sdk clang to build | `rustls` ring-free backend |
| native-tls | 0.2.x | ❌ | ❌ | wraps platform TLS | `rustls` |
| image | 0.25.x | ✅ | ✅ | pure compute | — |
| sqlx | 0.8.x | ❌ | ❌ | own DB sockets | host-mediated DB access |
| waki | 0.5.x | ✅ | ✅ | wasi:http client/server, P3-async aware | — |

Watch this set as P3 matures — crates that adopt WASI 0.3 native async (`stream`/`future`)
are the ones whose P3 column should flip ✅ ahead of P2; that delta is the main reason to
track both targets rather than one.

## 6. Build architecture — the `wasm-probe-rust` harness

A single Rust binary (`wasm-probe-rust`), batch/CLI-shaped, runnable locally and in CI. No async
runtime needed: the work is dominated by external `cargo build` subprocesses, so a fixed pool
of OS threads with channels is simpler and more idiomatic than tokio here.

### 6.1 Crate model & subcommands

```
wasm-probe-rust sync          # pull crate list + downloads from the crates.io db-dump → populate DB
wasm-probe-rust analyze CRATE # REASON MODE: static dep-graph prediction, no build (~instant)
wasm-probe-rust run           # COMPILE-AND-TEST MODE: probe the queue, N workers (resumable)
wasm-probe-rust check CRATE   # escalation ladder: lookup → analyze → optionally run
wasm-probe-rust report        # emit the skill-facing dist/ output + browsable tree
wasm-probe-rust status        # progress: pending / done / failed, ETA
```

`analyze` (reason mode) and `run` (compile-and-test mode) are the two modes from §3; `check`
is the §3 escalation ladder wired into one command. `run` takes `--level compile` (link only)
or `--level test` (also execute in wasmtime). The dep-graph reasoner lives in a library module
shared by `analyze`, `check`, and the phase-D MCP server, so all three give identical
predictions.

`sync` uses the daily **crates.io database dump** (not the API) — no rate limits, gives the
full ~190k list plus download counts, latest versions, **and each crate's categories +
keywords** in one file. Ranking, tiering, and the free-layer `topic → crates` index (§7.2) are
all computed here.

### 6.2 Concurrency model (coordinator + workers + single writer)

SQLite has one writer, so don't have N threads contend on it. Use an actor-ish split:

```
                 ┌────────── work chan (bounded N×2) ──────────┐
 coordinator ────┤  worker 0  worker 1  …  worker N-1          │
 (owns DB) ◄─────┴────────── result chan ──────────────────────┘
```

- **Coordinator** owns the only write connection. It claims the next pending crates by
  `priority`, pushes names onto a bounded work channel (backpressure), receives `ProbeResult`s,
  commits them in batches, marks `done`, and refills. Handles SIGINT/SIGTERM by halting
  dispatch and flushing in-flight results.
- **Workers** (`--jobs`, default = CPU count) do the heavy lifting: build a throwaway crate,
  run the probes, send results back. They never touch the DB.

`--jobs` controls crate-level concurrency; `--build-jobs` sets `CARGO_BUILD_JOBS` (default 1)
so per-build parallelism doesn't multiply into oversubscription. Net cargo processes ≈
`jobs × build-jobs` — size to cores.

### 6.3 The probe (one unit of work)

For a crate@version, each worker, in its own scratch dir:

1. Write a minimal `Cargo.toml` depending on the crate (skips `cargo new` overhead).
2. For `target ∈ {wasm32-wasip2, wasm32-wasip3}` × `features ∈ {default, --all-features}`:
   `cargo build --target T --message-format=json`, with a per-build wall-clock timeout
   (kill hung builds, e.g. 120s).
3. **Classify** the outcome from stderr against the §2 taxonomy regexes →
   `error_class ∈ {threads, sockets, c-sys, getrandom, fs-net, other}`. This same classifier
   is the seed of the §3.1 static analyzer.
4. Bucket: default ✅ + all-features ✅ → `ok`; default ✅, all-features ❌ → `partial`;
   default ❌ → `fail`; harness/infra problem → `error`.
5. Stream logs to the artifact dir; send one `ProbeResult` per (target, features) to the writer.

**Caching:** workers share one `CARGO_HOME` (registry/git cache, read-mostly, cargo locks it
safely) but get a **per-worker `CARGO_TARGET_DIR`** — a shared target dir would serialize
parallel builds on cargo's lock. Optional `sccache` for cross-crate object reuse.

### 6.4 Storage — SQLite for state, name-trie on disk for artifacts

State/results live in `probe.db` (via `rusqlite`, WAL mode). Keying results on
`(name, version, toolchain, target, features)` makes a toolchain or version bump
auto-invalidate the right rows.

```sql
CREATE TABLE crates (                       -- the catalog
  name TEXT PRIMARY KEY, latest_version TEXT,
  downloads INTEGER, rev_deps INTEGER, rank INTEGER,
  tier INTEGER, priority INTEGER);          -- tier 1 = top-500 flat, 2 = trie
CREATE TABLE work (                          -- the resumable queue
  name TEXT PRIMARY KEY, state TEXT,         -- pending|claimed|done|failed
  lease_until TEXT, attempts INTEGER);       -- lease = crash detection
CREATE TABLE probes (                        -- one row per (target, features)
  name TEXT, version TEXT, toolchain TEXT, target TEXT, features TEXT,
  status TEXT, error_class TEXT, error_excerpt TEXT,
  duration_ms INTEGER, artifact_path TEXT, run_id TEXT, probed_at TEXT,
  PRIMARY KEY (name, version, toolchain, target, features));
CREATE TABLE runs (run_id TEXT PRIMARY KEY, started_at TEXT, toolchain TEXT, config_json TEXT);
```

Bulky artifacts (build logs, `Cargo.toml`, `cargo metadata`, the `.wasm`) do **not** go in
SQLite — they go on disk in a **name-prefix trie**, which is the human-readable cousin of a
hash tree: it bounds entries-per-directory *and* stays browsable. A flat directory degrades
past a few thousand entries and is useless to a human at 100k; the trie fixes both.

```
<data-root>/
├─ probe.db
├─ cache/{cargo-home/, scratch/worker-<n>/}      # shared registry, per-worker target dirs
├─ artifacts/
│  ├─ top/                                        # tier 1: top ~500 by popularity, FLAT
│  │  ├─ serde/{wasip2.log, wasip3.log, Cargo.toml, meta.json, result.json}
│  │  └─ tokio/…
│  └─ by-name/                                    # tier 2: alphabetical trie
│     ├─ s/se/serde_yaml/…                        # bucket = first char / first two chars
│     └─ t/to/toml/…
└─ dist/                                          # ← the skill-facing output (committed)
   ├─ wasm-compat.min.json                        # compact, always-in-context
   ├─ wasm-compat.md                              # regenerated §5 table
   └─ crates/<same trie>/serde.md                 # per-crate detail (progressive disclosure)
```

Directory math: first char (`a–z0–9`) = 36 buckets, first two chars ≈ 1,296. At 100k crates
that's ~77 per second-level bucket — comfortably browsable. Deepen to a third char only for
hot prefixes that exceed a threshold (adaptive). The top-500 live flat under `top/` so the
crates a human actually cares about are one click away, exactly as requested. (If you later
want content-addressed dedup of identical logs, hash-address the blobs *under* the trie — the
trie stays the human index.)

### 6.5 Resumability & scale-out

- **Resume:** every crate's state is in `work`. On startup, `claimed` rows whose `lease_until`
  has passed (crashed mid-probe) reset to `pending`. `done` rows are skipped unless `--force`
  or the catalog's `latest_version`/active toolchain changed. Re-runs are idempotent.
- **Prioritized:** the queue is ordered by `priority` (popularity rank), so probing top-500
  first means the skill-facing `dist/` is useful long before the full 100k finishes.
- **Horizontal:** `--shard i/N` partitions by `hash(name) % N` so M CI runners each own a
  slice, each writing its own `probe.db`; `wasm-probe-rust merge` folds the shard DBs together. This
  is how 100k × 2 targets × 2 feature-sets actually completes in wall-clock CI time.

### 6.6 Idiomatic crate choices

`clap` (derive) for the CLI · `rusqlite` (bundled) for SQLite · `serde`/`serde_json` for
results, config, and `dist/` · `crossbeam-channel` for work/result channels · `tempfile` for
scratch crates · `wait-timeout` to bound builds · `anyhow` at the binary edge + `thiserror`
for the classifier's typed errors · `tracing` + `tracing-subscriber` for structured CI logs ·
`indicatif` for an interactive progress bar. Config via `probe.toml` (targets, jobs,
build-jobs, timeout, top-N cutoff, data-root) overridable by flags. See the
`rust-development` skill in this repo for naming/error-handling/API conventions to follow.

### 6.7 v1 deliverable

`wasm-probe-rust sync && wasm-probe-rust run --jobs $(nproc) && wasm-probe-rust report` produces `dist/` —
`wasm-compat.min.json` for the skill to load by default, `wasm-compat.md` (the §5 table
regenerated from real probe data), and per-crate detail files for progressive disclosure.
That directory is the artifact the skill consumes; phase-D later serves the same data over MCP.

### 6.8 First bootstrap run (2026-06-27)

The tool lives at `wasm-probe-rust/` (Rust source + a portable Python mirror in `tools/` for
toolchain-less environments). The first run crawled the **transitive dependency closure of the
most popular roots — 2,600 crates** — and classified them in **reason mode** (the wasm dist
servers were firewalled in the build sandbox, so compile mode is deferred to a CI runner with
`wasm32-wasip2`/`p3` installed). Reason-mode result on wasip2:

- **OK** (clean default build): **49%** · **partial** (default OK, `--all-features` breaks): **37%**
  · **fail**: **14%** (genuine `c-sys`, self-driven sockets, or OS threads).

Ranking uses reverse-dependency in-degree within the closure as a centrality proxy (the
download dump is firewalled there). The output seeds `dist/` and the skill's
`wasm-crate-status.md`. Spot-checks match the taxonomy: `serde`/`syn`/`regex` ok, `tokio`
partial (net/full features fail), `reqwest`/`hyper`/`tonic`/`redis` fail (sockets), `openssl`
fail (c-sys), `rayon` fail (threads), with `js-sys`/`web-sys` correctly excluded from the
`-sys` C-heuristic. These are predictions; a compile-mode pass upgrades them to ground truth.

## 7. Skill integration — how the artifact gets used

### 7.1 Division of labor (what goes in the skill vs. the tool)

Keep the *mechanical* reasoning (dep-graph tracing, §2 signature matching) in the tool —
Claude hand-tracing dependency trees in prose is slow and error-prone. The **skill** carries
three lighter things:

- **Distilled taxonomy** — the §2 "why things fail" rules, so Claude can interpret a surprise
  compile error and reason about a crate that was never probed. (The skill's existing
  *Key Defaults* block is a seed of this.)
- **Lookup/escalation protocol** — instructions to prefer the artifact over its own priors,
  and how to escalate (lookup → `check` → compile) per §3.
- **Capability map** — the need→crate index below.

The authoritative analyzer stays in `wasm-probe-rust`; the skill *calls* it (`check CRATE`)
when the binary is present, and falls back to the bundled static artifact + taxonomy when it
isn't.

### 7.2 The indirection gap: query by need, not by name

The compatibility table is keyed by crate **name**, but Claude's task starts from a **need**
("make HTTP requests"). Claude's priors about which crate solves a topic are fuzzy, dated, and
blind to wasm-specific winners — exactly what we're removing. So the artifact must be
**invertible**: `need → candidate crates → status`. Two layers feed it:

- **Free layer (auto).** The crates.io db-dump already ships each crate's **categories and
  keywords**. `sync` ingests them, giving a `topic → crates` index for nothing. Store topics
  per library (answering "should libs have local topics?" — yes, and they come free). This
  layer carries the long tail.
- **Curated layer (opinionated).** A hand-maintained **capability map** for the high-value
  cases where the wasm-best pick differs from the mainstream pick — the single most valuable
  artifact for the skill, because it answers "what do I use for X on wasm" directly. It is
  **anchored to the platform capability surface** so it stays principled rather than ad hoc:
  - *Part A — host-provided capabilities* (WASI P2 standard interfaces, wasmCloud v2 built-ins,
    wasmtime built-in host impls): the recommendation is the **WASI interface + a thin binding**
    (`wstd`/`wasi`/`waki`/wasmcloud SDK), and the "avoid" list is the native crates that bypass
    the host (`reqwest`, `redis`, `tokio` net, `sqlx`, …).
  - *Part B — pure-compute capabilities* (serialization, parsing, crypto, compression, codecs,
    math, collections): the recommendation is the pure-Rust crate; "avoid" flags the `-sys`/C or
    thread-bound lookalikes.

  Target size ~200 capability rows — large enough to cover the platform surface plus the common
  application needs, small enough to hand-maintain. The full map lives in
  [`wasm-capability-map.md`](wasm-capability-map.md); `report` compiles it (plus the free-layer
  topics, filtered by status) into `dist/by-capability.json`. Illustrative rows:

```toml
# excerpt — see wasm-capability-map.md for the full ~200, Part A (host) + Part B (compute)
[http-client]   recommend = ["waki", "wasi:http via host"]        avoid = ["reqwest", "hyper", "ureq"]
[tls]           recommend = ["rustls", "wasi:tls"]                 avoid = ["openssl", "native-tls"]
[key-value]     recommend = ["wasi:keyvalue"]                      avoid = ["redis", "sled", "rocksdb"]
[messaging]     recommend = ["wasmcloud:messaging"]                avoid = ["async-nats", "rdkafka"]
[async-runtime] recommend = ["wstd", "tokio (rt,macros,sync,time)"] avoid = ["tokio net", "async-std", "smol"]
[compression]   recommend = ["flate2 (miniz_oxide)", "ruzstd"]     avoid = ["zstd-sys", "lz4-sys"]
```

### 7.3 Artifact shape the skill consumes (`dist/`)

- `wasm-compat.min.json` — `name → {p2, p3, version, error_class, alt}`, the lookup table.
- `by-capability.json` — `capability → [{crate, p2, p3, recommended, note}]` (free layer
  filtered by status + curated overrides). The need→crate index.
- `crates/<trie>/<name>.md` — per-crate detail (status, failing feature, workaround, topics),
  lazy-loaded only when a specific crate is in question.
- A compact **skill digest** (the always-in-context slice): the taxonomy rules + the curated
  capability map + the escalation protocol. *Not* the full table — that's looked up on demand.

### 7.4 Skill build loop

1. Decompose the app into **capabilities** (http, json, time, crypto…).
2. For each, read `by-capability.json` → pick the top `recommended` crate. (Query by need.)
3. Before adding any crate, **look it up** in `wasm-compat.min.json`. Unknown → `check CRATE`
   (reason mode) or fall back to the taxonomy heuristic.
4. Emit `Cargo.toml` with vetted crates **and correct feature flags** (e.g. tokio limited to
   `rt,macros,sync,time`).
5. Build. On a surprise failure, classify with the taxonomy → swap to the listed `alt` → retry.
   This is the only place Claude burns a build cycle, and only for genuinely-unknown crates.

### 7.5 Always-in-context vs. lazy

Always loaded: the digest in §7.3 (small, high-value). Lazy: the full `min.json` lookup, the
`by-capability.json`, and per-crate `.md` detail. This keeps the token cost flat regardless of
whether the table covers 500 or 100,000 crates — progressive disclosure all the way down.

## 8. Open questions

- Confirm `std::net`/`std::fs` behavior on P2 *and* P3 per current toolchain (P3 still imports
  P2 APIs underneath today — re-check each toolchain bump).
- Decide the top-N cutoff for the harness (200 is a reasonable start; widen if cheap).
- Whether the runtime (wasmtime 43+) layer is worth phase-2 cost vs. compile-probe alone —
  especially for catching P2↔P3 async divergence that only shows at runtime.

## Sources

- [State of the Rust/Cargo crates ecosystem // lib.rs](https://lib.rs/stats)
- [crates.io: development update | Rust Blog](https://blog.rust-lang.org/2026/01/21/crates-io-development-update/)
- [The state of the Rust dependency ecosystem // Frank Denis](https://00f.net/2025/10/17/state-of-the-rust-ecosystem/)
- [wasm32-wasip3 target // The rustc book](https://doc.rust-lang.org/beta/rustc/platform-support/wasm32-wasip3.html)
- [WASI 0.3 Launched // Bytecode Alliance](https://bytecodealliance.org/articles/WASI-0.3)
- [Async Components on wasmCloud with WASI P3 // wasmCloud](https://wasmcloud.com/blog/wasi-p3-on-wasmcloud/)
- [tokio Wasm target discussion // GitHub #5331](https://github.com/tokio-rs/tokio/issues/5331)

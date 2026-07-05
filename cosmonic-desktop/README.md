# cosmonic-desktop skill — architecture

One-shot build-and-deploy of a working WebAssembly workload to a local **Cosmonic Desktop**
instance: turn a plain-language request ("build me a URL shortener") into a running, reachable
deployment in a single pass. Defaults to Rust. Uses **wasmCloud v2** CRDs
(`runtime.wasmcloud.dev/v1alpha1`) and the **`cosmonic` MCP server** only — never wadm, v1, or
wormhole.

This README describes how the skill is *organized*. For the actual procedure, the agent reads
`SKILL.md`; for copy-paste material it reads the `references/` files below.

## File map

```
cosmonic-desktop/
├── SKILL.md                              # orchestration playbook — the entry point the agent follows
├── README.md                             # this file — architecture overview
├── references/
│   ├── recipes.md                        # copy-paste skeletons: strict Cargo.toml, lints cheatsheet,
│   │                                     #   wstd HTTP + outbound-Client idioms, date math, the two
│   │                                     #   canonical Workload manifests
│   ├── templates.md                      # template catalog + per-capability "unique-parts" lookup table
│   ├── patterns-and-smoke-tests.md       # app patterns ↔ token-cheap smoke tests + a reusable smoke.sh
│   ├── wasm-crate-compat.md              # will a crate build to wasm32-wasip2? 30-second check + seed table
│   ├── crds.md                           # full wasmCloud v2 CRD reference (Artifact/Workload/…)
│   ├── http-trigger.md                   # Cosmonic HTTP Trigger (Control + Desktop equivalents)
│   └── oci-registry.md                   # local dev OCI registry workload + push commands
├── scripts/
│   └── smoke.sh                          # bundled token-cheap smoke test (run against a deployed app)
└── assets/
    └── skeletons/
        └── rust-http/                    # a builds-clean Rust HTTP component to `cp -r` and edit
            ├── Cargo.toml  .wash/config.yaml  wit/world.wit
            ├── src/lib.rs  src/index.html
            └── README.md
```

## How the pieces fit

`SKILL.md` is the **orchestration layer** — it owns the workflow, the hard rules, and the MCP tool
cheat-sheet, and it *defers detail* to the `references/`. The split keeps the always-loaded entry
point small while the heavy, copy-pasteable material loads only when needed.

```
request
  │
  ▼
name ──► scaffold ──► implement ──► build ──► push ──► apply (Workload) ──► verify ──► URL
                │           │          │        │              │                │
       assets/skeletons   recipes.md  wash    oci-registry  recipes.md §6   patterns-and-
       templates.md       (idioms,    build   .md (:8200)   (flat Workload  smoke-tests.md
       (capability         lints)                            JSON)
        deltas)
```

### Two build paths

| Path | When | Flow |
|---|---|---|
| **A — MCP projects** | the daemon's `projects` Labs feature is **on** | `cosmonic_scaffold_project` → `cosmonic_dev` → `cosmonic_promote` → `cosmonic_apply_workload` |
| **B — wash + apply** *(reliable default)* | always works, no Labs flag | `cp -r assets/skeletons/rust-http` (or `wash new`) → edit → `wash build` → `wash oci push` → `cosmonic_apply_workload` |

## Design invariants

The load-bearing rules are the single source of truth in `SKILL.md` → **Hard rules** and
**Trust & safety** — kept there, not duplicated here, to avoid drift. The three that bite hardest:

- **Flat `Workload` only** for `cosmonic_apply_workload` — *not* the nested `WorkloadDeployment`/`HTTPTrigger` form (`recipes.md` §6).
- **Egress is deny-by-default** — outbound calls need both the `outgoing-handler` interface and the host in `localResources.allowedHosts`.
- **Strict Rust lints** (`unwrap`/`expect`/`panic`/`indexing_slicing` denied, warnings = errors) — write panic-free from the start (`recipes.md` §2).

## Why `references/recipes.md` + the skeleton exist

They replace the old pattern of *reading a whole example project* to re-derive the `wstd` and
outbound-HTTP idioms on every build. Starting from the builds-clean skeleton and the recipe snippets
removes that ramp-up (and the large `list_workloads` dump that used to seed naming/host conventions),
cutting the pre-coding research overhead substantially while keeping the generated app idiomatic.

## Roadmap

- **Auto-generated crate-compatibility table.** Replace the hand-curated seed table in
  `references/wasm-crate-compat.md` with a CI harness that compile-probes the top ~200 crates against
  `wasm32-wasip2` (default + `--all-features`), buckets each ✅/⚠️/❌ with the first error line, and
  emits a dated, generated table on a schedule / toolchain bump. Compile-probing alone removes most of
  the guesswork; a runtime smoke layer is a possible phase 2.
- **Evaluations.** Add an `evals/` suite with ≥3 scenarios (hello-world HTTP, outbound API + egress,
  KV state) that assert a running URL, plus a no-skill baseline, and wire the open-standard
  `skills-ref validate` into CI.

## Related skills

**wash** (build/CLI) · **webassembly-component-development** · **rust-development**

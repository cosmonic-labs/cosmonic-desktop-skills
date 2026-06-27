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

## Design invariants (the things that bite if you forget them)

- **wasmCloud v2 only.** `runtime.wasmcloud.dev/v1alpha1`. Never `wadm`, `wash app`, `core.wasmcloud.dev`, or wormhole/constellations.
- **Registry is `oci-registry.localhost:8200`** on Desktop (two-segment repo paths, e.g. `apps/<name>`). `:8080` is only a standalone `wash dev` alternative.
- **`cosmonic_apply_workload` takes a *flat* `Workload`** (top-level `spec.components` + `spec.hostInterfaces`) — *not* the nested `WorkloadDeployment`/`HTTPTrigger` form. See `recipes.md` §6.
- **Egress is deny-by-default.** Any outbound call needs both the `outgoing-handler` interface and the host in `localResources.allowedHosts`.
- **Host naming:** `config.host: <name>.localhost.cosmonic.sh` → reachable at `http://<name>.localhost.cosmonic.sh:8200/`. Local unsigned images need `desktop.cosmonic.com/unsafe-allow-unsigned: "true"`.
- **Strict Rust lints** (`unwrap`/`expect`/`panic`/`indexing_slicing` denied, warnings = errors). Write panic-free from the start — `recipes.md` §2 has the cheatsheet.

## Why `references/recipes.md` + the skeleton exist

They replace the old pattern of *reading a whole example project* to re-derive the `wstd` and
outbound-HTTP idioms on every build. Starting from the builds-clean skeleton and the recipe snippets
removes that ramp-up (and the large `list_workloads` dump that used to seed naming/host conventions),
cutting the pre-coding research overhead substantially while keeping the generated app idiomatic.

## Related skills

**wash** (build/CLI) · **webassembly-component-development** · **rust-development**

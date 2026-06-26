# Template selection guide

Two scaffolding systems exist. Pick based on how you're starting the project.

## A. MCP scaffold (`cosmonic_scaffold_project`) — needs the `projects` Labs feature

The daemon's built-in scaffolder. **Gated behind a Labs flag:** if `cosmonic_list_templates` returns
`feature_disabled`, enable it in Settings → Labs or relaunch the daemon with
`COSMONIC_FLAG_PROJECTS=1`. Otherwise use path B (`wash new`), which needs no flag.

`cosmonic_list_templates` returns these ids:

| Template id | Language | Use when |
|---|---|---|
| `rust-http` | Rust | **Default.** Any HTTP API/endpoint in Rust. |
| `go-http`   | Go   | The user explicitly wants Go. |
| `ts-http`   | TypeScript | The user explicitly wants TypeScript. |

Call: `cosmonic_scaffold_project(template="rust-http", path="/abs/path/<project-name>", name="<project-name>")`.
The path must not already exist. Returns a project id (used by `cosmonic_dev` / `cosmonic_promote`)
and the files to edit. **This is the preferred path for the one-shot Desktop workflow** because the
project id flows straight into `cosmonic_dev` and `cosmonic_promote`.

These are all single HTTP components — for richer capability shapes (kv, messaging, TCP, multi-component),
start from a `wash` template below and wire `hostInterfaces` yourself.

## B. `wash new` (wasmCloud upstream templates)

`wash new https://github.com/wasmCloud/wasmCloud.git --name <project> --subfolder templates/<name>`

All six upstream templates are **Rust components** (build to `wasm32-wasip2`). There are **no
provider templates** and no Go/TS templates in this set.

| Template (`templates/<name>`) | Capability / interfaces | Pick when the user wants… |
|---|---|---|
| `http-hello-world` | Minimal HTTP server (`wasi:http/incoming-handler` via `wstd #[http_server]`). Ships a `manifests/workloaddeployment.yaml`. | The simplest possible HTTP endpoint, or a clean starting point to build on. |
| `http-handler` | HTTP server with routing, query params, JSON bodies (`axum` via `wstd-axum`). | A real HTTP **API** with multiple routes / JSON request+response. |
| `http-client` | Exports incoming-handler, imports `wasi:http/outgoing-handler` (proxies upstream). | To **call an external/upstream HTTP API** (proxy, aggregator, webhook fan-out). Remember `allowedHosts`. |
| `http-kv-handler` | HTTP + `wasi:keyvalue/store` (host picks backend: in-memory/filesystem/NATS/Redis). | HTTP with **persistent or cached state** (counters, sessions, small KV data). |
| `http-api-with-distributed-workloads` | Multi-component: HTTP API dispatches over `wasmcloud:messaging` to worker components. | A job/queue pattern — **HTTP front end + background workers**, demonstrating distribution. |
| `service-tcp` | Long-running TCP service (`wasi:sockets`, listener on 7777) fronted by an HTTP API component. | A **raw TCP service** (not plain HTTP), or to demo the service+component model. |

### Decision shortcut

1. Not HTTP at all, raw TCP? → `service-tcp`.
2. Needs background/async workers? → `http-api-with-distributed-workloads`.
3. Needs to store/cache data? → `http-kv-handler`.
4. Needs to call out to another API? → `http-client`.
5. Multi-route JSON API? → `http-handler`.
6. Otherwise / simplest start / unsure? → `http-hello-world`.

Capabilities **not** covered by any template (blobstore, SQL/relational DB, secrets-as-template,
capability providers): start from the closest HTTP template and add the needed `hostInterfaces`
(see `crds.md`), inspecting target components with `cosmonic_inspect`.

## Scaffolded Rust HTTP project layout

```
<project>/
  .wash/config.yaml                    # build command + component output path
  manifests/workloaddeployment.yaml    # v2 CRD (runtime.wasmcloud.dev/v1alpha1)
  src/lib.rs                           # wstd #[http_server] async handler
  wit/world.wit                        # WIT world (http exported via wstd macro)
  Cargo.toml  Cargo.lock  wkg.lock
  README.md
```

`.wash/config.yaml` example:
```yaml
build:
  command: cargo build --target wasm32-wasip2 --release
  component_path: target/wasm32-wasip2/release/hello_world.wasm
```

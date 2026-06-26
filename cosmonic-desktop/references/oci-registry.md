# Local dev OCI registry

For local development on Cosmonic Desktop, a dev OCI registry is available. **Confirm where it's
actually serving before pushing** — there are two common setups:

1. **`wash dev` instance on `localhost:8080`** — the upstream default. Push `localhost:8080/<ns>/<name>:<tag>`.
2. **Deployed as the `oci-registry` Workload (reached via the Desktop ingress)** — push
   `oci-registry.localhost:8200/<ns>/<name>:<tag>` (the router strips the port and matches Host
   `oci-registry.localhost`). Use this when `:8080` is taken by another service.

Detect it: the one that answers `GET /v2/` with header `docker-distribution-api-version: registry/2.0`
is the registry. E.g.:
```bash
curl -s -o /dev/null -w '%{http_code}\n' http://localhost:8080/v2/                       # setup 1
curl -s -H 'Host: oci-registry.localhost' http://127.0.0.1:8200/v2/_catalog              # setup 2
```

**Repository paths need at least two segments** (e.g. `apps/my-app`, not just `my-app`) — a
single-segment push fails with a 404 on `…/blobs/uploads/`.

Reference the pushed image from your Workload exactly as you pushed it
(`image: oci-registry.localhost:8200/apps/<name>:<tag>` or `localhost:8080/apps/<name>:<tag>`); the
daemon digest-pins it on apply.

The registry is itself a wasmCloud component deployed as a `Workload` — see
<https://github.com/LiamRandall/oci-registry> (`deploy/workload.yaml`). It's a reactor that scales
to zero and persists blobs/manifests to a host disk volume, so pushed images survive restarts.

## Pushing

`cosmonic_promote` pushes for you (preferred — it returns a durable Workload draft):
```
cosmonic_promote(project_id="<id>", reference="localhost:8080/<name>:0.1.0", insecure=true, confirm=true)
```
`insecure=true` is required because the local registry serves plain HTTP.

Manual push (any OCI client works; note the **two-segment** repo path):
```bash
# setup 1 — wash dev registry on :8080
wash oci push --insecure localhost:8080/apps/<name>:0.1.0 ./component.wasm
# setup 2 — registry deployed behind the Desktop ingress
wash oci push --insecure oci-registry.localhost:8200/apps/<name>:0.1.0 ./component.wasm
# oras also works: oras push --plain-http <registry>/apps/<name>:0.1.0 ./component.wasm:application/wasm
```

## Browsing

Against `:8080` directly, or via the ingress with `-H 'Host: oci-registry.localhost'` on `:8200`:
```bash
curl <registry>/v2/_catalog              # repositories
curl <registry>/v2/<ns>/<name>/tags/list # tags
curl <registry>/healthz                  # health
# Web UI at /  and JSON browse at /api/repositories
```

## Note on local/unsigned images

Images pushed to the local registry are plain-HTTP and unsigned. If the daemon refuses an unsigned
local image, add the Desktop annotation to the workload metadata:
```yaml
metadata:
  annotations:
    desktop.cosmonic.com/unsafe-allow-unsigned: "true"
```

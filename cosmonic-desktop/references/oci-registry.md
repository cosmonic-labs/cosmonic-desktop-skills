# Local dev OCI registry

**Canonical Desktop registry: `oci-registry.localhost:8200`.** On Cosmonic Desktop the registry is
deployed as the `oci-registry` Workload and reached through the Desktop ingress on port `8200` (the
router strips the port and matches Host `oci-registry.localhost`). Push and reference images as
`oci-registry.localhost:8200/apps/<name>:<tag>`. This is the default for every step in this skill.

> Alternative: a standalone **`wash dev` registry on `localhost:8080`** (the upstream default) may
> exist on some machines. Only use `:8080` if you've confirmed that's where the registry is serving.

**Confirm where it's serving before pushing** — the registry is the endpoint that answers `GET /v2/`
with header `docker-distribution-api-version: registry/2.0`:
```bash
curl -s -H 'Host: oci-registry.localhost' http://127.0.0.1:8200/v2/_catalog              # Desktop (default)
curl -s -o /dev/null -w '%{http_code}\n' http://localhost:8080/v2/                       # standalone wash dev
```

**Repository paths need at least two segments** (e.g. `apps/my-app`, not just `my-app`) — a
single-segment push fails with a 404 on `…/blobs/uploads/`.

Reference the pushed image from your Workload exactly as you pushed it
(`image: oci-registry.localhost:8200/apps/<name>:<tag>`); the daemon digest-pins it on apply.

The registry is itself a wasmCloud component deployed as a `Workload` — see
<https://github.com/LiamRandall/oci-registry> (`deploy/workload.yaml`). It's a reactor that scales
to zero and persists blobs/manifests to a host disk volume, so pushed images survive restarts.

## Pushing

`cosmonic_promote` pushes for you (preferred — it returns a durable Workload draft):
```
cosmonic_promote(project_id="<id>", reference="oci-registry.localhost:8200/apps/<name>:0.1.0", insecure=true, confirm=true)
```
`insecure=true` is required because the local registry serves plain HTTP.

Manual push (any OCI client works; note the **two-segment** repo path `apps/<name>`):
```bash
# Desktop registry (default)
wash oci push --insecure oci-registry.localhost:8200/apps/<name>:0.1.0 ./component.wasm
# oras also works: oras push --plain-http oci-registry.localhost:8200/apps/<name>:0.1.0 ./component.wasm:application/wasm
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

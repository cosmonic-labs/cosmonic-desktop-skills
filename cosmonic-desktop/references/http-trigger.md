# Cosmonic HTTP Trigger

The **HTTP Trigger** is the preferred way to expose a component over HTTP. It bundles the
component(s) + ingress host/paths into one resource and **derives the `wasi:http/incoming-handler`
host interface for you** from `spec.ingress.host` — so you don't hand-write the http `hostInterfaces`
block.

- **apiVersion:** `control.cosmonic.io/v1alpha1`
- **kind:** `HTTPTrigger`

It works in two places:

1. **Cosmonic Desktop (local)** — `cosmonic_apply_workload` only accepts a **flat `Workload`** (it
   does *not* unwrap the `spec.template.spec` of an `HTTPTrigger`/`WorkloadDeployment` — that fails
   with `missing field 'components'`). To deploy an `HTTPTrigger`, pass its YAML/JSON **text** to
   **`cosmonic_synthesize`** first: the daemon unwraps `.spec.template.spec` and derives the HTTP
   ingress from `.spec.ingress.host`, returning a `Workload` draft you then apply with
   `cosmonic_apply_workload`. (For a single HTTP component, authoring the flat `Workload` with an
   http `hostInterfaces` block directly is equivalent and simpler — see `crds.md`.)
2. **Cosmonic Control (Kubernetes)** — deploy via the `http-trigger` Helm chart (the operator
   reconciles the same CRD; Traefik → Envoy route the host).

**Jump to:** [manifest (synthesize → apply)](#manifest-synthesize--apply-on-desktop) ·
[Helm chart (Control)](#helm-chart-cosmonic-control-only) ·
[HTTPTrigger vs raw Workload](#choosing-httptrigger-vs-raw-workloadworkloaddeployment)

## Manifest (synthesize → apply on Desktop)

```yaml
apiVersion: control.cosmonic.io/v1alpha1
kind: HTTPTrigger
metadata:
  name: my-app                 # = the app/DNS name
  namespace: default
spec:
  ingress:
    host: my-app.localhost.cosmonic.sh   # reachable at http://my-app.localhost.cosmonic.sh:8200/
    paths:                               # optional; defaults to "/" Prefix
      - path: /
        pathType: Prefix
  replicas: 1                  # optional
  # timeout: 300s              # optional
  template:
    spec:
      components:
        - name: my-app
          image: oci-registry.localhost:8200/apps/my-app:0.1.0   # local registry, or ghcr.io/... when published
      # Add extra capabilities here (NOT the inbound http one — that's derived from ingress.host):
      # hostInterfaces:
      #   - namespace: wasi
      #     package: http
      #     interfaces: [outgoing-handler]   # for calling upstream APIs
```

Outbound HTTP example (pair with `allowedHosts`):
```yaml
spec:
  ingress: { host: wasmstreet.localhost.cosmonic.sh }
  template:
    spec:
      hostInterfaces:
        - namespace: wasi
          package: http
          interfaces: [outgoing-handler]
        - namespace: wasi
          package: logging
          interfaces: [logging]
      components:
        - name: wasmstreet
          image: ghcr.io/cosmonic-labs/wasmstreet:0.1.0
          localResources:
            allowedHosts: ["https://query1.finance.yahoo.com"]
```

Service-sidecar example:
```yaml
spec:
  ingress: { host: ocelaudit.localhost.cosmonic.sh }
  template:
    spec:
      service:
        name: csl-service
        image: ghcr.io/cosmonic-labs/ocelaudit-csl-service:0.1.0
      components:
        - name: api-gateway
          image: ghcr.io/cosmonic-labs/ocelaudit/api-gateway:0.1.0
```

Only **one** component may export `wasi:http/incoming-handler`.

## Helm chart (Cosmonic Control only)

Chart: `oci://ghcr.io/cosmonic-labs/charts/http-trigger` (also vendored at
`cosmonic-labs/control-demos/charts/http-trigger`). It renders exactly one `HTTPTrigger` CR.

`values.yaml` keys:
```yaml
hostSelector: {}             # host-label placement, e.g. {hostgroup: "default"}
hostInterfaces: []           # extra WASI interfaces (namespace/package/version/interfaces)
volumes: []
components: []               # name + image; one must export wasi:http/incoming-handler
replicas: 1
ingress:
  host: ""                   # e.g. my-app.localhost.cosmonic.sh
  paths:
    - path: /
      pathType: Prefix
pathNote: ""                 # cosmetic suffix appended to the printed URL (e.g. "/ui")
```

Install (Control):
```bash
helm install my-app oci://ghcr.io/cosmonic-labs/charts/http-trigger \
  --set ingress.host=my-app.localhost.cosmonic.sh \
  -f values.http-trigger.yaml
```

On Control the app is served on standard ports 80/443 via Traefik (not `:8200`); the control-plane
install must also know the host (`--set 'ingress.hosts[0].host=my-app.localhost.cosmonic.sh'`).

## Choosing: HTTPTrigger vs raw Workload/WorkloadDeployment

- **HTTP app, want it at a hostname?** → `HTTPTrigger` (cleanest; derives ingress).
- **Need replicas/scaling but still HTTP?** → `HTTPTrigger` with `replicas`, or a
  `WorkloadDeployment` with an explicit http `hostInterfaces` block.
- **Non-HTTP (messaging-only, TCP service, batch)?** → `Workload` / `WorkloadDeployment`
  (see `crds.md`).

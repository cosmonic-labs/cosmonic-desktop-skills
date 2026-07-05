# wasmCloud v2 CRD reference (`runtime.wasmcloud.dev/v1alpha1`)

Authoritative for Cosmonic Desktop and portable to Cosmonic Control. The docs site labels this
**"v2"**, but the **apiVersion string is always `runtime.wasmcloud.dev/v1alpha1`** — there is no
`v2` apiVersion. The HTTP Trigger CRD lives in a different group (`control.cosmonic.io/v1alpha1`,
see `http-trigger.md`).

**Five CRDs:** `Artifact`, `Host`, `Workload`, `WorkloadDeployment`, `WorkloadReplicaSet`.
There are **no** `Link`, `Provider`, `Config`, or `HostGroup` CRDs — those are v1/wadm-era concepts.
`hostgroup` is just a label (`metadata.labels.hostgroup`) that workloads target via
`spec.hostSelector.hostgroup`.

**Applying manifests (verified against the daemon):**
- `cosmonic_apply_workload` accepts a **flat `Workload` JSON object only** (top-level
  `spec.components` + `spec.hostInterfaces`). Passing a `WorkloadDeployment` or `HTTPTrigger` (which
  nest under `spec.template.spec`) fails with `missing field 'components'`.
- To deploy a `WorkloadDeployment` or `HTTPTrigger`, pass its YAML/JSON **text** to
  `cosmonic_synthesize` first — it unwraps `.spec.template.spec` (and for `HTTPTrigger` derives the
  HTTP ingress from `ingress.host`) and returns a `Workload` draft to apply.
- The `projects` MCP tools (`cosmonic_list_templates`, `cosmonic_scaffold_project`, `cosmonic_dev`,
  `cosmonic_promote`) are gated behind a **Labs feature flag**; if disabled they return
  `feature_disabled` — enable in Settings → Labs or relaunch with `COSMONIC_FLAG_PROJECTS=1`. The
  `wash` build/push path needs no flag.

---

**Jump to:** [which kind to author](#which-kind-to-author) · [Workload](#workload) ·
[WorkloadDeployment](#workloaddeployment) · [Artifact](#artifact) ·
[WorkloadReplicaSet](#workloadreplicaset) · [Host](#host) ·
[HTTP ingress & routing](#http-ingress--hostname-routing-desktop) ·
[status values](#workload-status-values)

## Which kind to author

| Goal | Author |
|---|---|
| Single app, no scaling controls | `Workload` |
| App with replicas / rolling updates / `kubectl scale` / HPA / KEDA | `WorkloadDeployment` |
| HTTP app you want exposed at a hostname (the common case) | `HTTPTrigger` (see `http-trigger.md`) — derives the HTTP ingress for you |
| Operator-watched OCI image with auto rolling updates on new tags | `Artifact` + reference it from a `WorkloadDeployment` |
| Manual replica-set control | `WorkloadReplicaSet` |

---

## Workload

```yaml
apiVersion: runtime.wasmcloud.dev/v1alpha1
kind: Workload
metadata:
  name: time-api            # DNS label, <=63 chars, [a-z0-9][a-z0-9-]*
  namespace: default
  # Cosmonic Desktop annotations (optional):
  #   desktop.cosmonic.com/enabled: "true"            # keep workload running
  #   desktop.cosmonic.com/unsafe-allow-unsigned: "true"  # allow unsigned/local images
  #   desktop.cosmonic.com/source-hash: "<hash>"      # provenance
spec:
  components:                # required, >=1
    - name: api              # DNS label
      image: ghcr.io/acme/time-api:0.1.0   # OCI ref; pinned to sha256:... at apply
      imagePullPolicy: Always               # optional
      poolSize: 1            # warm instances (default 1)
      maxInvocations: 0      # in-flight cap; 0 = unlimited (back-pressure when set)
      localResources:        # optional, see below
        environment:
          config:
            LOG_LEVEL: info
        allowedHosts: []     # egress allow-list — EMPTY = DENY ALL (fail-closed)
  service:                   # optional long-running sidecar (e.g. TCP service)
    name: csl-service
    image: ghcr.io/acme/csl-service:0.1.0
    maxRestarts: 5
  hostInterfaces:            # capabilities the host grants (see below)
    - namespace: wasi
      package: http
      interfaces: [incoming-handler]
      config:
        host: time-api.localhost.cosmonic.sh   # hostname for HTTP ingress routing
  volumes:
    - name: cache
      ephemeral: {}
```

### `localResources` (per component or service)

```yaml
localResources:
  memoryLimitMb: 128         # optional
  cpuLimit: 1                # optional
  environment:
    config:                  # literal env vars
      LOG_LEVEL: info
    configFrom:              # named config sources
      - name: my-config
    secretFrom:              # named secret references (register with cosmonic_set_secret)
      - name: db-password
  volumeMounts:
    - name: cache
      mountPath: /data
      readOnly: false
  allowedHosts:              # outbound HTTP allow-list
    - api.example.com
    - "*.s3.amazonaws.com"
```

- **`allowedHosts` is deny-by-default (fail-closed) on Cosmonic Desktop.** An empty or absent list
  blocks **all** outbound HTTP. List every host the component dials out to (hostname only — no scheme,
  no path; matched case-insensitively). This is the opposite of some upstream docs — trust the
  Desktop behavior.
- **Never inline secret values.** Register a reference with `cosmonic_set_secret`, then point
  `secretFrom: [{ name }]` at it.

### `hostInterfaces`

Each entry needs `namespace`, `package`, `interfaces`; optional `version`, `name`, `config`,
`configFrom`, `secretFrom`. Use `cosmonic_inspect <image>` to read a component's WIT world and wire
the exact interfaces it imports/exports.

Common interfaces:

```yaml
hostInterfaces:
  # Inbound HTTP (the HTTP trigger). config.host sets the ingress hostname.
  - namespace: wasi
    package: http
    interfaces: [incoming-handler]
    config:
      host: my-app.localhost.cosmonic.sh
      # host-aliases: "alt-one.localhost,alt-two.localhost"   # optional extra hostnames

  # Outbound HTTP (pair with localResources.allowedHosts on the component)
  - namespace: wasi
    package: http
    interfaces: [outgoing-handler]

  # Key-value store
  - namespace: wasi
    package: keyvalue
    interfaces: [store, atomics, batch]

  # Messaging
  - namespace: wasmcloud
    package: messaging
    version: "0.2.0"
    interfaces: [consumer, types]

  # Logging
  - namespace: wasi
    package: logging
    interfaces: [logging]
```

**Multi-backend binding:** when a component needs two implementations of the same
`namespace`+`package` (e.g. two `wasi:keyvalue` backends), give each entry a unique `name`
(DNS-label style, `[a-z0-9][a-z0-9-]*`); that name maps to the identifier passed to resource-opening
calls like `store::open("cache")`. `name` is optional otherwise.

---

## WorkloadDeployment

A scalable wrapper around a Workload. Implements the Kubernetes `/scale` subresource, so
`kubectl scale`, HPA, and KEDA work against it. `spec.replicas` defaults to 1. The daemon unwraps
`.spec.template.spec` (a full WorkloadSpec).

```yaml
apiVersion: runtime.wasmcloud.dev/v1alpha1
kind: WorkloadDeployment
metadata:
  name: hello-world
  namespace: default
spec:
  replicas: 3
  deployPolicy: RollingUpdate          # optional
  artifacts:                            # optional — bind Artifact(s) into the template
    - name: http-component
      artifactFrom:
        name: http-hello-world          # references an Artifact resource
  template:
    metadata:
      labels:
        app: hello-world
    spec:
      hostSelector:
        hostgroup: default
      components:
        - name: http-component
          image: ghcr.io/wasmcloud/components/http-hello-world-rust:0.1.0
          poolSize: 10
      hostInterfaces:
        - namespace: wasi
          package: http
          interfaces: [incoming-handler]
          config:
            host: hello-world.localhost.cosmonic.sh
```

---

## Artifact

Wraps an OCI image (with optional pull secret), fetches it into a NATS JetStream Object Store,
tracks revisions under `Status.ArtifactURL`, and auto-triggers rolling updates when a new image is
detected. Reference it from a `WorkloadDeployment` via `spec.artifacts[*].artifactFrom.name`.

```yaml
apiVersion: runtime.wasmcloud.dev/v1alpha1
kind: Artifact
metadata:
  name: http-hello-world
  namespace: default
spec:
  image: ghcr.io/wasmcloud/components/http-hello-world-rust:0.1.0
  imagePullSecret:
    name: ghcr-secret        # optional, for private registries
```

---

## WorkloadReplicaSet

Ensures N replicas run at once. Normally owned by a WorkloadDeployment; usable directly for granular
control. Same `spec.template.spec` shape as a Workload.

```yaml
apiVersion: runtime.wasmcloud.dev/v1alpha1
kind: WorkloadReplicaSet
metadata:
  name: hello-world-v1
  namespace: default
spec:
  replicas: 5
  template:
    metadata:
      labels: { app: hello-world, version: v1 }
    spec:
      hostSelector: { hostgroup: default }
      components:
        - name: http-component
          image: ghcr.io/wasmcloud/components/http-hello-world-rust:0.1.0
          poolSize: 10
      hostInterfaces:
        - namespace: wasi
          package: http
          interfaces: [incoming-handler]
          config: { host: hello-world.localhost.cosmonic.sh }
```

---

## Host

Defines a runtime host. Note: **no `spec` wrapper** — fields are at the resource root. You rarely
author this on Desktop (the daemon provides a `default` hostgroup).

```yaml
apiVersion: runtime.wasmcloud.dev/v1alpha1
kind: Host
metadata:
  name: host-sample
  namespace: default
  labels:
    hostgroup: default
hostId: NABCDEFGHIJKLMNOPQRSTUVWXYZ234567
hostname: host-sample.default
httpPort: 4000
```

---

## HTTP ingress & hostname routing (Desktop)

- The Desktop HTTP ingress listens on **`127.0.0.1:8200`**.
- The daemon's router reads the request **`Host` header, strips any `:port`**, and matches the bare
  hostname against each workload's `hostInterfaces[].config.host` (or an `HTTPTrigger`'s
  `ingress.host`).
- So a workload with `config.host: my-app.localhost.cosmonic.sh` is reachable at:
  ```bash
  curl http://my-app.localhost.cosmonic.sh:8200/
  # equivalently:
  curl -H 'Host: my-app.localhost.cosmonic.sh' http://127.0.0.1:8200/
  ```
- `*.localhost.cosmonic.sh` resolves to localhost — no `/etc/hosts` edits needed.
- Deploys do a blue-green cutover; HTTP invocations are counted per workload for scaling.

## Workload status values

`pending` → `starting` → `running` (also `completed`, `stopping`, `stopped`, `failed`).
Check with `cosmonic_list_workloads`; a `failed` workload reports `restarts` and a `message`.

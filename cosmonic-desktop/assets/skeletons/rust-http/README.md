# rust-http skeleton

A minimal, **builds-clean** Rust HTTP component for Cosmonic Desktop (Path B). Use it as a starting
point — `cp -r` it and edit.

```bash
cp -r assets/skeletons/rust-http /abs/path/<your-project>
cd /abs/path/<your-project>
# rename the crate in Cargo.toml + the .wasm name in .wash/config.yaml, then:
wash build
wash oci push --insecure oci-registry.localhost:8200/apps/<your-project>:0.1.0 \
  ./target/wasm32-wasip2/release/<your_crate>.wasm
# then author a Workload (references/recipes.md §6) and cosmonic_apply_workload
```

Routes: `/` serves `src/index.html`; `GET /api/echo?msg=hi` returns JSON. Helpers (`text`,
`json_error`, `query_param`) are panic-free under the strict workspace lints — see
`references/recipes.md` §2 before adding code. For other capability shapes (outbound HTTP, key-value,
multi-component), start here and apply the delta from `references/templates.md`.

# fastembed 7.3.0, patched for Ordin

This is the `fastembed` crate 7.3.0 (Apache-2.0, see `LICENSE`), copied from crates.io and
wired in with `[patch.crates-io]` in the workspace `Cargo.toml`. Only `src/`, `LICENSE` and
`Cargo.toml` are kept; the upstream `[[test]]` targets are removed from `Cargo.toml`.

## The one change

Every session is built with `with_auto_device(AutoDevicePolicy::PreferCPU)` (constant
`fastembed::DEVICE_POLICY`). `ort` otherwise sets ONNX Runtime's automatic device policy to
`MaxEfficiency`, and with no provider appended ONNX Runtime then picks a device by itself — on
macOS that is CoreML, which grew Ordin past 30 GB on 2026-12-17. `PreferCPU` never registers a
provider by itself, so the memory models run on the CPU on every platform (MemoryService.md
MEM-MD-7). The exact diff is `ordin-cpu-only.patch`.

## Upgrading fastembed

1. Copy the new version's `src/`, `LICENSE` and `Cargo.toml` here; delete its `[[test]]` entries.
2. `patch -p1 < ordin-cpu-only.patch` (fix by hand if it does not apply: the change is the
   `DEVICE_POLICY` constant, its `.with_auto_device(...)` call in `init_session_builder`, and its
   re-export in `lib.rs`).
3. Update the version in the workspace `fastembed` dependency, this README and the test
   `both_models_name_their_execution_provider` still passes.

# Agent Guide (`arduino-router`)

Async Rust client, streaming MessagePack-RPC codec, and virtual serial monitor for
`arduino-router` on **Arduino UNO Q** and **Arduino VENTUNO Q** (Linux MPU ↔ STM32 MCU
over `Arduino_RouterBridge` / `Arduino_RPClite`).

## Repo Map

- `src/codec.rs`, `src/value.rs`, `src/error.rs` — runtime-agnostic core (`default-features = false`).
- `src/serde_support.rs` — `Serde<T>`, `to_value`, `from_value` (`serde` feature).
- `src/client.rs`, `src/handler.rs`, `src/monitor.rs`, `src/reconnect.rs` — Tokio `Client`, `ManagedClient`, `MonitorStream` (`tokio` default feature).
- `tests/conformance.rs` — wire-vector, codec, serde, and async conformance suite.
- `tests/upstream_interop.rs`, `tests/interop/rpclite_peer/` — opt-in (`#[ignore]`) 3-way integration suite against real Go `arduino-router` and host-compiled C++ `Arduino_RPClite`.
- `examples/*.rs` + `examples/arduino/<Sketch>/` — paired Rust examples and Arduino sketches (`sketch.yaml` with `unoq` default + `ventunoq` profiles).
- `.github/upstream-versions.json`, `scripts/sync-upstream-versions.py` — single source of truth for pinned Arduino versions across CI, sketches, and docs.
- `.github/workflows/ci.yml`, `upstream-compat.yml`, `publish.yml` — PR CI, weekly upstream compatibility checks, and crates.io Trusted Publishing.

## Invariants

- `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, Rust edition `2021`, MSRV `1.75`.
- `Cargo.lock` is gitignored (library crate): never commit `Cargo.lock` or use `cargo publish --locked`.
- Every `src/lib.rs` doc link must build with `RUSTDOCFLAGS="-D warnings"` under `--no-default-features`, default features, and `--all-features`.
- Never drop `Value::F32` (`0xca`) vs `Value::F64` (`0xcb`) distinction or `Bytes` (`Bin`) vs `Vec<u8>` (`Array`) semantics.
- Never hand-edit `examples/arduino/*/sketch.yaml` or the `Verified against ...` line in `docs/arduino-q-interop.md`: update `.github/upstream-versions.json` via `python3 scripts/sync-upstream-versions.py --apply` (CI enforces `--check`).
- Keep real-upstream tests in `tests/upstream_interop.rs` marked `#[ignore]` so `cargo test` stays offline-friendly, and keep test Unix socket paths under `/tmp` (below macOS's 104-byte `sun_path` limit).

## Commands

```sh
# Rust CI matrix (add --offline in air-gapped sandboxes)
cargo fmt --check
cargo clippy --all-features --all-targets -- -D warnings
cargo check --no-default-features
cargo check --no-default-features --features serde
cargo check --no-default-features --features tracing
cargo test --no-default-features
cargo test --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-default-features --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps

# Arduino sketches (default profile: unoq; use -m ventunoq for VENTUNO Q)
arduino-cli compile examples/arduino/LedBlink
arduino-cli compile -m ventunoq examples/arduino/SerdeConfig

# Upstream version manifest & 3-way Go/C++ interop suite (opt-in)
python3 scripts/sync-upstream-versions.py --check
./scripts/run-upstream-interop.sh
```

## Read When Relevant

- [docs/arduino-q-interop.md](docs/arduino-q-interop.md) — wire gotchas (`(arg,)`, `f32`/`f64`, `Bytes`), `MSGPACK_DEFINE_MAP` key-value pairs, `Bridge.provide_safe` threading, active-low `LED_BUILTIN`, and `sketch.yaml` profiles.
- [docs/releasing.md](docs/releasing.md) — tag-based crates.io Trusted Publishing flow and release checklist.
- [examples/README.md](examples/README.md) — full index of paired Rust + Arduino examples.

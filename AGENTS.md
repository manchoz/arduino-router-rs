# Agent Guide (`arduino-router`)

Async Rust client, streaming MessagePack-RPC codec, and virtual serial monitor for
`arduino-router` on **Arduino UNO Q** and **Arduino VENTUNO Q** (Linux MPU ↔ STM32 MCU
over `Arduino_RouterBridge` / `Arduino_RPClite`).

## Repo Map

- `src/codec.rs`, `src/value.rs`, `src/error.rs` — runtime-agnostic core (`default-features = false`).
- `src/serde_support.rs` — `Serde<T>`, `to_value`, `from_value` (`serde` feature).
- `src/client.rs`, `src/handler.rs`, `src/monitor.rs`, `src/reconnect.rs` — Tokio `Client`, `ManagedClient`, `MonitorStream` (`tokio` default feature).
- `tests/conformance.rs` — wire-vector, codec, serde, and async conformance suite.
- `examples/*.rs` + `examples/arduino/<Sketch>/` — paired Rust examples and Arduino sketches (`sketch.yaml` with `unoq` default + `ventunoq` profiles).
- `.github/workflows/ci.yml`, `publish.yml` — reusable CI + crates.io Trusted Publishing.

## Invariants

- `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, Rust edition `2021`, MSRV `1.75`.
- `Cargo.lock` is gitignored (library crate): never commit `Cargo.lock` or use `cargo publish --locked`.
- Every `src/lib.rs` doc link must build with `RUSTDOCFLAGS="-D warnings"` under `--no-default-features`, default features, and `--all-features`.
- Never drop `Value::F32` (`0xca`) vs `Value::F64` (`0xcb`) distinction or `Bytes` (`Bin`) vs `Vec<u8>` (`Array`) semantics.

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
```

## Read When Relevant

- [docs/arduino-q-interop.md](docs/arduino-q-interop.md) — wire gotchas (`(arg,)`, `f32`/`f64`, `Bytes`), `MSGPACK_DEFINE_MAP` key-value pairs, `Bridge.provide_safe` threading, active-low `LED_BUILTIN`, and `sketch.yaml` profiles.
- [docs/releasing.md](docs/releasing.md) — tag-based crates.io Trusted Publishing flow and release checklist.
- [examples/README.md](examples/README.md) — full index of paired Rust + Arduino examples.

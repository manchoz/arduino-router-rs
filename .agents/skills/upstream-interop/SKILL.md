---
name: upstream-interop
description: >-
  Run, debug, and update the 3-way Rust <-> Go arduino-router <-> C++ Arduino_RPClite
  integration test harness and pinned Arduino upstream versions. Use when testing new
  releases of arduino-router, Arduino_RPClite, Arduino_RouterBridge, or arduino:zephyr,
  debugging PTY/C++ shim failures, or bumping .github/upstream-versions.json.
---

# Upstream Interop & Version Maintenance

Use this runbook when running or updating the real-upstream compatibility harness
(`tests/upstream_interop.rs` + `tests/interop/rpclite_peer/`) or bumping pinned
Arduino versions in `.github/upstream-versions.json`.

## Running the 3-Way Suite

- **Pinned versions (default):**
  ```sh
  ./scripts/run-upstream-interop.sh
  ```
- **Test a specific upstream tag or `main`:**
  ```sh
  ARDUINO_ROUTER_REF=v0.11.0 ARDUINO_RPCLITE_REF=0.4.0 ./scripts/run-upstream-interop.sh
  ```
- **In sandboxed environments (split network fetch from local build/test):**
  1. Clone upstream repos into `target/upstream-interop/src/` and build `arduino-router` with `go build -ldflags "-X main.Version=<tag>"`.
  2. Compile `rpclite_peer` via `scripts/build-rpclite-peer.sh`.
  3. Run `ARDUINO_ROUTER_BIN=... RPCLITE_PEER_BIN=... EXPECTED_ROUTER_VERSION=<tag> cargo test --all-features --test upstream_interop -- --ignored --test-threads=1 --nocapture`.

## Bumping Pinned Upstream Versions

Never edit `sketch.yaml` files or the `Verified against ...` line in `docs/arduino-q-interop.md` manually. Use:

```sh
python3 scripts/sync-upstream-versions.py --apply \
  --arduino-router <ver> \
  --arduino-router-bridge <ver> \
  --arduino-rpclite <ver> \
  --arduino-zephyr <ver>
python3 scripts/sync-upstream-versions.py --check
```

## Known Interop & Host-Shim Pitfalls

1. **Host `Arduino.h` shim (`tests/interop/rpclite_peer/shim/Arduino.h`):**
   - Do **not** `#define ARDUINO`: leaving it undefined makes `MsgPack`, `DebugLog`, `ArxTypeTraits`, and `ArxContainer` use standard C++17 STL (`std::string`, `std::vector`, `std::map`).
   - `Arduino_RPClite >= 0.4.0` requires `millis()` in `Arduino.h`, `Stream::flush()` in `SerialTransport.h`, and `ITransport::flush()`. Omit `override` on `FdTransport::flush()` in `tests/interop/rpclite_peer/main.cpp` so the same peer compiles cleanly against both `0.3.1` and `0.4.0+`.
2. **`MsgPack 0.4.2` host C++17 type nuances:**
   - Under libstdc++ (`ARX_HAVE_LIBSTDCPLUSPLUS >= 201103L`), `MsgPack::arr_t<uint8_t>` and `MsgPack::bin_t<uint8_t>` both alias `std::vector<uint8_t>` and unpack as MessagePack `Bin`. Use `MsgPack::arr_t<int32_t>` (or another non-`uint8_t` element type) to exercise MessagePack `Array` decoding.
   - Host `MsgPack::Unpacker::unpackNumber<float>()` coerces `f64` to `float` on libstdc++; test `ErrorCode::MalformedCall` (`253`) using an incompatible type (such as `String`) or wrong arity.
3. **`arduino-router` PTY & Unix socket handshake:**
   - `go.bug.st/serial.Open` requires a raw PTY (`openpty` + `cfmakeraw`), not a pipe/FIFO.
   - Wait for `"Opened serial connection"` in `arduino-router --verbose` stderr before signaling `rpclite_peer` (`GO\n`) to send `$/reset` and `$/register`, preventing `tcsetattr` races.
   - Keep Unix socket paths short under `/tmp` to stay well below macOS's 104-byte `sun_path` limit.
4. **CI caching & `Swatinem/rust-cache@v2` (`WORK_DIR` isolation):**
   - In GitHub Actions jobs using `Swatinem/rust-cache@v2`, always set `WORK_DIR: ${{ runner.temp }}/upstream-interop` (never `target/upstream-interop`). `rust-cache` prunes non-Cargo files under `target/` and leaves empty `.git/` directory skeletons that break subsequent checkouts.
   - In `scripts/run-upstream-interop.sh`, validate `$dest/.git/HEAD` and `$dest/.git/config` with explicit `--git-dir`/`--work-tree` so `git` can never walk up into the parent repository, and `rm -rf "$dest"` before cloning if invalid.
5. **`upstream-compat.yml` automated PR creation:**
   - Opening the version-bump PR with `GITHUB_TOKEN` requires enabling **Settings → Actions → General → Workflow permissions → "Allow GitHub Actions to create and approve pull requests"** in addition to `pull-requests: write` in YAML.
   - PRs created with `GITHUB_TOKEN` do not auto-trigger `on: pull_request` workflows (`ci.yml`); close/reopen the PR or push a commit if you want `ci.yml` to run on it.

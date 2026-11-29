# Arduino UNO Q & VENTUNO Q Interoperability Reference

Verified against `arduino-router` `0.11.0`, `arduino:zephyr` `1.1.0`, `Arduino_RouterBridge` `0.4.4`, `Arduino_RPClite` `0.3.1`, and `MsgPack` `0.4.2`.

## Architecture

```text
+-----------------------+    Unix / TCP     +------------------+     UART      +--------------------------+
| Rust App (Linux MPU)  | <===============> |  arduino-router  | <===========> | STM32 MCU Sketch (.ino)  |
| Client/ManagedClient  | /var/run/arduino- |   (Go daemon)    |    Serial1    |  Arduino_RouterBridge    |
| MonitorStream         |   router.sock     |  127.0.0.1:7500  |               |  Bridge / Monitor        |
+-----------------------+                   +------------------+               +--------------------------+
```

- **RPC socket:** `/var/run/arduino-router.sock` (or `$ARDUINO_ROUTER_SOCKET`) on Linux; TCP fallback (`127.0.0.1:8800`) on non-Unix hosts.
- **Virtual serial monitor:** TCP `127.0.0.1:7500` via `MonitorStream` (maps to `Monitor` on the MCU via `mon/read` and `mon/write`).

## MessagePack-RPC Wire Rules

- **Positional tuple parameters:** `()` sends `0` args, `(arg,)` *(trailing comma required)* sends `1` arg, tuples up to 8 elements are supported, and `Vec<Value>` handles dynamic arities.
- **`Bytes` vs `Vec<u8>`:**
  - `Vec<u8>` encodes as a MessagePack `Array` of `u8` (matches `MsgPack::arr_t<uint8_t>` in `Arduino_RPClite`).
  - `Bytes` encodes as a MessagePack `Bin` payload (required by `mon/write` and binary RPCs).
- **Strict `f32` (`0xca`) vs `f64` (`0xcb`):**
  - C++ `Arduino_RPClite` checks exact wire types and rejects `f64` (`0xcb`) when a sketch function expects `float` (`ErrorCode::MalformedCall`, code `253`).
  - Pass Rust `f32` / `Value::F32` for C++ `float`, and Rust `f64` / `Value::F64` for C++ `double`.

## Typed Structs (`Serde<T>` ↔ `MSGPACK_DEFINE_MAP`)

With `features = ["serde"]`, `Serde<T>` serializes a Rust struct as a MessagePack `Map` whose keys are the struct field names in declaration order.

Arduino's `MsgPack` library (`hideakitai/MsgPack`) **does not** stringify C++ member names in `MSGPACK_DEFINE_MAP`. Its `to_map` and `from_map` require an **even** number of alternating `key, value` fields—passing bare field names like `MSGPACK_DEFINE_MAP(interval_ms, enabled, duty_cycle)` compiles silently and fails at runtime (`3 % 2 != 0`).

**Correct pairing** (see [`examples/serde_config.rs`](../examples/serde_config.rs) and [`examples/arduino/SerdeConfig/SerdeConfig.ino`](../examples/arduino/SerdeConfig/SerdeConfig.ino)):

```rust
#[derive(Debug, Serialize, Deserialize)]
struct BlinkConfig {
    interval_ms: u32,
    enabled: bool,
    duty_cycle: f32, // matches C++ `float`
}
```

```cpp
struct BlinkConfig {
  MsgPack::str_t k_interval { "interval_ms" };
  uint32_t interval_ms { 500 };
  MsgPack::str_t k_enabled { "enabled" };
  bool enabled { true };
  MsgPack::str_t k_duty { "duty_cycle" };
  float duty_cycle { 0.5f };

  MSGPACK_DEFINE_MAP(k_interval, interval_ms, k_enabled, enabled, k_duty, duty_cycle);
};
```

Keep field order identical on both sides (`from_map` unpacks pairs sequentially).

## MCU Threading (`Bridge.provide` vs `Bridge.provide_safe`)

- `Bridge.begin()` spawns a background Zephyr RTOS thread (`"bridge"`).
- **`Bridge.provide(name, fn)`** runs `fn` on that background thread concurrently with `loop()`. Safe only for stateless callbacks or callbacks that do not share mutable state with `loop()`.
- **`Bridge.provide_safe(name, fn)`** dispatches `fn` on the main `loop()` thread via `__loopHook()` between iterations of `loop()`. Always use `Bridge.provide_safe` when callbacks read or write globals also used in `loop()`, and avoid long `delay(...)` calls in `loop()` so RPC latency stays low.
- **No re-entrant `Bridge.call` on the MCU:** Calling `Bridge.call(...)` from inside an MCU RPC callback can deadlock MCU–CPU IPC (per `Arduino_RouterBridge`). *(On the Rust host side, re-entrant `client.call(...)` inside a handler is safe and never deadlocks.)*

## UNO Q & VENTUNO Q Hardware Notes

- **`LED_BUILTIN` is active-low:** On both UNO Q (`led3_green`, PH11) and VENTUNO Q (`green_led_0`, PG6) under `arduino:zephyr` `1.1.0`, the onboard green LED is wired active-low while `pinMode(LED_BUILTIN, OUTPUT)` drives raw pin voltage:
  - `digitalWrite(LED_BUILTIN, LOW)` → LED **ON**
  - `digitalWrite(LED_BUILTIN, HIGH)` → LED **OFF**
- **Analog inputs (`A0`):** Default `analogReadResolution` is 10-bit (`0..=1023`). Do not call `pinMode(A0, INPUT)` before `analogRead(A0)`; `analogRead` manages analog pinctrl automatically.
- **UART bandwidth:** Keep high-frequency clocks or sub-millisecond telemetry off the router socket—the MCU link is a serial UART bridge.

## Arduino CLI & `sketch.yaml`

Every sketch under [`examples/arduino/`](../examples/arduino/) includes a `sketch.yaml` defining:
- `unoq` *(default)* — `arduino:zephyr:unoq`
- `ventunoq` — `arduino:zephyr:ventunoq` (requires `arduino:zephyr >= 1.1.0`)

```sh
# UNO Q (uses default_profile: unoq)
arduino-cli compile --upload examples/arduino/LedBlink

# VENTUNO Q
arduino-cli compile -m ventunoq --upload examples/arduino/LedBlink
```

## Upstream Compatibility Verification

Pinned Arduino dependency versions live in [`.github/upstream-versions.json`](../.github/upstream-versions.json) and are synced across all `sketch.yaml` files and this document via `scripts/sync-upstream-versions.py`:

```sh
python3 scripts/sync-upstream-versions.py --check
./scripts/run-upstream-interop.sh
```

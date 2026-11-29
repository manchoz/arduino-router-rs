# Examples (Rust + Arduino UNO Q / VENTUNO Q)

Every Rust example in this directory has a matching, board-agnostic Arduino sketch under [`arduino/`](arduino/) that works on both **Arduino UNO Q** (`arduino:zephyr:unoq`) and **Arduino VENTUNO Q** (`arduino:zephyr:ventunoq`) via [`Arduino_RouterBridge`](https://github.com/arduino-libraries/Arduino_RouterBridge).

Each sketch includes a [`sketch.yaml`](https://docs.arduino.cc/arduino-cli/sketch-project-file/) project file with two build profiles:

- `unoq` *(default)* — `arduino:zephyr:unoq`
- `ventunoq` — `arduino:zephyr:ventunoq`

## Example Index

| Rust Example | Arduino Sketch | What It Demonstrates |
| :--- | :--- | :--- |
| [`basic_client.rs`](basic_client.rs) | [`arduino/BasicClient`](arduino/BasicClient/BasicClient.ino) | Basic `Client::call` (`ping`) and `Client::notify` (`status/led`). |
| [`provide_handler.rs`](provide_handler.rs) | [`arduino/ProvideHandler`](arduino/ProvideHandler/ProvideHandler.ino) | Rust `ManagedClient` exposing `math/add` and `math/div` called from the MCU. |
| [`monitor.rs`](monitor.rs) | [`arduino/MonitorBasic`](arduino/MonitorBasic/MonitorBasic.ino) | Basic `MonitorStream` read/write over TCP (`127.0.0.1:7500`). |
| [`led_blink.rs`](led_blink.rs) | [`arduino/LedBlink`](arduino/LedBlink/LedBlink.ino) | Arduino "Hello World": Rust toggles `LED_BUILTIN` (`led/set`) and queries state (`led/get`). |
| [`sensor_stream.rs`](sensor_stream.rs) | [`arduino/SensorStream`](arduino/SensorStream/SensorStream.ino) | MCU pushes periodic `analogRead(A0)` + `float` voltage telemetry to a Rust `ManagedClient` (`f32` wire fidelity). |
| [`monitor_echo.rs`](monitor_echo.rs) | [`arduino/MonitorEcho`](arduino/MonitorEcho/MonitorEcho.ino) | Interactive stdin/stdout console over `MonitorStream` (`ping`, `led on`, `led off`, `status`). |
| [`serde_config.rs`](serde_config.rs) | [`arduino/SerdeConfig`](arduino/SerdeConfig/SerdeConfig.ino) | Typed struct RPC using Rust `Serde<T>` (`--features serde`) and C++ `MSGPACK_DEFINE_MAP`. |

## 1. Compile & Upload an Arduino Sketch

Because each `sketch.yaml` defines `default_profile: unoq`, **UNO Q** users don't need to pass `--fqbn` or `-m`:

```sh
# Arduino UNO Q (uses default profile `unoq`)
arduino-cli compile --upload examples/arduino/LedBlink

# Arduino VENTUNO Q
arduino-cli compile -m ventunoq --upload examples/arduino/LedBlink
```

*(If uploading over a specific port, add `-p <PORT>`. You can also open any `.ino` file directly in Arduino IDE or Arduino App Lab.)*

## 2. Run the Paired Rust Example

On the board's Linux side (where `arduino-router` is running on `/var/run/arduino-router.sock`):

```sh
cargo run --example led_blink
cargo run --example sensor_stream
cargo run --example monitor_echo
cargo run --example serde_config --features serde
```

And for the core examples:

```sh
cargo run --example basic_client
cargo run --example provide_handler
cargo run --example monitor
```

## UNO Q & VENTUNO Q Notes

- **`LED_BUILTIN` is active-low** (`LOW` = on, `HIGH` = off) on both UNO Q and VENTUNO Q (`arduino:zephyr` `1.1.0`).
- **Use `Bridge.provide_safe`** whenever an MCU RPC callback shares state with `loop()` (see [`SerdeConfig.ino`](arduino/SerdeConfig/SerdeConfig.ino)).
- **`MSGPACK_DEFINE_MAP` requires key-value pairs** in Arduino's `MsgPack` library when pairing C++ structs with Rust `Serde<T>`.
- **`ventunoq` profile** requires `arduino:zephyr >= 1.1.0`.

See [docs/arduino-q-interop.md](../docs/arduino-q-interop.md) for the full interop reference.

//! Sends and receives typed structs using `Serde<T>` (`features = ["serde"]`).
//!
//! Matches a C++ struct annotated with `MSGPACK_DEFINE_MAP(...)` on the MCU.
//! Note the use of `f32` to match C++ `float` cleanly.
//!
//! Companion Arduino sketch: `examples/arduino/SerdeConfig/SerdeConfig.ino`.

use arduino_router::{Client, Result, Serde};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BlinkConfig {
    interval_ms: u32,
    enabled: bool,
    duty_cycle: f32,
}

#[tokio::main]
async fn main() -> Result<()> {
    #[cfg(unix)]
    let client = Client::connect_unix_default().await?;
    #[cfg(not(unix))]
    let client = Client::connect_tcp("127.0.0.1:8800").await?;

    let current: Serde<BlinkConfig> = client.call("config/get", ()).await?;
    println!("Current MCU config: {:?}", current.0);

    let updated = BlinkConfig {
        interval_ms: 250,
        enabled: true,
        duty_cycle: 0.5_f32,
    };
    let applied: Serde<BlinkConfig> = client.call("config/set", (Serde(updated),)).await?;
    println!("Applied MCU config: {:?}", applied.0);

    client.close().await;
    Ok(())
}

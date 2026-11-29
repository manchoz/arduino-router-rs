//! Controls `LED_BUILTIN` on an Arduino UNO Q or VENTUNO Q via `arduino-router`.
//!
//! Companion Arduino sketch: `examples/arduino/LedBlink/LedBlink.ino`.

use std::time::Duration;

use arduino_router::{Client, Result};

#[tokio::main]
async fn main() -> Result<()> {
    #[cfg(unix)]
    let client = Client::connect_unix_default().await?;
    #[cfg(not(unix))]
    let client = Client::connect_tcp("127.0.0.1:8800").await?;

    let initial: bool = client.call("led/get", ()).await?;
    println!("Initial LED state: {initial}");

    for cycle in 1..=5 {
        client.notify("led/set", (true,)).await?;
        let on: bool = client.call("led/get", ()).await?;
        println!("[{cycle}/5] LED -> {on}");
        tokio::time::sleep(Duration::from_millis(500)).await;

        client.notify("led/set", (false,)).await?;
        let off: bool = client.call("led/get", ()).await?;
        println!("[{cycle}/5] LED -> {off}");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    client.close().await;
    Ok(())
}

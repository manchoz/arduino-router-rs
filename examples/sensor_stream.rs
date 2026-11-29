//! Receives periodic sensor telemetry pushed from an Arduino UNO Q or VENTUNO Q.
//!
//! Demonstrates `ManagedClient` auto-reconnect and strict `f32` wire fidelity with
//! C++ `float` parameters in `Arduino_RouterBridge`.
//!
//! Companion Arduino sketch: `examples/arduino/SensorStream/SensorStream.ino`.

use arduino_router::{LifecycleEvent, ManagedClient, ReconnectPolicy};

#[tokio::main]
async fn main() {
    #[cfg(unix)]
    let builder = ManagedClient::builder_unix("/var/run/arduino-router.sock");
    #[cfg(not(unix))]
    let builder = ManagedClient::builder_tcp("127.0.0.1:8800");

    let managed = builder
        .reconnect_policy(ReconnectPolicy::default())
        .provide(
            "sensor/reading",
            |uptime_ms: u32, raw: i32, volts: f32| async move {
                println!("uptime={uptime_ms}ms  A0_raw={raw}  volts={volts:.3}V");
            },
        )
        .spawn();

    let mut events = managed.subscribe_events();
    let event_task = tokio::spawn(async move {
        while let Ok(ev) = events.recv().await {
            match ev {
                LifecycleEvent::Connected => {
                    println!("Connected and registered `sensor/reading` (press Ctrl+C to quit)");
                }
                LifecycleEvent::Disconnected { reason } => {
                    println!("Disconnected: {reason}");
                }
                LifecycleEvent::ConnectFailed { error, next_retry } => {
                    println!("Connect failed ({error}); retrying in {next_retry:?}");
                }
                LifecycleEvent::RegisterFailed { method, error } => {
                    eprintln!("Failed registering `{method}`: {error}");
                }
            }
        }
    });

    let _ = tokio::signal::ctrl_c().await;
    println!("\nShutting down...");
    managed.shutdown().await;
    let _ = event_task.await;
}

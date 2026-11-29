//! Exposes `math/add` and `math/div` RPC handlers using `ManagedClient`.
//!
//! Companion Arduino sketch: `examples/arduino/ProvideHandler/ProvideHandler.ino`.

use arduino_router::{LifecycleEvent, ManagedClient, ReconnectPolicy, RpcError};

#[tokio::main]
async fn main() {
    #[cfg(unix)]
    let builder = ManagedClient::builder_unix("/var/run/arduino-router.sock");
    #[cfg(not(unix))]
    let builder = ManagedClient::builder_tcp("127.0.0.1:8800");

    let managed = builder
        .reconnect_policy(ReconnectPolicy::default())
        .provide("math/add", |a: i32, b: i32| async move {
            let sum = a + b;
            println!("math/add({a}, {b}) -> {sum}");
            sum
        })
        .provide("math/div", |a: f64, b: f64| async move {
            if b == 0.0 {
                println!("math/div({a}, {b}) -> error: division by zero");
                Err(RpcError::invalid_params("division by zero"))
            } else {
                let quotient = a / b;
                println!("math/div({a}, {b}) -> {quotient}");
                Ok(quotient)
            }
        })
        .spawn();

    let mut events = managed.subscribe_events();
    let monitor = tokio::spawn(async move {
        while let Ok(ev) = events.recv().await {
            match ev {
                LifecycleEvent::Connected => {
                    println!("Bridge connected and routes registered (press Ctrl+C to quit)");
                }
                LifecycleEvent::Disconnected { reason } => println!("Disconnected: {reason}"),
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
    let _ = monitor.await;
}

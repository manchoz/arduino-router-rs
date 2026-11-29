//! Interactive virtual serial monitor console over `MonitorStream` (`127.0.0.1:7500`).
//!
//! Type commands (`ping`, `led on`, `led off`, `status`, or any text) and press Enter.
//!
//! Companion Arduino sketch: `examples/arduino/MonitorEcho/MonitorEcho.ino`.

use arduino_router::MonitorStream;
use tokio::io::{self, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

#[tokio::main]
async fn main() -> io::Result<()> {
    let mon = MonitorStream::connect_default().await?;
    println!("Connected to virtual serial monitor (127.0.0.1:7500).");
    println!("Type a command (ping, led on, led off, status) and press Enter. Ctrl+C to quit.");

    let (mut mon_reader, mut mon_writer) = io::split(mon);
    let mut stdin_lines = BufReader::new(io::stdin()).lines();
    let mut stdout = io::stdout();
    let mut buf = [0u8; 512];

    loop {
        tokio::select! {
            read_res = mon_reader.read(&mut buf) => {
                let n = read_res?;
                if n == 0 {
                    println!("\nMonitor stream closed by router.");
                    break;
                }
                stdout.write_all(&buf[..n]).await?;
                stdout.flush().await?;
            }
            line_res = stdin_lines.next_line() => {
                match line_res? {
                    Some(line) => {
                        mon_writer.write_all(line.as_bytes()).await?;
                        mon_writer.write_all(b"\n").await?;
                        mon_writer.flush().await?;
                    }
                    None => break,
                }
            }
            _ = tokio::signal::ctrl_c() => {
                println!("\nClosing monitor.");
                break;
            }
        }
    }

    Ok(())
}

//! Opt-in integration tests against real upstream `arduino-router` (Go daemon)
//! and host-compiled `Arduino_RPClite` (C++ peer over a POSIX PTY).
//!
//! All tests are marked `#[ignore]` so normal `cargo test` stays fast and offline-friendly.
//! Run via `scripts/run-upstream-interop.sh` or:
//! `ARDUINO_ROUTER_BIN=... RPCLITE_PEER_BIN=... cargo test --all-features --test upstream_interop -- --ignored --test-threads=1`

#![cfg(all(unix, feature = "tokio", feature = "serde"))]
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use arduino_router::{
    Bytes, Client, Error, ErrorCode, LifecycleEvent, ManagedClient, MonitorStream, ReconnectPolicy,
    RpcError, Serde,
};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct BlinkConfig {
    interval_ms: u32,
    enabled: bool,
    duty_cycle: f32,
}

fn temp_dir(prefix: &str) -> PathBuf {
    // Keep path short so Unix domain sockets stay well below macOS's 104-byte sun_path limit.
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let base = Path::new("/tmp");
    let root = if base.is_dir() {
        base.to_path_buf()
    } else {
        std::env::temp_dir()
    };
    let dir = root.join(format!("{prefix}-{}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn free_loopback_addr() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral loopback port");
    let port = listener.local_addr().expect("local_addr").port();
    format!("127.0.0.1:{port}")
}

fn require_router_bin() -> PathBuf {
    let val = std::env::var("ARDUINO_ROUTER_BIN").expect(
        "ARDUINO_ROUTER_BIN must be set to run upstream_interop tests (or use scripts/run-upstream-interop.sh)",
    );
    PathBuf::from(val)
}

fn require_peer_bin() -> PathBuf {
    let val = std::env::var("RPCLITE_PEER_BIN").expect(
        "RPCLITE_PEER_BIN must be set to run 3-way upstream_interop tests (or use scripts/run-upstream-interop.sh)",
    );
    PathBuf::from(val)
}

struct RouterProcess {
    child: Child,
    socket_path: PathBuf,
    monitor_addr: String,
    temp_dir: Option<PathBuf>,
    logs: Arc<Mutex<VecDeque<String>>>,
}

impl RouterProcess {
    async fn start(serial_pty: Option<&str>, socket_override: Option<PathBuf>) -> Self {
        let bin = require_router_bin();
        let (temp_dir, socket_path) = match socket_override {
            Some(path) => (None, path),
            None => {
                let dir = temp_dir("ar-t");
                let sock = dir.join("r.sock");
                (Some(dir), sock)
            }
        };
        let _ = std::fs::remove_file(&socket_path);
        let monitor_addr = free_loopback_addr();

        let mut cmd = Command::new(&bin);
        cmd.arg("--verbose")
            .arg("--unix-port")
            .arg(&socket_path)
            .arg("--monitor-port")
            .arg(&monitor_addr)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        if let Some(pty) = serial_pty {
            cmd.arg("--serial-port")
                .arg(pty)
                .arg("--serial-baudrate")
                .arg("115200");
        }

        let mut child = cmd
            .spawn()
            .unwrap_or_else(|e| panic!("failed to spawn {}: {e}", bin.display()));
        let stderr = child.stderr.take().expect("router stderr piped");

        let logs = Arc::new(Mutex::new(VecDeque::with_capacity(200)));
        let logs_bg = Arc::clone(&logs);
        let (serial_tx, serial_rx) = oneshot::channel::<()>();
        let mut serial_tx = Some(serial_tx);

        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if line.contains("Opened serial connection") {
                    if let Some(tx) = serial_tx.take() {
                        let _ = tx.send(());
                    }
                }
                let mut guard = logs_bg.lock().expect("logs lock");
                if guard.len() >= 200 {
                    guard.pop_front();
                }
                guard.push_back(line);
            }
        });

        let mut proc_guard = Self {
            child,
            socket_path: socket_path.clone(),
            monitor_addr,
            temp_dir,
            logs,
        };

        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Ok(Some(status)) = proc_guard.child.try_wait() {
                panic!(
                    "arduino-router exited early ({status}) before socket {} was ready; logs:\n{}",
                    socket_path.display(),
                    proc_guard.dump_logs()
                );
            }
            if socket_path.exists() {
                if let Ok(client) = Client::connect_unix(&socket_path).await {
                    client.close().await;
                    break;
                }
            }
            if Instant::now() >= deadline {
                panic!(
                    "timed out waiting for arduino-router Unix socket {}; logs:\n{}",
                    socket_path.display(),
                    proc_guard.dump_logs()
                );
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        if serial_pty.is_some() {
            tokio::time::timeout(Duration::from_secs(10), serial_rx)
                .await
                .unwrap_or_else(|_| {
                    panic!(
                        "timed out waiting for arduino-router to open serial PTY; logs:\n{}",
                        proc_guard.dump_logs()
                    )
                })
                .expect("router stderr closed before opening serial PTY");
        }

        proc_guard
    }

    fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    fn monitor_addr(&self) -> &str {
        &self.monitor_addr
    }

    fn dump_logs(&self) -> String {
        self.logs
            .lock()
            .expect("logs lock")
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Drop for RouterProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.socket_path);
        if let Some(dir) = &self.temp_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

struct RpcLitePeerProcess {
    child: Child,
    stdin: ChildStdin,
    stdout_rx: std::sync::mpsc::Receiver<String>,
    pty_path: String,
    stderr_logs: Arc<Mutex<VecDeque<String>>>,
}

impl RpcLitePeerProcess {
    fn spawn_pty() -> Self {
        let bin = require_peer_bin();
        let mut child = Command::new(&bin)
            .arg("--create-pty")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("failed to spawn {}: {e}", bin.display()));

        let stdin = child.stdin.take().expect("peer stdin piped");
        let stdout = child.stdout.take().expect("peer stdout piped");
        let stderr = child.stderr.take().expect("peer stderr piped");

        let (stdout_tx, stdout_rx) = std::sync::mpsc::channel::<String>();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let _ = stdout_tx.send(line);
            }
        });

        let stderr_logs = Arc::new(Mutex::new(VecDeque::with_capacity(200)));
        let stderr_bg = Arc::clone(&stderr_logs);
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let mut guard = stderr_bg.lock().expect("peer stderr lock");
                if guard.len() >= 200 {
                    guard.pop_front();
                }
                guard.push_back(line);
            }
        });

        let line = stdout_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("timed out waiting for PTY path from rpclite_peer");
        let pty_path = line
            .strip_prefix("PTY ")
            .unwrap_or_else(|| panic!("unexpected rpclite_peer banner: {line}"))
            .trim()
            .to_string();

        Self {
            child,
            stdin,
            stdout_rx,
            pty_path,
            stderr_logs,
        }
    }

    fn pty_path(&self) -> &str {
        &self.pty_path
    }

    fn start_and_wait_registered(&mut self) {
        self.stdin.write_all(b"GO\n").expect("write GO to peer");
        self.stdin.flush().expect("flush GO to peer");

        let line = self
            .stdout_rx
            .recv_timeout(Duration::from_secs(15))
            .unwrap_or_else(|e| {
                panic!(
                    "timed out waiting for REGISTERED from rpclite_peer ({e}); stderr:\n{}",
                    self.dump_stderr()
                )
            });
        assert_eq!(
            line.trim(),
            "REGISTERED",
            "unexpected rpclite_peer line: {line}; stderr:\n{}",
            self.dump_stderr()
        );
    }

    fn dump_stderr(&self) -> String {
        self.stderr_logs
            .lock()
            .expect("peer stderr lock")
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Drop for RpcLitePeerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tokio::test]
#[ignore = "requires ARDUINO_ROUTER_BIN; run via scripts/run-upstream-interop.sh"]
async fn real_router_builtin_control_and_errors() {
    let router = RouterProcess::start(None, None).await;
    let client1 = Client::connect_unix(router.socket_path())
        .await
        .expect("connect client1");
    let client2 = Client::connect_unix(router.socket_path())
        .await
        .expect("connect client2");

    let version = client1.version().await.expect("$/version");
    assert!(!version.is_empty(), "router version must be non-empty");
    if let Ok(expected) = std::env::var("EXPECTED_ROUTER_VERSION") {
        if expected != "main" {
            assert_eq!(version, expected, "unexpected $/version output");
        }
    }

    client1
        .provide(
            "host/echo",
            |msg: String| async move { Ok::<_, RpcError>(msg) },
        )
        .await
        .expect("provide host/echo");

    let echoed: String = client2
        .call("host/echo", ("uno-q".to_string(),))
        .await
        .expect("call host/echo");
    assert_eq!(echoed, "uno-q");

    let dup_err = client2
        .register("host/echo")
        .await
        .expect_err("duplicate $/register must fail");
    match dup_err {
        Error::Rpc(rpc) => assert_eq!(rpc.code, ErrorCode::RouteAlreadyExists),
        other => panic!("expected Error::Rpc(RouteAlreadyExists), got {other:?}"),
    }

    let missing_err = client2
        .call::<_, String>("no/such/method", ())
        .await
        .expect_err("missing method must fail");
    match missing_err {
        Error::Rpc(rpc) => assert_eq!(rpc.code, ErrorCode::MethodNotAvailable),
        other => panic!("expected Error::Rpc(MethodNotAvailable), got {other:?}"),
    }

    let unprovided = client1
        .unprovide("host/echo")
        .await
        .expect("$/unregister host/echo");
    assert!(unprovided);

    let after_unprovide = client2
        .call::<_, String>("host/echo", ("x".to_string(),))
        .await
        .expect_err("method should be unavailable after unprovide");
    match after_unprovide {
        Error::Rpc(rpc) => assert_eq!(rpc.code, ErrorCode::MethodNotAvailable),
        other => panic!("expected Error::Rpc(MethodNotAvailable), got {other:?}"),
    }

    client1
        .provide("host/reset_me", || async { Ok::<_, RpcError>(true) })
        .await
        .expect("provide host/reset_me");
    assert!(client1.reset().await.expect("$/reset"));

    let after_reset = client2
        .call::<_, bool>("host/reset_me", ())
        .await
        .expect_err("method should be unavailable after $/reset");
    match after_reset {
        Error::Rpc(rpc) => assert_eq!(rpc.code, ErrorCode::MethodNotAvailable),
        other => panic!("expected Error::Rpc(MethodNotAvailable), got {other:?}"),
    }

    assert!(client2
        .set_max_msg_size(256)
        .await
        .expect("$/setMaxMsgSize"));
    client1
        .provide("host/big", |s: String| async move { Ok::<_, RpcError>(s) })
        .await
        .expect("provide host/big");
    let oversized = "a".repeat(512);
    let size_err = client2
        .call::<_, String>("host/big", (oversized,))
        .await
        .expect_err("oversized payload must fail");
    match size_err {
        Error::Rpc(rpc) => assert_eq!(rpc.code, ErrorCode::BufferLimitExceeded),
        other => panic!("expected Error::Rpc(BufferLimitExceeded), got {other:?}"),
    }

    client1.close().await;
    client2.close().await;
}

#[tokio::test]
#[ignore = "requires ARDUINO_ROUTER_BIN; run via scripts/run-upstream-interop.sh"]
async fn real_router_monitor_stream_round_trip() {
    let router = RouterProcess::start(None, None).await;
    let client = Client::connect_unix(router.socket_path())
        .await
        .expect("connect rpc client");

    assert!(
        !client.monitor_connected().await.expect("mon/connected"),
        "expected no monitor connected initially"
    );

    let mut monitor = MonitorStream::connect(router.monitor_addr())
        .await
        .expect("connect MonitorStream");

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if client.monitor_connected().await.expect("mon/connected") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for mon/connected == true"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let written = client
        .monitor_write(b"hello-from-mcu\n")
        .await
        .expect("mon/write");
    assert_eq!(written, b"hello-from-mcu\n".len());

    let mut buf = [0_u8; 64];
    let n = tokio::time::timeout(Duration::from_secs(3), monitor.read_bytes(&mut buf))
        .await
        .expect("timeout reading MonitorStream")
        .expect("read MonitorStream");
    assert_eq!(&buf[..n], b"hello-from-mcu\n");

    monitor
        .write_str("cmd-from-host\n")
        .await
        .expect("write MonitorStream");

    let mut collected = Vec::new();
    let read_deadline = Instant::now() + Duration::from_secs(3);
    while collected.len() < b"cmd-from-host\n".len() {
        let chunk = client.monitor_read(64).await.expect("mon/read");
        collected.extend_from_slice(&chunk);
        if collected.len() >= b"cmd-from-host\n".len() {
            break;
        }
        assert!(
            Instant::now() < read_deadline,
            "timed out waiting for mon/read bytes, got {:?}",
            String::from_utf8_lossy(&collected)
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(collected, b"cmd-from-host\n");

    assert!(client.monitor_reset().await.expect("mon/reset"));
    let eof_n = tokio::time::timeout(Duration::from_secs(3), monitor.read_bytes(&mut buf))
        .await
        .expect("timeout waiting for monitor EOF")
        .expect("read monitor EOF");
    assert_eq!(eof_n, 0, "expected EOF on MonitorStream after mon/reset");

    client.close().await;
}

#[tokio::test]
#[ignore = "requires ARDUINO_ROUTER_BIN; run via scripts/run-upstream-interop.sh"]
async fn real_router_managed_client_reconnect_and_handler_replay() {
    let dir = temp_dir("ar-rc");
    let sock_path = dir.join("r.sock");

    let router1 = RouterProcess::start(None, Some(sock_path.clone())).await;

    let managed = ManagedClient::builder_unix(&sock_path)
        .reconnect_policy(ReconnectPolicy {
            initial_backoff: Duration::from_millis(50),
            max_backoff: Duration::from_millis(250),
            multiplier: 2,
        })
        .provide("managed/ping", |n: i32| async move {
            Ok::<_, RpcError>(n + 100)
        })
        .spawn();

    let mut events = managed.subscribe_events();
    managed.wait_connected().await.expect("initial connect");

    let caller1 = Client::connect_unix(&sock_path)
        .await
        .expect("connect caller1");
    let r1: i32 = caller1
        .call("managed/ping", (7_i32,))
        .await
        .expect("call managed/ping before restart");
    assert_eq!(r1, 107);
    caller1.close().await;

    // Kill the first router and start a fresh one on the same socket path.
    drop(router1);

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match tokio::time::timeout(Duration::from_millis(500), events.recv()).await {
            Ok(Ok(LifecycleEvent::Disconnected { .. })) => break,
            Ok(Ok(_)) => continue,
            _ if Instant::now() < deadline => continue,
            _ => panic!("timed out waiting for LifecycleEvent::Disconnected"),
        }
    }

    let _router2 = RouterProcess::start(None, Some(sock_path.clone())).await;

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match tokio::time::timeout(Duration::from_millis(500), events.recv()).await {
            Ok(Ok(LifecycleEvent::Connected)) => break,
            Ok(Ok(_)) => continue,
            _ if Instant::now() < deadline => continue,
            _ => panic!("timed out waiting for LifecycleEvent::Connected after restart"),
        }
    }

    let caller2 = Client::connect_unix(&sock_path)
        .await
        .expect("connect caller2");
    let r2: i32 = caller2
        .call("managed/ping", (23_i32,))
        .await
        .expect("call managed/ping after router restart");
    assert_eq!(r2, 123);

    caller2.close().await;
    managed.shutdown().await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
#[ignore = "requires ARDUINO_ROUTER_BIN and RPCLITE_PEER_BIN; run via scripts/run-upstream-interop.sh"]
async fn three_way_rust_router_rpclite_wire_interop() {
    let mut peer = RpcLitePeerProcess::spawn_pty();
    let router = RouterProcess::start(Some(peer.pty_path()), None).await;
    peer.start_and_wait_registered();

    let client = Client::connect_unix(router.socket_path())
        .await
        .expect("connect client to router");

    // 1. Basic typed RPC
    let sum: i32 = client.call("add", (19_i32, 23_i32)).await.expect("add");
    assert_eq!(sum, 42);

    // 2. Strict f32 (0xca) vs f64 (0xcb) wire checks
    let f32_res: f32 = client
        .call("scale_f32", (4.0_f32,))
        .await
        .expect("scale_f32 with f32");
    assert!((f32_res - 10.0_f32).abs() < 1e-5);

    let bad_type = client
        .call::<_, f32>("scale_f32", ("not-a-float".to_string(),))
        .await
        .expect_err("Arduino_RPClite must reject non-numeric argument with MalformedCall (253)");
    match bad_type {
        Error::Rpc(rpc) => assert_eq!(rpc.code, ErrorCode::MalformedCall),
        other => panic!("expected Error::Rpc(MalformedCall), got {other:?}"),
    }

    let f64_res: f64 = client
        .call("scale_f64", (4.0_f64,))
        .await
        .expect("scale_f64 with f64");
    assert!((f64_res - 10.0_f64).abs() < 1e-9);

    // 3. Bytes (Bin) vs Vec<T> (Array)
    let raw_bytes = vec![0xDE_u8, 0xAD, 0xBE, 0xEF];
    let echoed_bytes: Bytes = client
        .call("echo_bytes", (Bytes(raw_bytes.clone()),))
        .await
        .expect("echo_bytes");
    assert_eq!(echoed_bytes.0, raw_bytes);

    let arr = vec![1_i32, 2, 3, 4];
    let echoed_arr: Vec<i32> = client
        .call("echo_i32_array", (arr.clone(),))
        .await
        .expect("echo_i32_array");
    assert_eq!(echoed_arr, arr);

    // 4. Serde<T> <-> MSGPACK_DEFINE_MAP
    let cfg = BlinkConfig {
        interval_ms: 500,
        enabled: true,
        duty_cycle: 0.5_f32,
    };
    let Serde(updated): Serde<BlinkConfig> = client
        .call("apply_config", (Serde(cfg),))
        .await
        .expect("apply_config");
    assert_eq!(
        updated,
        BlinkConfig {
            interval_ms: 501,
            enabled: false,
            duty_cycle: 0.5_f32,
        }
    );

    // 5. One-way notifications
    client
        .notify("notify_ping", (7_i32,))
        .await
        .expect("notify_ping 1");
    client
        .notify("notify_ping", (5_i32,))
        .await
        .expect("notify_ping 2");

    let notify_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let total: i32 = client
            .call("get_notify_sum", ())
            .await
            .expect("get_notify_sum");
        if total == 12 {
            break;
        }
        assert!(
            Instant::now() < notify_deadline,
            "timed out waiting for notify_sum == 12, got {total}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // 6. Bidirectional RPC: C++ Arduino_RPClite -> Go arduino-router -> Rust handler
    client
        .provide(
            "host/double",
            |x: i32| async move { Ok::<_, RpcError>(x * 2) },
        )
        .await
        .expect("provide host/double");

    let triggered: bool = client
        .call("trigger_host_call", ("host/double".to_string(), 21_i32))
        .await
        .expect("trigger_host_call");
    assert!(triggered);

    let bidir_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let reply: i32 = client
            .call("get_last_host_reply", ())
            .await
            .expect("get_last_host_reply");
        if reply == 42 {
            break;
        }
        assert!(
            Instant::now() < bidir_deadline,
            "timed out waiting for outbound host call reply == 42, got {reply}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    client.close().await;
}

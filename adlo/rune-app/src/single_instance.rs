//! Single-instance guard and argument forwarding over a local TCP loopback socket.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const PORT_BASE: u16 = 42000;
const PORT_SPAN: u16 = 1000;

static PENDING: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn pending() -> &'static Mutex<Vec<String>> {
    PENDING.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn instance_id() -> String {
    for key in ["ADL_SINGLE_INSTANCE_ID", "ADL_INSTANCE_ID", "ADL_SERVER_URL"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    "default".to_string()
}

pub fn instance_port(id: &str) -> u16 {
    let mut hash: u64 = 1469598103934665603;
    for byte in id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    PORT_BASE + (hash % u64::from(PORT_SPAN)) as u16
}

fn spawn_listener(listener: TcpListener) -> SingleInstanceGuard {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let _ = listener.set_nonblocking(true);
    std::thread::spawn(move || {
        while !stop_thread.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                    let mut payload = String::new();
                    if stream.read_to_string(&mut payload).is_err() && payload.is_empty() {
                        continue;
                    }
                    let trimmed = payload.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(mut queue) = pending().lock() {
                        for line in trimmed.lines() {
                            let line = line.trim();
                            if !line.is_empty() {
                                queue.push(line.to_string());
                            }
                        }
                    }
                    let _ = stream.write_all(b"ok\n");
                },
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                },
                Err(_) => break,
            }
        }
    });
    SingleInstanceGuard { stop }
}

/// Held by the primary instance for the lifetime of the process.
pub struct SingleInstanceGuard {
    stop: Arc<AtomicBool>,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

pub fn queue_args(args: &[String]) {
    if let Ok(mut queue) = pending().lock() {
        for arg in args {
            let arg = arg.trim();
            if !arg.is_empty() && !arg.starts_with('-') {
                queue.push(arg.to_string());
            }
        }
    }
}

pub fn take_pending_args() -> Vec<String> {
    let Ok(mut queue) = pending().lock() else {
        return Vec::new();
    };
    std::mem::take(&mut *queue)
}

/// Returns `Ok(Some(guard))` for the primary instance, `Ok(None)` when the args were forwarded to
/// an existing instance, or an error when the loopback socket is owned by something else.
pub fn acquire_or_forward(
    id: &str,
    args: &[String],
) -> Result<Option<SingleInstanceGuard>, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], instance_port(id)));
    match TcpListener::bind(addr) {
        Ok(listener) => Ok(Some(spawn_listener(listener))),
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
            let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(400))
                .map_err(|connect| format!("connect existing instance: {connect}"))?;
            let payload = args.join("\n");
            stream
                .write_all(payload.as_bytes())
                .map_err(|write| format!("forward args: {write}"))?;
            let _ = stream.flush();
            Ok(None)
        },
        Err(error) => Err(format!("bind single-instance socket: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_port_is_stable_and_in_range() {
        let a = instance_port("default");
        assert_eq!(a, instance_port("default"));
        assert_ne!(a, instance_port("other-worktree"));
        assert!((PORT_BASE..PORT_BASE + PORT_SPAN).contains(&a));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn second_instance_forwards_arguments_to_primary() {
        let id = format!("adlo-single-test-{}", std::process::id());
        let _ = take_pending_args();
        let guard = acquire_or_forward(&id, &[]).expect("primary bind failed");
        assert!(guard.is_some(), "first instance must acquire the guard");
        let forwarded = acquire_or_forward(&id, &["https://example.com/".to_string()])
            .expect("second instance forward failed");
        assert!(forwarded.is_none(), "second instance must forward and exit");
        let mut received = Vec::new();
        for _ in 0..50 {
            received.extend(take_pending_args());
            if received.iter().any(|arg| arg == "https://example.com/") {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            received.iter().any(|arg| arg == "https://example.com/"),
            "primary did not receive forwarded args: {received:?}"
        );
        drop(guard);
    }
}

//! Local TCP port scanning for the browser settings diagnostics.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortScanEntry {
    pub port: u16,
    pub open: bool,
    pub detail: String,
}

pub fn default_ports() -> Vec<u16> {
    vec![3080, 5173, 9333]
}

pub fn scan_ports(ports: &[u16]) -> Vec<PortScanEntry> {
    let timeout = Duration::from_millis(150);
    ports
        .iter()
        .map(|&port| {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(_) => PortScanEntry { port, open: true, detail: "开放".to_string() },
                Err(_) => PortScanEntry { port, open: false, detail: "关闭".to_string() },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn scan_ports_reports_listening_and_closed_ports() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let closed = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let closed_port = closed.local_addr().unwrap().port();
        drop(closed);
        let entries = scan_ports(&[port, closed_port]);
        assert_eq!(entries.len(), 2);
        assert!(entries[0].open, "bound port should be open");
        assert!(!entries[1].open, "released port should be closed");
    }
}

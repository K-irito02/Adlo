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

#[cfg(test)]
pub fn parse_port_list(input: &str) -> Result<Vec<u16>, String> {
    let mut ports = Vec::new();
    for token in input.split(|c: char| c == ',' || c.is_whitespace()) {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let port: u16 = token.parse().map_err(|_| format!("无效端口：{token}"))?;
        if port == 0 {
            return Err("端口必须在 1-65535 之间".to_string());
        }
        if !ports.contains(&port) {
            ports.push(port);
        }
    }
    if ports.is_empty() {
        return Err("请至少输入一个端口".to_string());
    }
    Ok(ports)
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

    #[test]
    fn parses_deduplicated_port_lists_and_rejects_bad_tokens() {
        assert_eq!(parse_port_list("3080, 5173 3080\n9333").unwrap(), vec![3080, 5173, 9333]);
        assert!(parse_port_list("0").is_err());
        assert!(parse_port_list("70000").is_err());
        assert!(parse_port_list("abc").is_err());
        assert!(parse_port_list("  ").is_err());
    }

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

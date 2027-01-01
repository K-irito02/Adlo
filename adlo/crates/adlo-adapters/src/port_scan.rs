//! Localhost TCP port scanning and listening-process lookup for the built-in
//! browser's new-tab page. Pure validation/parsing helpers are separated from
//! the OS command runner so tests can inject fixtures without spawning
//! `netstat`, `tasklist` or `lsof`.

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;

pub const PORT_SCAN_TIMEOUT: Duration = Duration::from_millis(300);
pub const PORT_SCAN_MAX_CONCURRENCY: usize = 10;
pub const PORT_SCAN_MAX_PORTS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedPort {
    pub port: u16,
    pub is_open: bool,
    pub response_time_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortProcessInfo {
    pub pid: u32,
    pub name: String,
    pub command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortDetails {
    pub port: u16,
    pub is_open: bool,
    pub protocol: String,
    pub local_address: String,
    pub processes: Vec<PortProcessInfo>,
    pub process_error: Option<String>,
}

/// Validates a scan request using the same limits/messages as the legacy host.
pub fn validate_ports(ports: &[u16]) -> Result<(), String> {
    if ports.is_empty() {
        return Err("port list is empty".to_string());
    }
    if ports.len() > PORT_SCAN_MAX_PORTS {
        return Err(format!(
            "port list too long: {} exceeds maximum of {}",
            ports.len(),
            PORT_SCAN_MAX_PORTS
        ));
    }
    for &port in ports {
        if port == 0 {
            return Err("invalid port number: 0".to_string());
        }
    }
    Ok(())
}

/// Validates, deduplicates and sorts the requested ports.
pub fn normalize_ports(ports: &[u16]) -> Result<Vec<u16>, String> {
    validate_ports(ports)?;
    let mut unique: Vec<u16> = ports
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    unique.sort_unstable();
    Ok(unique)
}

async fn probe_port(port: u16) -> bool {
    let addr = format!("127.0.0.1:{port}");
    tokio::time::timeout(PORT_SCAN_TIMEOUT, TcpStream::connect(&addr))
        .await
        .is_ok_and(|result| result.is_ok())
}

/// Probe one localhost TCP port with the fixed scan timeout.
pub async fn scan_single_port(port: u16) -> ScannedPort {
    let start = Instant::now();
    let is_open = probe_port(port).await;
    ScannedPort {
        port,
        is_open,
        response_time_ms: start.elapsed().as_millis() as u64,
    }
}

/// Scan localhost TCP ports, deduplicating/sorting input and results, with
/// bounded concurrency.
pub async fn scan_ports(ports: &[u16]) -> Result<Vec<ScannedPort>, String> {
    let unique_ports = normalize_ports(ports)?;
    let semaphore = Arc::new(tokio::sync::Semaphore::new(PORT_SCAN_MAX_CONCURRENCY));
    let mut set = tokio::task::JoinSet::new();
    for port in unique_ports {
        let semaphore = Arc::clone(&semaphore);
        set.spawn(async move {
            let _permit = semaphore.acquire_owned().await;
            scan_single_port(port).await
        });
    }
    let mut results = Vec::new();
    while let Some(joined) = set.join_next().await {
        if let Ok(scanned) = joined {
            results.push(scanned);
        }
    }
    results.sort_by_key(|entry| entry.port);
    Ok(results)
}

/// Injectable command runner for listening-process lookups.
pub trait PortCommandRunner: Send + Sync {
    /// Run `program` with `args` and return its stdout text. Non-zero exits
    /// still return stdout; only spawn/I/O failures are errors.
    fn run(&self, program: &str, args: &[String]) -> Result<String, String>;
}

/// Real command runner that suppresses console windows on Windows GUI hosts.
pub struct SystemPortCommandRunner;

impl PortCommandRunner for SystemPortCommandRunner {
    fn run(&self, program: &str, args: &[String]) -> Result<String, String> {
        let mut command = std::process::Command::new(program);
        command.args(args);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let output = command.output().map_err(|error| error.to_string())?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// Extract listening PIDs for exactly `port` from `netstat -ano` output.
pub fn parse_netstat_listening_pids(stdout: &str, port: u16) -> Vec<u32> {
    let mut pids = Vec::new();
    let suffix = format!(":{port}");
    for line in stdout.lines() {
        if !line.contains("LISTENING") {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 || !tokens.iter().any(|token| token.ends_with(&suffix)) {
            continue;
        }
        if let Some(pid) = tokens.last().and_then(|value| value.parse::<u32>().ok()) {
            if !pids.contains(&pid) {
                pids.push(pid);
            }
        }
    }
    pids
}

/// Extract the process image name from `tasklist /FO CSV /NH` output.
pub fn parse_tasklist_name(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() >= 2 {
            let name = parts[0].trim().trim_matches('"').trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

/// Parse `lsof -i :port -P -n` output into unique process entries.
pub fn parse_lsof_processes(stdout: &str) -> Vec<PortProcessInfo> {
    let mut processes = Vec::new();
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            let name = parts[0].to_string();
            if let Ok(pid) = parts[1].parse::<u32>() {
                if !processes.iter().any(|p: &PortProcessInfo| p.pid == pid) {
                    processes.push(PortProcessInfo {
                        pid,
                        name,
                        command: String::new(),
                    });
                }
            }
        }
    }
    processes
}

/// Look up processes listening on `port` through the injected command runner.
pub fn collect_port_processes_with(
    port: u16,
    runner: &dyn PortCommandRunner,
) -> Result<Vec<PortProcessInfo>, String> {
    #[cfg(target_os = "windows")]
    {
        let netstat = runner
            .run("netstat", &["-ano".to_string()])
            .map_err(|e| format!("failed to run netstat: {e}"))?;
        let pids = parse_netstat_listening_pids(&netstat, port);
        let mut processes = Vec::new();
        for pid in pids {
            let args = vec![
                "/FI".to_string(),
                format!("PID eq {pid}"),
                "/FO".to_string(),
                "CSV".to_string(),
                "/NH".to_string(),
            ];
            if let Ok(task_stdout) = runner.run("tasklist", &args) {
                if let Some(name) = parse_tasklist_name(&task_stdout) {
                    processes.push(PortProcessInfo {
                        pid,
                        name,
                        command: String::new(),
                    });
                }
            }
        }
        Ok(processes)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = target_os_marker();
        let args = vec![
            "-i".to_string(),
            format!(":{port}"),
            "-P".to_string(),
            "-n".to_string(),
        ];
        let stdout = runner
            .run("lsof", &args)
            .map_err(|e| format!("failed to run lsof: {e}"))?;
        Ok(parse_lsof_processes(&stdout))
    }
    #[cfg(target_os = "macos")]
    {
        let _ = target_os_marker();
        let args = vec![
            "-i".to_string(),
            format!(":{port}"),
            "-P".to_string(),
            "-n".to_string(),
        ];
        let stdout = runner
            .run("lsof", &args)
            .map_err(|e| format!("failed to run lsof: {e}"))?;
        Ok(parse_lsof_processes(&stdout))
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = (port, runner);
        Err("port process lookup is not supported on this platform".to_string())
    }
}

#[cfg(unix)]
fn target_os_marker() {}

/// Inspect a localhost port and collect process details through `runner`.
pub async fn get_port_details_with(port: u16, runner: Box<dyn PortCommandRunner>) -> PortDetails {
    let is_open = probe_port(port).await;
    let (processes, process_error) = if is_open {
        match tokio::task::spawn_blocking(move || {
            collect_port_processes_with(port, runner.as_ref())
        })
        .await
        {
            Ok(Ok(list)) => (list, None),
            Ok(Err(error)) => (Vec::new(), Some(error)),
            Err(error) => (
                Vec::new(),
                Some(format!("port process lookup task failed: {error}")),
            ),
        }
    } else {
        (Vec::new(), None)
    };
    PortDetails {
        port,
        is_open,
        protocol: "TCP".to_string(),
        local_address: format!("127.0.0.1:{port}"),
        processes,
        process_error,
    }
}

/// Inspect a localhost port using the real platform command runner.
pub async fn get_port_details(port: u16) -> PortDetails {
    get_port_details_with(port, Box::new(SystemPortCommandRunner)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct FakeRunner {
        responses: HashMap<String, Result<String, String>>,
        calls: std::sync::Mutex<Vec<String>>,
    }

    impl FakeRunner {
        fn new(responses: impl IntoIterator<Item = (String, Result<String, String>)>) -> Self {
            Self {
                responses: responses.into_iter().collect(),
                calls: std::sync::Mutex::new(Vec::new()),
            }
        }
    }

    impl PortCommandRunner for FakeRunner {
        fn run(&self, program: &str, args: &[String]) -> Result<String, String> {
            let key = format!("{program} {}", args.join(" ")).trim().to_string();
            self.calls.lock().unwrap().push(key.clone());
            self.responses
                .get(&key)
                .cloned()
                .unwrap_or_else(|| Err(format!("unexpected command: {key}")))
        }
    }

    #[test]
    fn serde_round_trip() {
        let port = ScannedPort {
            port: 8080,
            is_open: true,
            response_time_ms: 12,
        };
        let json = serde_json::to_string(&port).unwrap();
        let back: ScannedPort = serde_json::from_str(&json).unwrap();
        assert_eq!(back.port, 8080);
        assert!(back.is_open);
        assert_eq!(back.response_time_ms, 12);
    }

    #[test]
    fn serde_camel_case() {
        let port = ScannedPort {
            port: 3000,
            is_open: false,
            response_time_ms: 0,
        };
        let json = serde_json::to_string(&port).unwrap();
        assert!(json.contains("isOpen"), "json: {json}");
        assert!(json.contains("responseTimeMs"), "json: {json}");
    }

    #[test]
    fn validate_ports_matches_legacy_limits() {
        assert_eq!(validate_ports(&[]).unwrap_err(), "port list is empty");
        let too_many: Vec<u16> = (0..101).map(|i| i + 1).collect();
        assert!(validate_ports(&too_many).unwrap_err().contains("too long"));
        assert_eq!(
            validate_ports(&[0, 8080]).unwrap_err(),
            "invalid port number: 0"
        );
        assert!(validate_ports(&[8080]).is_ok());
    }

    #[test]
    fn normalize_ports_dedupes_and_sorts() {
        assert_eq!(
            normalize_ports(&[3001, 3000, 3001, 3000]).unwrap(),
            vec![3000, 3001]
        );
        assert_eq!(
            normalize_ports(&[9003, 9001, 9002]).unwrap(),
            vec![9001, 9002, 9003]
        );
    }

    #[test]
    fn parses_windows_netstat_listening_pids_for_exact_port() {
        let stdout = "  TCP    127.0.0.1:8080         0.0.0.0:0              LISTENING       1234\r\n  TCP    127.0.0.1:18080        0.0.0.0:0              LISTENING       5678\r\n  TCP    127.0.0.1:8080         127.0.0.1:50000        ESTABLISHED     9012\r\n  TCP    [::1]:8080             [::]:0                 LISTENING       4321\r\n";
        assert_eq!(parse_netstat_listening_pids(stdout, 8080), vec![1234, 4321]);
        assert_eq!(
            parse_netstat_listening_pids(stdout, 8081),
            Vec::<u32>::new()
        );
    }

    #[test]
    fn parses_windows_tasklist_csv_name() {
        let stdout = "INFO: No tasks are running which match the specified criteria.\r\n\"node.exe\",\"1234\",\"Console\",\"1\",\"42,000 K\"\r\n";
        assert_eq!(parse_tasklist_name(stdout).as_deref(), Some("node.exe"));
        assert_eq!(parse_tasklist_name("no rows"), None);
    }

    #[test]
    fn parses_lsof_processes_once_per_pid() {
        let stdout = "COMMAND   PID USER   FD   TYPE DEVICE SIZE/OFF NODE NAME\nnode    1234 user   23u  IPv4 0x1      0t0  TCP 127.0.0.1:8080 (LISTEN)\nnode    1234 user   24u  IPv6 0x2      0t0  TCP [::1]:8080 (LISTEN)\npython  5678 user    3u  IPv4 0x3      0t0  TCP 127.0.0.1:8080 (LISTEN)\n";
        let processes = parse_lsof_processes(stdout);
        assert_eq!(processes.len(), 2);
        assert_eq!(processes[0].pid, 1234);
        assert_eq!(processes[0].name, "node");
        assert!(processes[0].command.is_empty());
        assert_eq!(processes[1].pid, 5678);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn collect_port_processes_uses_injected_runner() {
        let netstat =
            "  TCP    127.0.0.1:8080         0.0.0.0:0              LISTENING       1234\r\n";
        let tasklist = "\"node.exe\",\"1234\",\"Console\",\"1\",\"42,000 K\"\r\n";
        let runner = FakeRunner::new([
            ("netstat -ano".to_string(), Ok(netstat.to_string())),
            (
                "tasklist /FI PID eq 1234 /FO CSV /NH".to_string(),
                Ok(tasklist.to_string()),
            ),
        ]);
        let processes = collect_port_processes_with(8080, &runner).unwrap();
        assert_eq!(
            processes,
            vec![PortProcessInfo {
                pid: 1234,
                name: "node.exe".to_string(),
                command: String::new(),
            }]
        );
        assert_eq!(
            runner.calls.lock().unwrap().as_slice(),
            ["netstat -ano", "tasklist /FI PID eq 1234 /FO CSV /NH"]
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn collect_port_processes_reports_netstat_failure() {
        let runner =
            FakeRunner::new([("netstat -ano".to_string(), Err("spawn failed".to_string()))]);
        let error = collect_port_processes_with(8080, &runner).unwrap_err();
        assert_eq!(error, "failed to run netstat: spawn failed");
    }

    #[cfg(unix)]
    #[test]
    fn collect_port_processes_uses_injected_lsof() {
        let lsof = "COMMAND PID USER FD TYPE NODE NAME\nnode 1234 user 23u IPv4 TCP 127.0.0.1:8080 (LISTEN)\n";
        let runner = FakeRunner::new([("lsof -i :8080 -P -n".to_string(), Ok(lsof.to_string()))]);
        let processes = collect_port_processes_with(8080, &runner).unwrap();
        assert_eq!(processes.len(), 1);
        assert_eq!(processes[0].pid, 1234);
    }

    #[tokio::test]
    async fn scan_single_port_closed_returns_not_open() {
        let result = scan_single_port(1).await;
        assert_eq!(result.port, 1);
        assert!(!result.is_open);
    }

    #[tokio::test]
    async fn scan_single_port_localhost_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let result = scan_single_port(port).await;
        assert_eq!(result.port, port);
        assert!(result.is_open);

        drop(listener);
    }

    #[tokio::test]
    async fn scan_ports_dedupes_and_sorts() {
        let results = scan_ports(&[3001, 3000, 3001, 3000]).await.unwrap();
        let port_numbers: Vec<u16> = results.iter().map(|p| p.port).collect();
        assert_eq!(port_numbers, vec![3000, 3001]);
    }

    #[tokio::test]
    async fn scan_ports_rejects_invalid_input() {
        assert!(scan_ports(&[]).await.unwrap_err().contains("empty"));
        assert!(
            scan_ports(&[0, 8080])
                .await
                .unwrap_err()
                .contains("invalid port")
        );
    }

    #[tokio::test]
    async fn get_port_details_closed_port_skips_process_lookup() {
        let runner = FakeRunner::new([]);
        let details = get_port_details_with(1, Box::new(runner)).await;
        assert_eq!(details.port, 1);
        assert!(!details.is_open);
        assert_eq!(details.protocol, "TCP");
        assert_eq!(details.local_address, "127.0.0.1:1");
        assert!(details.processes.is_empty());
        assert!(details.process_error.is_none());
    }

    #[tokio::test]
    async fn get_port_details_open_port_sets_is_open() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let details = get_port_details(port).await;
        assert_eq!(details.port, port);
        assert!(details.is_open);
        assert_eq!(details.protocol, "TCP");
        assert_eq!(details.local_address, format!("127.0.0.1:{port}"));

        drop(listener);
    }

    #[test]
    fn port_details_serde_round_trip() {
        let details = PortDetails {
            port: 8080,
            is_open: true,
            protocol: "TCP".to_string(),
            local_address: "127.0.0.1:8080".to_string(),
            processes: vec![PortProcessInfo {
                pid: 1234,
                name: "node".to_string(),
                command: String::new(),
            }],
            process_error: None,
        };
        let json = serde_json::to_string(&details).unwrap();
        let back: PortDetails = serde_json::from_str(&json).unwrap();
        assert_eq!(back.port, 8080);
        assert!(back.is_open);
        assert_eq!(back.protocol, "TCP");
        assert_eq!(back.processes.len(), 1);
        assert_eq!(back.processes[0].pid, 1234);
        assert!(back.process_error.is_none());
        assert!(json.contains("isOpen"), "json: {json}");
        assert!(json.contains("localAddress"), "json: {json}");
        assert!(json.contains("processError"), "json: {json}");
    }
}

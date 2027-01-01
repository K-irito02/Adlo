//! OS-backed system monitor adapter using the reusable `sysinfo` collectors.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use adlo_domain::sysmon::rank_processes;
use adlo_protocol::{DiskStat, NetStat, ProcessStat, SystemSnapshot};
use sysinfo::{ProcessesToUpdate, System};

/// Stateful collector. CPU usage needs a prior sample and network rates are
/// deltas between consecutive samples.
pub struct SystemMonitor {
    sys: System,
    disks: sysinfo::Disks,
    networks: sysinfo::Networks,
    last_net: HashMap<String, (u64, u64)>,
    last_ts_ms: u64,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMonitor {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        Self {
            sys,
            // Disk and network enumeration is expensive on Windows (seconds);
            // defer it to the first snapshot so server startup stays fast.
            disks: sysinfo::Disks::new(),
            networks: sysinfo::Networks::new(),
            last_net: HashMap::new(),
            last_ts_ms: 0,
        }
    }

    pub fn snapshot(&mut self) -> SystemSnapshot {
        self.sys.refresh_cpu_usage();
        let cpu_per_core: Vec<f32> = self.sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();
        let cpu_total = cpu_per_core.iter().sum::<f32>() / cpu_per_core.len().max(1) as f32;

        self.sys.refresh_memory();
        let memory_used = self.sys.used_memory();
        let memory_total = self.sys.total_memory();
        let swap_used = self.sys.used_swap();
        let swap_total = self.sys.total_swap();

        self.disks.refresh(false);
        let disks: Vec<DiskStat> = self
            .disks
            .list()
            .iter()
            .map(|disk| DiskStat {
                mount: disk.mount_point().to_string_lossy().into_owned(),
                total: disk.total_space(),
                available: disk.available_space(),
            })
            .collect();

        self.networks.refresh(false);
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        let dt_ms = now_ms.saturating_sub(self.last_ts_ms).max(1) as f64;
        let mut networks = Vec::new();
        if self.last_ts_ms != 0 {
            for (name, data) in &self.networks {
                let rx = data.total_received();
                let tx = data.total_transmitted();
                if let Some((previous_rx, previous_tx)) = self.last_net.get(name) {
                    networks.push(NetStat {
                        name: name.clone(),
                        rx_bps: ((rx.saturating_sub(*previous_rx)) as f64 / dt_ms * 1000.0) as u64,
                        tx_bps: ((tx.saturating_sub(*previous_tx)) as f64 / dt_ms * 1000.0) as u64,
                    });
                }
                self.last_net.insert(name.clone(), (rx, tx));
            }
        }
        self.last_ts_ms = now_ms;

        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory(),
        );
        let processes = rank_processes(
            self.sys
                .processes()
                .iter()
                .map(|(pid, process)| ProcessStat {
                    pid: pid.as_u32(),
                    name: process.name().to_string_lossy().into_owned(),
                    cpu_usage: process.cpu_usage(),
                    memory: process.memory(),
                })
                .collect(),
        );

        SystemSnapshot {
            cpu_total,
            cpu_per_core,
            memory_used,
            memory_total,
            swap_used,
            swap_total,
            disks,
            networks,
            processes,
            uptime_secs: System::uptime(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_domain::sysmon::TOP_N_PROCESSES;

    #[test]
    fn snapshot_is_well_formed_and_capped() {
        let mut monitor = SystemMonitor::new();
        let _warmup = monitor.snapshot();
        let snapshot = monitor.snapshot();
        assert!(snapshot.memory_total >= snapshot.memory_used);
        assert!(snapshot.swap_total >= snapshot.swap_used);
        assert!(snapshot.cpu_total.is_finite());
        assert!(!snapshot.cpu_per_core.is_empty());
        assert!(snapshot.processes.len() <= TOP_N_PROCESSES);
        assert!(
            snapshot
                .processes
                .windows(2)
                .all(|pair| pair[0].cpu_usage >= pair[1].cpu_usage)
        );
    }
}

//! System monitor rules that do not depend on OS sampling: stable top-process
//! ordering and the maximum number of processes retained in a snapshot.

use adlo_protocol::ProcessStat;

pub const TOP_N_PROCESSES: usize = 25;

/// Rank by CPU descending, then memory descending, then PID for determinism,
/// and keep at most [`TOP_N_PROCESSES`].
pub fn rank_processes(mut processes: Vec<ProcessStat>) -> Vec<ProcessStat> {
    processes.sort_by(|a, b| {
        b.cpu_usage
            .total_cmp(&a.cpu_usage)
            .then_with(|| b.memory.cmp(&a.memory))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    processes.truncate(TOP_N_PROCESSES);
    processes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, cpu: f32, memory: u64) -> ProcessStat {
        ProcessStat {
            pid,
            name: format!("p{pid}"),
            cpu_usage: cpu,
            memory,
        }
    }

    #[test]
    fn ranks_cpu_then_memory_then_pid_and_caps_to_top_n() {
        let mut processes = vec![
            process(1, 1.0, 10),
            process(2, 5.0, 1),
            process(3, 5.0, 9),
            process(4, 5.0, 9),
        ];
        processes.extend((10..40).map(|pid| process(pid, 0.0, 1)));
        let ranked = rank_processes(processes);
        assert_eq!(ranked.len(), TOP_N_PROCESSES);
        assert_eq!(ranked[0].pid, 3);
        assert_eq!(ranked[1].pid, 4);
        assert_eq!(ranked[2].pid, 2);
        assert_eq!(ranked[3].pid, 1);
    }
}

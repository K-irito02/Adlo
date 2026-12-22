//! 自动性能遥测的运行期 opt-in 通道（本地测试构建默认开启，dev 按需显式 opt-in，正式发布默认关闭）。
//!
//! 传递通道与日志覆盖同构：CLI flag（`--perf-telemetry`）转成环境变量
//! `ADL_PERF_TELEMETRY=1`；shell 派生的 adl-server 继承同一环境。只认 trim 后
//! 等于 `1`，避免把 `true`/任意非空值当作开启。前端最终还要求构建通道允许能力
//! （正式发布在编译期关闭）。

/// 运行期请求自动性能遥测的环境变量。
const PERF_TELEMETRY_ENV: &str = "ADL_PERF_TELEMETRY";
/// 运行期请求自动性能遥测的 CLI flag（布尔型，不取值）。
const PERF_TELEMETRY_FLAG: &str = "--perf-telemetry";

/// 从任意键值查找器读取（生产用 [`requested`]）。
fn requested_from_lookup(lookup: impl Fn(&str) -> Option<String>) -> bool {
    lookup(PERF_TELEMETRY_ENV).is_some_and(|value| value.trim() == "1")
}

/// 当前进程是否显式请求自动性能遥测（`ADL_PERF_TELEMETRY=1`）。
pub fn requested() -> bool {
    requested_from_lookup(|key| std::env::var(key).ok())
}

/// 命令行是否携带 `--perf-telemetry`（精确匹配；不支持 `=1` 形式）。
fn cli_requested(args: &[String]) -> bool {
    args.iter().any(|arg| arg == PERF_TELEMETRY_FLAG)
}

/// 解析 flag 后把 `ADL_PERF_TELEMETRY=1` 交给注入的写入器（测试接缝，避免改动进程环境）。
fn apply_cli_args_with(args: &[String], mut write_env: impl FnMut(&str, &str)) -> bool {
    if !cli_requested(args) {
        return false;
    }
    write_env(PERF_TELEMETRY_ENV, "1");
    true
}

/// 把 `--perf-telemetry` 写入 `ADL_PERF_TELEMETRY=1`（启动期早期调用，供同进程与子进程读取）。
pub fn apply_cli_args(args: &[String]) -> bool {
    apply_cli_args_with(args, |key, value| {
        // SAFETY: 仅在进程启动早期、其它线程读取环境变量之前调用（与 `LogOverrides::export_to_env` 同约定）。
        unsafe {
            std::env::set_var(key, value);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_accepts_only_trimmed_one() {
        assert!(requested_from_lookup(|key| {
            (key == PERF_TELEMETRY_ENV).then(|| " 1 ".to_string())
        }));
        assert!(!requested_from_lookup(|key| {
            (key == PERF_TELEMETRY_ENV).then(|| "true".to_string())
        }));
        assert!(!requested_from_lookup(|key| {
            (key == PERF_TELEMETRY_ENV).then(|| "0".to_string())
        }));
        assert!(!requested_from_lookup(|_| None));
    }

    #[test]
    fn cli_flag_is_exact_and_boolean() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(cli_requested(&args(&["--perf-telemetry"])));
        assert!(cli_requested(&args(&["--port", "5174", "--perf-telemetry"])));
        assert!(!cli_requested(&args(&["--perf-telemetry=1"])));
        assert!(cli_requested(&args(&["--perf-telemetry", "--perf-telemetry"])));
    }

    #[test]
    fn apply_cli_args_writes_env_only_when_flag_present() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut writes: Vec<(String, String)> = Vec::new();
        assert!(!apply_cli_args_with(&args(&["--port", "5174"]), |key, value| {
            writes.push((key.to_string(), value.to_string()));
        }));
        assert!(writes.is_empty());
        assert!(apply_cli_args_with(&args(&["--perf-telemetry"]), |key, value| {
            writes.push((key.to_string(), value.to_string()));
        }));
        assert_eq!(writes, vec![(PERF_TELEMETRY_ENV.to_string(), "1".to_string())]);
    }
}

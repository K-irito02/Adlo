//! `/env/status` 视图决策 module：缓存判定、运行中复用依赖快照、`task` 新鲜覆盖与写回。
//!
//! 探测副作用（依赖 provider + keyring + 非运行中 registry 探测）集中在
//! [`StatusProbe`] port 后；生产 adapter 位于 `env.rs` 的 `LiveProbe`，测试用
//! 计数 fake 一步替换（replace, don't layer）。

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use adl_env::DependencyState;
use adl_errors::AppError;
use adl_hosted::{ProgressSnapshot, ProgressTask};
use serde_json::Value;

use super::env::{EnvStatus, NetprobeState, cache_get, cache_peek, cache_put_at, task_is_running};

/// `/env/status` 响应缓存（值 + 最近时间戳）；由 `env.rs` 持有，经本 module 与 `env.rs` 的 cache_* 助手读写。
type StatusCache = tokio::sync::Mutex<Option<(Instant, Value)>>;

/// 除 `task` 之外的完整状态字段（探测 port 的返回值）。
pub(super) struct StatusSections {
    pub(super) node: DependencyState,
    pub(super) git: DependencyState,
    pub(super) bash: DependencyState,
    pub(super) webview2: DependencyState,
    pub(super) adlserver: DependencyState,
    pub(super) netprobe: NetprobeState,
    pub(super) data_dir: String,
}

/// 视图 module 的外部副作用 port；运行中调用时 adapter 不触网。
pub(super) trait StatusProbe {
    fn detect<'a>(
        &'a self,
        running: bool,
    ) -> Pin<Box<dyn Future<Output = Result<StatusSections, AppError>> + Send + 'a>>;
}

fn status_payload(sections: StatusSections, task: Option<ProgressSnapshot>) -> EnvStatus {
    let dsh_ready = sections.node.meets_baseline;
    EnvStatus {
        node: sections.node,
        git: sections.git,
        bash: sections.bash,
        webview2: sections.webview2,
        adlserver: sections.adlserver,
        netprobe: sections.netprobe,
        task,
        data_dir: sections.data_dir,
        dsh_ready,
    }
}

/// 记录一次探测的缓存时间戳：空闲按 `now`（TTL 内可用）；运行中写成“已过期”
/// （`now - ttl`；单调时钟不足时回退 `now`）——运行中轮询走忽略 TTL 的 peek
/// 仍能命中，空闲路径则按 TTL 判定为过期。
pub(super) fn stamp_probed(at: &mut Instant, running: bool, ttl: Duration) {
    let now = Instant::now();
    *at = if running { now.checked_sub(ttl).unwrap_or(now) } else { now };
}

/// 用最新 task 快照覆盖缓存 JSON 的 `task` 字段（运行中复用与 `recheck` 共用）。
pub(super) fn overlay_task(
    value: &mut Value,
    snapshot: Option<&ProgressSnapshot>,
) -> Result<(), AppError> {
    let Some(object) = value.as_object_mut() else {
        return Err(AppError::Internal("env status cache is not an object".into()));
    };
    object.insert(
        "task".to_string(),
        serde_json::to_value(snapshot).map_err(|e| AppError::Internal(e.to_string()))?,
    );
    Ok(())
}

fn has_task_snapshot(value: &Value) -> bool {
    value.as_object().is_some_and(|object| object.contains_key("task"))
}

/// 状态视图入口：运行中 + 缓存已有 `task` 字段（生产写入完整 `EnvStatus`）时只覆盖
/// 新鲜 `task`（0 探测）；否则探测一次并写回（运行中写“已过期”时间戳），空闲保持
/// 2s TTL 语义。
pub(super) async fn resolve(
    cache: &StatusCache,
    ttl: Duration,
    task: &ProgressTask,
    probe: &impl StatusProbe,
) -> Result<Value, AppError> {
    let snapshot = task.snapshot();
    let running = task_is_running(snapshot.as_ref());

    let cached = if running { cache_peek(cache).await } else { cache_get(cache, ttl).await };
    if let Some(mut cached) = cached {
        if running {
            if has_task_snapshot(&cached) {
                overlay_task(&mut cached, snapshot.as_ref())?;
                return Ok(cached);
            }
        } else {
            return Ok(cached);
        }
    }

    let sections = probe.detect(running).await?;
    let value = serde_json::to_value(status_payload(sections, snapshot.clone()))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let mut at = Instant::now();
    stamp_probed(&mut at, running, ttl);
    cache_put_at(cache, at, value.clone()).await;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use adl_env::{DependencyState, EffectiveSource, Origin, SourceMode};
    use adl_hosted::ProgressPhase;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn dep_state(meets: bool) -> DependencyState {
        DependencyState {
            mode: SourceMode::Auto,
            effective: if meets { EffectiveSource::Host } else { EffectiveSource::None },
            origin: Origin::Path,
            installed_version: None,
            baseline_version: String::new(),
            meets_baseline: meets,
            path: None,
            custom_path: None,
        }
    }

    fn sections_for(meets: bool) -> StatusSections {
        StatusSections {
            node: dep_state(meets),
            git: dep_state(false),
            bash: dep_state(true),
            webview2: dep_state(false),
            adlserver: dep_state(true),
            netprobe: NetprobeState {
                registry_ok: true,
                registry_latency_ms: 7,
                ci_token_configured: false,
            },
            data_dir: "/data".into(),
        }
    }

    struct CountingProbe {
        calls: Arc<AtomicUsize>,
        meets: bool,
    }

    impl CountingProbe {
        fn new(meets: bool) -> (Self, Arc<AtomicUsize>) {
            let calls = Arc::new(AtomicUsize::new(0));
            (Self { calls: calls.clone(), meets }, calls)
        }
    }

    impl StatusProbe for CountingProbe {
        fn detect<'a>(
            &'a self,
            _running: bool,
        ) -> Pin<Box<dyn Future<Output = Result<StatusSections, AppError>> + Send + 'a>> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Ok(sections_for(self.meets))
            })
        }
    }

    const TTL: Duration = Duration::from_secs(2);

    #[tokio::test]
    async fn running_warm_cache_reuses_deps_without_probe_and_overlays_fresh_task() {
        let cache = StatusCache::new(None);
        let task = ProgressTask::new();
        let (probe, calls) = CountingProbe::new(true);

        // 空闲先探测一次写入热缓存。
        let seeded = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(seeded["node"]["meetsBaseline"], true);
        assert!(seeded["task"].is_null());

        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        let first = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1, "running warm must not probe");
        assert_eq!(first["node"]["meetsBaseline"], true, "cached deps reused");
        assert_eq!(first["task"]["kind"], "env-node-install");

        task.update(ProgressPhase::Installing, Some(37), 37, 100, false);
        let second = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1, "warm running poll stays probe-free");
        assert_eq!(second["task"]["percent"], 37, "task snapshot is fresh each poll");
        task.finish();
    }

    #[tokio::test]
    async fn running_cold_cache_probes_once_reuses_and_stamps_expired() {
        let cache = StatusCache::new(None);
        let task = ProgressTask::new();
        assert!(task.begin_with("env-git-install", "git 2.56.0", false));
        let (probe, calls) = CountingProbe::new(true);

        let first = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(first["task"]["kind"], "env-git-install");

        let second = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1, "cold running write serves later polls");
        assert_eq!(second["task"]["kind"], "env-git-install");

        assert!(
            cache_get(&cache, TTL).await.is_none(),
            "running-stamped entry must not look TTL-fresh to idle requests"
        );
        assert!(cache_peek(&cache).await.is_some(), "peek still sees the warm snapshot");
        task.finish();
    }

    #[tokio::test]
    async fn idle_ttl_hit_and_expiry_keep_existing_semantics() {
        let cache = StatusCache::new(None);
        let task = ProgressTask::new();
        let (probe, calls) = CountingProbe::new(false);

        resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let hit = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1, "TTL hit must not probe");
        assert!(hit["task"].is_null());

        tokio::time::sleep(Duration::from_millis(15)).await;
        resolve(&cache, Duration::from_millis(10), &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2, "expired TTL must re-probe");
    }

    #[tokio::test]
    async fn running_warm_reuse_leaves_cache_timestamp_unchanged() {
        let cache = StatusCache::new(None);
        let task = ProgressTask::new();
        let (probe, _calls) = CountingProbe::new(true);
        resolve(&cache, TTL, &task, &probe).await.unwrap();
        let before = {
            let guard = cache.lock().await;
            guard.as_ref().map(|(at, _)| *at).expect("seeded cache")
        };

        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        resolve(&cache, TTL, &task, &probe).await.unwrap();
        let after = {
            let guard = cache.lock().await;
            guard.as_ref().map(|(at, _)| *at).expect("cache kept")
        };
        assert_eq!(before, after, "warm running reuse must not rewrite cache");
        task.finish();
    }

    #[tokio::test]
    async fn incomplete_cache_entry_is_treated_as_cold_while_running() {
        let cache = StatusCache::new(None);
        cache_put_at(&cache, Instant::now(), serde_json::json!({ "stale": true })).await;
        let task = ProgressTask::new();
        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        let (probe, calls) = CountingProbe::new(true);

        let value = resolve(&cache, TTL, &task, &probe).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1, "partial cache must not be reused");
        assert_eq!(value["node"]["meetsBaseline"], true);
        assert_eq!(value["task"]["kind"], "env-node-install");
        task.finish();
    }
}

//! PTY 输出合批。
//!
//! ConPTY 透传模式下，子进程每次写控制台对应当前实现里一次（或多次）很小的读取：
//! 构建日志、`dir`、TUI 逐帧重绘在本机实测产生每秒数千个 100–600 字节的块。若每块都
//! 单独送进后端引擎命令队列并触发一次二进制渲染帧生成与前端帧应用，后端要做数千次
//! 队列投递与 render state 更新，前端也会被高帧率重绘拖慢——这些工作会挤占终端输入
//! 与其它面板的响应时间，是「一个终端跑构建，其它终端和输入一起变卡」的主要放大器之一。
//!
//! 本模块按目标 `max_bytes` 攒批，并在 `max_delay` 内落地；`push` 按整块追加，
//! 单块本身超过目标或累计越过目标时按整批落地，不再二次切分（单批最多超过一个块）：
//! 实测同一负载帧数从 14811 降到 75。
//! `max_delay` 只是攒批窗口（默认 8 ms，半帧左右）；实际投递还受下游队列与背压影响，
//! 不在本模块的保证范围内。

use std::time::{Duration, Instant};

/// 单帧目标上限（默认 32 KiB）。
pub const DEFAULT_MAX_BYTES: usize = 32 * 1024;
/// 最长攒批时间：8 ms。再长会让击键回显出现可感知的延迟。
pub const DEFAULT_MAX_DELAY: Duration = Duration::from_millis(8);
/// 硬上限：只约束 `max_bytes` 的配置取值（`new` 里 clamp）；`push` 按整块追加，
/// 单批实际长度可越过该值一个块（调用方在返回 `true` 时立即 flush）。
pub const HARD_MAX_BYTES: usize = 256 * 1024;

/// 输出合批器：`push` 攒批，`take` 取走整批。
///
/// 只做字节与时间判定，不感知 PTY / WS；调用方决定何时 `take` 并投递。
pub struct OutputCoalescer {
    pending: Vec<u8>,
    deadline: Option<Instant>,
    max_bytes: usize,
    max_delay: Duration,
}

impl OutputCoalescer {
    pub fn new(max_bytes: usize, max_delay: Duration) -> Self {
        Self {
            pending: Vec::new(),
            deadline: None,
            // 0 会让每一块都立刻落地（等价于旧行为），这里按 1 处理以免除零语义含糊。
            max_bytes: max_bytes.clamp(1, HARD_MAX_BYTES),
            max_delay,
        }
    }

    /// 追加一块输出；返回 `true` 表示已达字节上限，调用方应立刻 `take` 并投递。
    ///
    /// 首块写入时开始计时：交互输出（提示符、单行回显）等满一个 `max_delay` 窗口落地，
    /// 洪峰输出按字节上限分帧，不等满窗口。
    pub fn push(&mut self, chunk: &[u8]) -> bool {
        if chunk.is_empty() {
            return false;
        }
        if self.pending.is_empty() {
            self.deadline = Some(Instant::now() + self.max_delay);
        }
        self.pending.extend_from_slice(chunk);
        self.pending.len() >= self.max_bytes
    }

    /// 当前批次的落地截止时间（`None` = 没有待落地内容）。
    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// 取走整批；无内容返回 `None`（并清空截止时间）。
    pub fn take(&mut self) -> Option<Vec<u8>> {
        self.deadline = None;
        if self.pending.is_empty() {
            return None;
        }
        Some(std::mem::take(&mut self.pending))
    }
}

impl Default for OutputCoalescer {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_BYTES, DEFAULT_MAX_DELAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_chunks_do_not_flush_before_deadline() {
        let mut coalescer = OutputCoalescer::default();
        assert!(!coalescer.push(b"abc"));
        assert!(!coalescer.push(b"def"));
        // 未到 8 ms：保持攒批，内容按到达顺序拼接。
        assert_eq!(coalescer.take().as_deref(), Some(&b"abcdef"[..]));
        assert!(coalescer.take().is_none());
        assert!(coalescer.deadline().is_none());
    }

    #[test]
    fn reaching_byte_cap_flushes_immediately() {
        let mut coalescer = OutputCoalescer::new(8, Duration::from_millis(8));
        assert!(!coalescer.push(b"1234"));
        assert!(coalescer.push(b"5678"));
        assert_eq!(coalescer.take().as_deref(), Some(&b"12345678"[..]));
    }

    #[test]
    fn deadline_is_set_on_first_chunk_and_cleared_by_take() {
        let max_delay = Duration::from_millis(50);
        let mut coalescer = OutputCoalescer::new(DEFAULT_MAX_BYTES, max_delay);
        assert!(coalescer.deadline().is_none());
        coalescer.push(b"x");
        let deadline = coalescer.deadline().expect("first chunk starts the timer");
        assert!(deadline <= Instant::now() + max_delay);
        // 后续块不重置计时：否则持续输出会无限推迟落地。
        coalescer.push(b"y");
        assert_eq!(coalescer.deadline(), Some(deadline));
        coalescer.take();
        assert!(coalescer.deadline().is_none());
    }

    #[test]
    fn byte_cap_is_clamped_to_hard_limit() {
        let mut coalescer = OutputCoalescer::new(usize::MAX, Duration::from_millis(8));
        // 越过硬上限时必须落地，不能继续等更小的目标上限。
        let huge = vec![b'a'; HARD_MAX_BYTES];
        assert!(coalescer.push(&huge));
        assert_eq!(coalescer.take().map(|batch| batch.len()), Some(HARD_MAX_BYTES));
    }

    #[test]
    fn oversized_pending_chunks_flush_whole_past_hard_limit() {
        let mut coalescer = OutputCoalescer::new(HARD_MAX_BYTES, Duration::from_millis(8));
        let chunk = vec![b'a'; HARD_MAX_BYTES * 3 / 4];
        assert!(!coalescer.push(&chunk));
        // 两块都在上限内，但合起来越过硬上限：按整块落地，不切分。
        assert!(coalescer.push(&chunk));
        assert_eq!(coalescer.take().map(|batch| batch.len()), Some(HARD_MAX_BYTES * 3 / 2));
    }

    #[test]
    fn preserves_raw_bytes_and_split_multibyte_sequences() {
        let mut coalescer = OutputCoalescer::default();
        // 本用例锁定合批器自身的原始字节保真：非法 UTF-8 与跨 push 边界拆分的「中」(e4 b8 ad) 均按原字节返回。
        assert!(!coalescer.push(&[0xff, 0xfe, 0x80]));
        assert!(!coalescer.push(&[0xe4, 0xb8]));
        assert!(!coalescer.push(&[0xad]));
        assert_eq!(coalescer.take().as_deref(), Some(&[0xff, 0xfe, 0x80, 0xe4, 0xb8, 0xad][..]));
    }

    #[test]
    fn empty_chunks_are_noops() {
        let mut coalescer = OutputCoalescer::default();
        assert!(!coalescer.push(b""));
        assert!(coalescer.deadline().is_none());
        assert!(coalescer.take().is_none());
    }
}

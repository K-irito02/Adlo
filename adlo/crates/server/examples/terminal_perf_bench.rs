//! Repeatable synthetic terminal throughput benchmark.
//!
//! Run: `cargo run -p adl-server --example terminal_perf_bench`
//! Optional: `TERMINAL_BENCH_FRAMES=200` (defaults to 200).

use adl_ghostty_vt::{Dirty, RenderState, Terminal, init};
use adl_server::terminal_engine::encode_render_frame;
use std::time::Instant;

const COLS: u16 = 90;
const ROWS: u16 = 42;
const DEFAULT_FRAMES: usize = 200;

fn synthetic_frame(index: usize) -> String {
    let mut out = String::from("\x1b[H");
    out.push_str(&format!(
        "\x1b[1;38;5;33mOpenCode TUI synthetic workload frame {index:04}\x1b[0m\r\n"
    ));
    for row in 0..ROWS as usize - 2 {
        let line = if row % 7 == 0 {
            format!("\x1b[38;5;245m-- task {row:02} editing src/module_{row:02}.ts --\x1b[0m")
        } else if row == index % (ROWS as usize - 2) {
            format!("\x1b[1;38;5;34m> streaming output row {row:02} {:04}\x1b[0m", index * row)
        } else {
            format!(
                "  \x1b[38;5;250mstatus line {row:02} progress {:>3}% token {}\x1b[0m",
                (index * 3 + row) % 100,
                index * row + row
            )
        };
        out.push_str(&line);
        out.push_str("\x1b[K\r\n");
    }
    out.push_str("\x1b[38;5;39m> prompt\x1b[0m");
    out
}

fn main() {
    init().expect("libghostty-vt init");
    let frames = std::env::var("TERMINAL_BENCH_FRAMES")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_FRAMES);

    let mut terminal = Terminal::new(COLS, ROWS).expect("terminal");
    terminal.resize(COLS, ROWS, 8, 16).expect("resize");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"\x1b[?1049h");

    let payloads: Vec<String> = (0..frames).map(synthetic_frame).collect();
    let input_bytes: usize = payloads.iter().map(String::len).sum();
    let mut encoded_bytes = 0usize;
    let mut full_frames = 0usize;
    let mut partial_frames = 0usize;
    let mut dirty_false = 0usize;
    let mut frame_times = Vec::with_capacity(frames);

    let started = Instant::now();
    for (index, payload) in payloads.iter().enumerate() {
        let frame_started = Instant::now();
        terminal.write(payload.as_bytes());
        let dirty = render.update(&mut terminal).expect("render update");
        let frame = match dirty {
            Dirty::Full => {
                full_frames += 1;
                render.frame(&terminal).expect("full frame")
            },
            Dirty::Partial => {
                partial_frames += 1;
                render.dirty_frame(&terminal).expect("dirty frame")
            },
            Dirty::False => {
                dirty_false += 1;
                continue;
            },
        };
        let bytes = encode_render_frame("perf_bench", &frame, matches!(dirty, Dirty::Full));
        encoded_bytes += bytes.len();
        render.clean().expect("render clean");
        frame_times.push((index, frame_started.elapsed().as_secs_f64() * 1000.0));
    }
    let elapsed = started.elapsed().as_secs_f64();
    let rendered = full_frames + partial_frames;
    let mut sorted_ms: Vec<f64> = frame_times.iter().map(|(_, ms)| *ms).collect();
    sorted_ms.sort_by(|a, b| a.total_cmp(b));
    let max_ms = sorted_ms.last().copied().unwrap_or(0.0);
    let p95_ms =
        sorted_ms.get((sorted_ms.len().saturating_sub(1) * 95) / 100).copied().unwrap_or(0.0);
    let avg_ms = if rendered == 0 { 0.0 } else { sorted_ms.iter().sum::<f64>() / rendered as f64 };

    println!(
        "terminal_perf_bench frames={frames} rendered={rendered} full={full_frames} partial={partial_frames} dirty_false={dirty_false} elapsed_ms={:.2} avg_frame_ms={avg_ms:.3} p95_frame_ms={p95_ms:.3} max_frame_ms={max_ms:.3} frames_per_s={:.1} input_bytes={input_bytes} encoded_bytes={encoded_bytes} mb_per_s={:.2}",
        elapsed * 1000.0,
        rendered as f64 / elapsed.max(0.001),
        input_bytes as f64 / elapsed.max(0.001) / 1_048_576.0,
    );
}

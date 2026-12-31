//! Left-bar system monitor: compact CPU/memory mini card plus the expanded
//! disk/network/process detail view.

use adlo_protocol::{DiskStat, NetStat, ProcessStat, SystemSnapshot};
use rune::{El, ScrollSpec, col, el, icon, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};

fn clamp_percent(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value.min(100.0)
    } else {
        0.0
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[0])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

fn format_uptime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

fn bar(tokens: AdloTokens, percent: f32) -> El {
    let percent = clamp_percent(percent);
    let mut track = row()
        .grow(1.0)
        .min_w(0.0)
        .h(4.0)
        .radius(2.0)
        .fill(tokens.border_subtle);
    if percent > 0.0 {
        track = track.child(
            el().grow(percent / 100.0)
                .h_full()
                .fill(tokens.text_secondary),
        );
    }
    if percent < 100.0 {
        track = track.child(
            el().grow((100.0 - percent) / 100.0)
                .h_full()
                .fill(rune::Color::TRANSPARENT),
        );
    }
    track
}

fn mini_row(tokens: AdloTokens, label: String, percent: f32, key: &str) -> El {
    row()
        .key(key)
        .w_full()
        .gap(6.0)
        .items_center()
        .child(txt(label, tokens.text_muted, 10.0, 400.0).w(34.0).shrink())
        .child(bar(tokens, percent))
        .child(
            txt(
                format!("{:.0}%", clamp_percent(percent)),
                tokens.text_secondary,
                10.0,
                400.0,
            )
            .w(30.0)
            .align(rune::Align::End),
        )
}

fn section(tokens: AdloTokens, label: &str, key: &str) -> El {
    row()
        .key(key)
        .w_full()
        .gap(6.0)
        .items_center()
        .child(icon(&icons::MONITOR, 12.0).color(tokens.text_muted))
        .child(txt(label, tokens.text_secondary, 11.0, 600.0))
}

fn memory_percent(snapshot: &SystemSnapshot) -> f32 {
    if snapshot.memory_total == 0 {
        0.0
    } else {
        snapshot.memory_used as f32 / snapshot.memory_total as f32 * 100.0
    }
}

fn mini(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let (cpu, memory) = state
        .sysmon
        .snapshot
        .as_ref()
        .map(|snapshot| (snapshot.cpu_total, memory_percent(snapshot)))
        .unwrap_or((0.0, 0.0));
    col()
        .key("leftbar-sysmon-mini")
        .w_full()
        .px(8.0)
        .pb(8.0)
        .gap(4.0)
        .child(mini_row(
            tokens,
            t(language, "sys.cpu").to_string(),
            cpu,
            "leftbar-cpu",
        ))
        .child(mini_row(
            tokens,
            t(language, "sys.memory").to_string(),
            memory,
            "leftbar-memory",
        ))
}

fn disk_rows(tokens: AdloTokens, disks: &[DiskStat]) -> El {
    let mut list = col().w_full().gap(4.0);
    if disks.is_empty() {
        return list;
    }
    for (index, disk) in disks.iter().enumerate() {
        let used = disk.total.saturating_sub(disk.available);
        list = list.child(
            row()
                .key(format!("leftbar-sysmon-disk-{index}"))
                .w_full()
                .gap(6.0)
                .items_center()
                .child(txt(disk.mount.clone(), tokens.text_secondary, 11.0, 400.0).grow(1.0))
                .child(txt(
                    format!("{} / {}", format_bytes(used), format_bytes(disk.total)),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
    }
    list
}

fn network_rows(tokens: AdloTokens, networks: &[NetStat]) -> El {
    let mut list = col().w_full().gap(4.0);
    for (index, network) in networks.iter().enumerate() {
        list = list.child(
            row()
                .key(format!("leftbar-sysmon-net-{index}"))
                .w_full()
                .gap(6.0)
                .items_center()
                .child(txt(network.name.clone(), tokens.text_secondary, 11.0, 400.0).grow(1.0))
                .child(txt(
                    format!(
                        "↑ {}/s  ↓ {}/s",
                        format_bytes(network.tx_bps),
                        format_bytes(network.rx_bps)
                    ),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
    }
    list
}

fn process_rows(tokens: AdloTokens, processes: &[ProcessStat]) -> El {
    let mut list = col().w_full().gap(4.0);
    for process in processes {
        list = list.child(
            row()
                .key(format!("leftbar-sysmon-process-{}", process.pid))
                .w_full()
                .gap(4.0)
                .items_center()
                .child(
                    txt(process.name.clone(), tokens.text_secondary, 11.0, 400.0)
                        .grow(1.0)
                        .truncate(),
                )
                .child(txt(
                    format!(
                        "{}  {:.1}%  {}",
                        process.pid,
                        process.cpu_usage,
                        format_bytes(process.memory)
                    ),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
    }
    list
}

fn details(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let Some(snapshot) = state.sysmon.snapshot.as_ref() else {
        return col()
            .key("leftbar-sysmon-details")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .child(if state.sysmon.loading {
                hint(tokens, t(language, "clipboard.loading"))
            } else {
                hint(tokens, t(language, "sys.empty"))
            });
    };
    let language = state.language;
    let mut body = col()
        .key("leftbar-sysmon-details")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(10.0)
        .padding(8.0)
        .child(section(
            tokens,
            t(language, "sys.cpu"),
            "leftbar-sysmon-cpu-section",
        ))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(txt(t(language, "sys.cpu"), tokens.text_muted, 11.0, 400.0).w(34.0))
                .child(bar(tokens, snapshot.cpu_total))
                .child(txt(
                    format!("{:.0}%", clamp_percent(snapshot.cpu_total)),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )),
        )
        .child(section(
            tokens,
            t(language, "sys.memory"),
            "leftbar-sysmon-memory-section",
        ))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(txt(
                    format!(
                        "{} / {}",
                        format_bytes(snapshot.memory_used),
                        format_bytes(snapshot.memory_total)
                    ),
                    tokens.text_muted,
                    10.0,
                    400.0,
                ))
                .child(bar(tokens, memory_percent(snapshot)))
                .child(txt(
                    format!("{:.0}%", memory_percent(snapshot)),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )),
        )
        .child(txt(
            format!(
                "{}: {}",
                t(language, "sys.uptime"),
                format_uptime(snapshot.uptime_secs)
            ),
            tokens.text_muted,
            10.0,
            400.0,
        ))
        .child(section(
            tokens,
            t(language, "sys.disks"),
            "leftbar-sysmon-disks-section",
        ));
    let disks = disk_rows(tokens, &snapshot.disks);
    body = body.child(if snapshot.disks.is_empty() {
        hint(tokens, t(language, "sys.empty"))
    } else {
        disks
    });
    body = body.child(section(
        tokens,
        t(language, "sys.network"),
        "leftbar-sysmon-network-section",
    ));
    let networks = network_rows(tokens, &snapshot.networks);
    body = body.child(if snapshot.networks.is_empty() {
        hint(tokens, t(language, "sys.empty"))
    } else {
        networks
    });
    body = body
        .child(section(
            tokens,
            t(language, "sys.processTopN"),
            "leftbar-sysmon-processes-section",
        ))
        .child(if snapshot.processes.is_empty() {
            hint(tokens, t(language, "sys.empty"))
        } else {
            process_rows(tokens, &snapshot.processes)
        });
    if let Some(error) = &state.sysmon.error {
        body = body.child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap());
    }
    body
}

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let collapsed = state.shell.sysmon_collapsed;
    let label = t(language, "shell.left.sysmon");
    let header = row()
        .key("leftbar-sysmon-toggle")
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::MONITOR, 14.0).color(tokens.text_muted))
        .child(txt(label, tokens.text_secondary, 12.0, 500.0))
        .child(el().grow(1.0))
        .child(
            icon(
                if collapsed {
                    &icons::CHEVRON_UP
                } else {
                    &icons::CHEVRON_DOWN
                },
                14.0,
            )
            .color(tokens.text_muted),
        )
        .on_press(|s: &mut AppState| dispatch(s, Action::SysmonCollapsedToggle));
    let mut root = col()
        .key("leftbar-sysmon")
        .role("region")
        .label(label.to_string())
        .w_full()
        .h(if collapsed { 73.0 } else { 331.0 })
        .min_h(0.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
        .child(header);
    root = if collapsed {
        root.child(mini(state, tokens))
    } else {
        root.child(details(state, tokens))
    };
    root
}

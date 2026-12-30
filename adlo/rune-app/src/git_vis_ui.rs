//! Git visualization panel for the Rune shell (Slice 7).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{El, col, el, row};

use crate::State;
use crate::i18n::Lang;
use crate::theme::Theme;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

#[derive(Default)]
pub struct GitVisUiState {
    pub open: bool,
    pub loading: bool,
    pub root_path: String,
    pub bundle: Option<crate::git_vis::GitVisBundle>,
    pub error: Option<String>,
}

pub fn current_root(state: &State) -> String {
    state
        .workspace
        .workspace_root_for_selected()
        .or_else(|| {
            state
                .workspace
                .visible_workspaces()
                .into_iter()
                .next()
                .map(|workspace| workspace.path.clone())
        })
        .unwrap_or_default()
}

pub fn git_vis_view(state: &State, t: &Theme, _lang: Lang) -> El {
    let root = if state.git_vis.root_path.is_empty() {
        current_root(state)
    } else {
        state.git_vis.root_path.clone()
    };
    let refresh_root = root.clone();
    let mut root_el = col().key("git-vis-view").w_full().h_full().min_h(0.0).gap(8.0).child(
        row()
            .key("git-vis-toolbar")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                raw_text("Git 可视化")
                    .key("git-vis-title")
                    .font(type_::LABEL)
                    .color(t.text)
                    .truncate(),
            )
            .child(el().grow(1.0))
            .child(
                raw_text("返回变更")
                    .key("git-vis-back")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .on_press(|state: &mut State| state.git_vis.open = false),
            )
            .child(
                raw_text("刷新")
                    .key("git-vis-refresh")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(move |state: &mut State| {
                        crate::request_git_vis(state, refresh_root.clone());
                    }),
            ),
    );
    if root.is_empty() {
        root_el = root_el.child(
            raw_text("请先打开一个工作区")
                .key("git-vis-no-workspace")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
        return root_el;
    }
    root_el = root_el.child(
        crate::dynamic_text(root)
            .key("git-vis-root")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .truncate(),
    );
    if state.git_vis.loading {
        root_el = root_el.child(
            raw_text("正在加载 Git 可视化数据…")
                .key("git-vis-loading")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(error) = &state.git_vis.error {
        root_el = root_el.child(
            crate::dynamic_text(error.clone())
                .key("git-vis-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    let Some(bundle) = &state.git_vis.bundle else {
        return root_el.child(
            raw_text("暂无数据").key("git-vis-empty").font(type_::LABEL).color(t.text_secondary),
        );
    };
    let mut content = col().key("git-vis-content").w_full().gap(8.0);
    for (idx, error) in bundle.errors.iter().enumerate() {
        content = content.child(
            crate::dynamic_text(error.clone())
                .key(format!("git-vis-section-error-{idx}"))
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    let total_additions: i32 = bundle.evolution_days.iter().map(|day| day.additions).sum();
    let total_deletions: i32 = bundle.evolution_days.iter().map(|day| day.deletions).sum();
    let summary = format!(
        "提交 {} · 贡献者 {} · 分支 {} · 边 {} · 首次提交 {} · +{} / -{}",
        bundle.commits.len(),
        bundle.contributor_count,
        bundle.branches.len(),
        bundle.edges,
        bundle.first_year.map(|year| year.to_string()).unwrap_or_else(|| "—".to_string()),
        total_additions,
        total_deletions
    );
    content = content
        .child(raw_text(summary).key("git-vis-summary").font(type_::LABEL).color(t.text).wrap());

    let mut graph = col().key("git-vis-branch-graph").w_full().gap(2.0).child(
        raw_text(format!("分支图谱（{} 节点）", bundle.branch_nodes.len()))
            .key("git-vis-branch-title")
            .font(type_::LABEL)
            .color(t.text),
    );
    for (idx, node) in bundle.branch_nodes.iter().take(20).enumerate() {
        let refs = if node.refs.is_empty() {
            String::new()
        } else {
            format!(" [{}]", node.refs.join(", "))
        };
        graph = graph.child(
            crate::dynamic_text(format!(
                "{} {}{} · {} · {}",
                node.short_hash, node.branch, refs, node.author, node.message
            ))
            .key(format!("git-vis-node-{idx}"))
            .font(type_::LABEL)
            .color(t.text_secondary)
            .truncate(),
        );
    }
    content = content.child(graph);

    let mut commits = col().key("git-vis-commits").w_full().gap(2.0).child(
        raw_text(format!("最近提交（{}）", bundle.commits.len()))
            .key("git-vis-commits-title")
            .font(type_::LABEL)
            .color(t.text),
    );
    for (idx, commit) in bundle.commits.iter().take(15).enumerate() {
        commits = commits.child(
            crate::dynamic_text(format!(
                "{} · {} · {} · {}",
                commit.short_hash, commit.author, commit.date, commit.message
            ))
            .key(format!("git-vis-commit-{idx}"))
            .font(type_::LABEL)
            .color(t.text_secondary)
            .truncate(),
        );
    }
    content = content.child(commits);

    let mut evolution = col().key("git-vis-evolution").w_full().gap(2.0).child(
        raw_text(format!("代码演进（{} 天）", bundle.evolution_days.len()))
            .key("git-vis-evolution-title")
            .font(type_::LABEL)
            .color(t.text),
    );
    for (idx, day) in bundle.evolution_days.iter().rev().take(10).enumerate() {
        evolution = evolution.child(
            crate::dynamic_text(format!("{} · +{} / -{}", day.date, day.additions, day.deletions))
                .key(format!("git-vis-day-{idx}"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    content = content.child(evolution);

    if !bundle.contributor_modules.is_empty() {
        let mut modules = col().key("git-vis-contributors").w_full().gap(2.0).child(
            raw_text("贡献者模块")
                .key("git-vis-contributors-title")
                .font(type_::LABEL)
                .color(t.text),
        );
        for (idx, row_item) in bundle.contributor_modules.iter().take(10).enumerate() {
            let top: Vec<String> = row_item
                .modules
                .iter()
                .take(3)
                .map(|module| format!("{}×{}", module.module, module.count))
                .collect();
            modules = modules.child(
                crate::dynamic_text(format!("{} · {}", row_item.author, top.join(", ")))
                    .key(format!("git-vis-contributor-{idx}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .truncate(),
            );
        }
        content = content.child(modules);
    }

    if !bundle.hotspots.is_empty() {
        let mut hotspots = col().key("git-vis-hotspots").w_full().gap(2.0).child(
            raw_text(format!("文件热点（{}）", bundle.hotspots.len()))
                .key("git-vis-hotspots-title")
                .font(type_::LABEL)
                .color(t.text),
        );
        for (idx, file) in bundle.hotspots.iter().take(15).enumerate() {
            hotspots = hotspots.child(
                raw_text(format!(
                    "{} · {} 次 · +{} / -{}",
                    file.path, file.change_count, file.additions, file.deletions
                ))
                .key(format!("git-vis-hotspot-{idx}"))
                .font(type_::LABEL)
                .color(t.text_secondary)
                .truncate(),
            );
        }
        content = content.child(hotspots);
    }
    root_el.child(content.scroll(rune::ScrollSpec { stick_bottom: false }))
}

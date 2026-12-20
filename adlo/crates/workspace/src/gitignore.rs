//! `.gitignore` 链式匹配（类 git 语义最小子集，与前端
//! `frontend/src/shared/ipc/searchIgnore.ts` 镜像实现）。
//!
//! - 规则集按"根在前、深层在后"传入，文件内按行序排列，**最后命中的规则获胜**；
//! - `!` 取反可把文件加回，但父目录被排除后其下文件不可再被加回（git 原生规则）；
//! - 支持 `*`（不跨 `/`）、`?`、`**`（跨分隔符）、`[...]` 字符组、行尾 `/`（仅目录）、
//!   行首 `/` 或含 `/`（锚定到规则所在目录），其余为任意层级 basename 匹配。
//!
//! 已知与 git 原生的偏差（与前端镜像一致，罕见输入才触发；
//! 端特有差异见前端 `frontend/src/shared/ipc/searchIgnore.ts` 文件头，两表互为镜像）：
//! - 行首尾空白一律去除（git 行首空格有意义）；
//! - `[...]` 类内转义（`[\]]`、`[a\-z]`）不支持，按字面处理；
//! - 大小写敏感（`core.ignorecase` 例外未建模）；
//! - 单个 `.gitignore` 超体积上限或链超文件数上限时跳过后记 `warn!`（每进程一次），
//!   单行超长静默跳过。
//!
//! 单测用例与前端 `searchIgnore.test.ts` 逐项对照：任一侧改动语义都会在各自测试里失败。

use std::path::Path;

/// 单个 `.gitignore` 文件（`base_dir` 为其所在目录相对工作区根的路径，根为 `""`）。
pub struct GitignoreRuleSet {
    pub base_dir: String,
    pub content: String,
}

struct ParsedPattern {
    negate: bool,
    dir_only: bool,
    anchored: bool,
    body: String,
}

/// 单行长度上限（按字节计）：超限行跳过（防止恶意超长模式触发回溯爆炸，事项 F3）。
const MAX_PATTERN_LINE_LEN: usize = 1024;

fn parse_line(raw: &str) -> Option<ParsedPattern> {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('#') || line.len() > MAX_PATTERN_LINE_LEN {
        return None;
    }
    let mut negate = false;
    let mut body = line;
    if let Some(rest) = body.strip_prefix('!') {
        negate = true;
        body = rest;
    } else if let Some(rest) = body.strip_prefix("\\!").or_else(|| body.strip_prefix("\\#")) {
        body = rest;
    }
    if body.is_empty() {
        return None;
    }
    let mut dir_only = false;
    if body.ends_with('/') {
        dir_only = true;
        // 只去一个尾斜杠，与前端 `stripTrailingSlash` 对齐（事项 F6）。
        body = body.strip_suffix('/').unwrap_or(body);
    }
    let mut anchored = false;
    if let Some(rest) = body.strip_prefix('/') {
        anchored = true;
        body = rest;
    } else if body.contains('/') {
        anchored = true;
    }
    if body.is_empty() {
        return None;
    }
    Some(ParsedPattern { negate, dir_only, anchored, body: body.to_string() })
}

/// glob 全串匹配：`*` 不跨 `/`（git 语义），`?` 匹配单个非 `/` 字符，
/// `**` 跨分隔符匹配任意（含空），`[...]` 为字符组。
fn glob_match(pattern: &str, text: &str) -> bool {
    fn rec(p: &[char], t: &[char]) -> bool {
        if p.is_empty() {
            return t.is_empty();
        }
        if p[0] == '*' {
            // `**`：跨分隔符匹配任意（含空）。
            if p.get(1) == Some(&'*') {
                let mut rest = &p[2..];
                // `/**/` 整体可省略（匹配零层或多层）。
                if rest.first() == Some(&'/') {
                    rest = &rest[1..];
                    if rec(rest, t) {
                        return true;
                    }
                }
                let mut i = 0;
                while i <= t.len() {
                    if rec(rest, &t[i..]) {
                        return true;
                    }
                    i += 1;
                }
                return false;
            }
            // `*`：贪心匹配，但消耗永不含 `/` 本身（先尝试后 break：
            // `*/x` 须能匹配单层 `a/x`，break 只能阻止跨过 `/` 继续）。
            let mut i = 0;
            while i <= t.len() {
                if rec(&p[1..], &t[i..]) {
                    return true;
                }
                if i < t.len() && t[i] == '/' {
                    break;
                }
                i += 1;
            }
            return false;
        }
        if t.is_empty() {
            return false;
        }
        match p[0] {
            '?' => {
                if t[0] == '/' {
                    return false;
                }
                rec(&p[1..], &t[1..])
            },
            '[' => {
                let end = p.iter().position(|&c| c == ']');
                let Some(end) = end else {
                    return p[0] == t[0] && rec(&p[1..], &t[1..]);
                };
                if !char_class_match(&p[1..end], t[0]) {
                    return false;
                }
                rec(&p[end + 1..], &t[1..])
            },
            c => {
                if c == t[0] {
                    rec(&p[1..], &t[1..])
                } else {
                    false
                }
            },
        }
    }
    rec(&pattern.chars().collect::<Vec<_>>(), &text.chars().collect::<Vec<_>>())
}

/// `[...]` 字符组匹配（含 `[^...]` 取反与 `a-z` 范围；类内转义不支持，见文件头偏差表）。
fn char_class_match(class: &[char], c: char) -> bool {
    let (negated, class) = match class.first() {
        Some('^') | Some('!') => (true, &class[1..]),
        _ => (false, class),
    };
    let mut matched = false;
    let mut i = 0;
    while i < class.len() {
        if i + 2 < class.len() && class[i + 1] == '-' {
            if class[i] <= c && c <= class[i + 2] {
                matched = true;
                break;
            }
            i += 3;
        } else {
            if class[i] == c {
                matched = true;
                break;
            }
            i += 1;
        }
    }
    matched != negated
}

fn pattern_matches(pattern: &ParsedPattern, rel: &str, is_dir: bool) -> bool {
    if pattern.anchored {
        if glob_match(&pattern.body, rel) {
            return true;
        }
        // 目录规则同时覆盖其下所有后代：文件路径的任一祖先前缀命中即视为命中。
        if pattern.dir_only && !is_dir {
            let mut prefix = String::new();
            for segment in rel.split('/').take(rel.split('/').count().saturating_sub(1)) {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(segment);
                if glob_match(&pattern.body, &prefix) {
                    return true;
                }
            }
        }
        return false;
    }
    // 非锚定：任意层级的段名匹配即可；目录规则跳过文件自身的 basename。
    let segments: Vec<&str> = rel.split('/').collect();
    let end =
        if !is_dir && pattern.dir_only { segments.len().saturating_sub(1) } else { segments.len() };
    segments[..end].iter().any(|segment| glob_match(&pattern.body, segment))
}

struct CompiledSet {
    base_dir: String,
    patterns: Vec<ParsedPattern>,
}

/// 编译后的 `.gitignore` 链判定器（`is_ignored(相对路径, 是否目录)`）。
pub struct GitignoreMatcher {
    sets: Vec<CompiledSet>,
}

impl GitignoreMatcher {
    pub fn new(rule_sets: &[GitignoreRuleSet]) -> Self {
        let sets = rule_sets
            .iter()
            .map(|set| {
                let base_dir = set.base_dir.replace('\\', "/");
                let base_dir = base_dir.trim_matches('/').to_string();
                let patterns = set.content.lines().filter_map(parse_line).collect();
                CompiledSet { base_dir, patterns }
            })
            .collect();
        Self { sets }
    }

    fn relative_to_base<'a>(&self, path: &'a str, base_dir: &str) -> Option<&'a str> {
        if base_dir.is_empty() {
            return Some(path);
        }
        if path == base_dir {
            return Some("");
        }
        path.strip_prefix(base_dir).and_then(|rest| rest.strip_prefix('/'))
    }

    fn evaluate(&self, path: &str, is_dir: bool) -> bool {
        let mut ignored = false;
        for set in &self.sets {
            let Some(rel) = self.relative_to_base(path, &set.base_dir) else {
                continue;
            };
            // 空 rel 表示"规则目录自身"：.gitignore 只作用于其所在目录之下，
            // 不作用于目录自身（否则子目录的 `*` 会把自身判为忽略，
            // 祖先短路直接返回 true，同文件的 `!` 永无加回机会；与前端镜像一致）。
            if rel.is_empty() {
                continue;
            }
            for pattern in &set.patterns {
                if pattern_matches(pattern, rel, is_dir) {
                    ignored = !pattern.negate;
                }
            }
        }
        ignored
    }

    /// 路径是否被忽略。父目录被排除后其下文件不可再被加回：先逐层判定祖先目录。
    pub fn is_ignored(&self, relative_path: &str, is_dir: bool) -> bool {
        let path = relative_path.replace('\\', "/");
        let path = path.trim_matches('/');
        if path.is_empty() || path == "." || path.starts_with("../") {
            return false;
        }
        let segments: Vec<&str> = path.split('/').collect();
        let mut prefix = String::new();
        for (i, segment) in segments.iter().enumerate() {
            if i > 0 {
                prefix.push('/');
            }
            prefix.push_str(segment);
            if i + 1 < segments.len() && self.evaluate(&prefix, true) {
                return true;
            }
        }
        self.evaluate(path, is_dir)
    }
}

/// 自工作区根向下收集全部 `.gitignore`（根在前、深层在后；上限 64 个防超深嵌套）。
/// 缺失/不可读即跳过（记 debug 日志，排查"规则不生效"时可查）；每次检索重新收集
///（改完下次检索立即生效，不做缓存——检索本就全树 walk，.gitignore 文件极少）。
/// 单个文件超 64KB 跳过并记 warn（防止恶意超大文件整读，事项 F3）。
pub fn load_gitignore_chain(root: &Path) -> Vec<GitignoreRuleSet> {
    const MAX_GITIGNORE_FILES: usize = 64;
    const MAX_GITIGNORE_BYTES: u64 = 64 * 1024;
    let mut sets: Vec<GitignoreRuleSet> = Vec::new();
    let mut stack: Vec<String> = vec![String::new()];
    while let Some(dir) = stack.pop() {
        if sets.len() >= MAX_GITIGNORE_FILES {
            // 病态仓库才触发：每进程只记一次，避免击键防抖检索刷屏（事项 N2）。
            static WARNED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                tracing::warn!(
                    "load_gitignore_chain: more than {MAX_GITIGNORE_FILES} .gitignore files, deeper rules dropped"
                );
            }
            break;
        }
        let abs = if dir.is_empty() { root.to_path_buf() } else { root.join(&dir) };
        let entries = match std::fs::read_dir(&abs) {
            Ok(entries) => entries,
            Err(error) => {
                tracing::debug!(path = %abs.display(), error = %error, "load_gitignore_chain: unreadable dir, skipped");
                continue;
            },
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(error) => {
                    tracing::debug!(path = %entry.path().display(), error = %error, "load_gitignore_chain: stat failed, skipped");
                    continue;
                },
            };
            if file_type.is_dir() {
                if name == ".git" || name == "node_modules" {
                    continue;
                }
                stack.push(if dir.is_empty() { name } else { format!("{dir}/{name}") });
            } else if name == ".gitignore" {
                let too_big = entry
                    .metadata()
                    .map(|metadata| metadata.len() > MAX_GITIGNORE_BYTES)
                    .unwrap_or(false);
                if too_big {
                    // 同 64 文件截断：每进程只记一次，避免击键防抖检索刷屏（事项 N2-b）。
                    static WARNED_OVERSIZED: std::sync::atomic::AtomicBool =
                        std::sync::atomic::AtomicBool::new(false);
                    if !WARNED_OVERSIZED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        tracing::warn!(
                            path = %entry.path().display(),
                            "load_gitignore_chain: oversized .gitignore skipped"
                        );
                    }
                    continue;
                }
                match std::fs::read_to_string(entry.path()) {
                    Ok(content) => sets.push(GitignoreRuleSet { base_dir: dir.clone(), content }),
                    Err(error) => {
                        tracing::debug!(path = %entry.path().display(), error = %error, "load_gitignore_chain: unreadable file, skipped");
                    },
                }
            }
        }
    }
    // 栈是 LIFO：按 baseDir 路径长度排序（祖先路径更短）保证根在前、深层在后（同级顺序无关）。
    sets.sort_by_key(|set| set.base_dir.len());
    sets
}

#[cfg(test)]
mod gitignore_tests {
    use super::*;

    fn matcher(sets: &[(&str, &str)]) -> GitignoreMatcher {
        GitignoreMatcher::new(
            &sets
                .iter()
                .map(|(base_dir, content)| GitignoreRuleSet {
                    base_dir: (*base_dir).to_string(),
                    content: (*content).to_string(),
                })
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn ignores_blank_lines_and_comments() {
        let m = matcher(&[("", "# comment\n\n*.log\n")]);
        assert!(m.is_ignored("a.log", false));
        assert!(m.is_ignored("sub/b.log", false));
        assert!(!m.is_ignored("a.LOG", false));
        assert!(!m.is_ignored("a.md", false));
    }

    #[test]
    fn trailing_slash_covers_directory_contents() {
        let m = matcher(&[("", "build/\n")]);
        assert!(m.is_ignored("build", true));
        assert!(m.is_ignored("build/out.js", false));
        assert!(m.is_ignored("src/build/x.js", false));
        assert!(!m.is_ignored("build.js", false));
    }

    #[test]
    fn negation_within_same_file() {
        let m = matcher(&[("", "*.log\n!keep.log\n")]);
        assert!(m.is_ignored("debug.log", false));
        assert!(!m.is_ignored("keep.log", false));
        assert!(!m.is_ignored("sub/keep.log", false));
    }

    #[test]
    fn deeper_files_override_shallower_ones() {
        let m = matcher(&[("", "*.log\n"), ("sub", "!keep.log\n")]);
        assert!(m.is_ignored("a.log", false));
        assert!(m.is_ignored("sub/debug.log", false));
        assert!(!m.is_ignored("sub/keep.log", false));
        assert!(m.is_ignored("keep.log", false));
    }

    #[test]
    fn cannot_reinclude_below_excluded_parent() {
        let m = matcher(&[("", "build/\n"), ("build", "!out.txt\n")]);
        assert!(m.is_ignored("build/out.txt", false));
    }

    #[test]
    fn leading_slash_anchors_to_gitignore_location() {
        let m = matcher(&[("", "/root-only.log\n")]);
        assert!(m.is_ignored("root-only.log", false));
        assert!(!m.is_ignored("sub/root-only.log", false));
    }

    #[test]
    fn double_star_crosses_separators() {
        let m = matcher(&[("", "**/gen/**.js\n")]);
        assert!(m.is_ignored("gen/a.js", false));
        assert!(m.is_ignored("x/gen/deep/a.js", false));
        assert!(!m.is_ignored("x/a.js", false));
    }

    #[test]
    fn anchored_star_stays_within_one_level() {
        let m = matcher(&[("", "doc/*.txt\n")]);
        assert!(m.is_ignored("doc/a.txt", false));
        assert!(!m.is_ignored("doc/sub/a.txt", false));
    }

    #[test]
    fn bracket_negation_matches_frontend() {
        // 事项 H1：`[!a]` 取反与前端重写后的 `[^...]` 对齐。
        let m = matcher(&[("", "[!a]bc\n")]);
        assert!(m.is_ignored("xbc", false));
        assert!(!m.is_ignored("abc", false));
    }

    #[test]
    fn nested_star_plus_negation_reincludes() {
        // 事项 F2：子目录 `.gitignore` 的 `*` 不得把目录自身判为忽略，
        // 否则祖先短路直接 true，同文件的 `!` 永无加回机会（与前端镜像用例一致）。
        let m = matcher(&[("sub", "*\n!keep.log\n")]);
        assert!(m.is_ignored("sub/debug.log", false));
        assert!(!m.is_ignored("sub/keep.log", false));
    }

    #[test]
    fn star_before_slash_matches_single_level() {
        // 事项 F1：单 `*` 先尝试后 break，`*/x` 可匹配单层（与前端 `[^/]*` 一致）。
        let m = matcher(&[("", "*/x\n")]);
        assert!(m.is_ignored("a/x", false));
        assert!(!m.is_ignored("a/b/x", false));
    }
}

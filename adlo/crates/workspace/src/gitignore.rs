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

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;

/// 单个 `.gitignore` 文件（`base_dir` 为其所在目录相对工作区根的路径，根为 `""`）。
pub(crate) struct GitignoreRuleSet {
    pub(crate) base_dir: String,
    pub(crate) content: String,
}

#[derive(Clone)]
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

/// 单个 `.gitignore` 文件字节上限（64 KB）：防止恶意超大文件整读（事项 F3）。
pub(crate) const MAX_GITIGNORE_BYTES: u64 = 64 * 1024;
/// 活动链上最多同时生效的 `.gitignore` 文件数：防超深嵌套（根在前、深层在后）。
pub(crate) const MAX_ACTIVE_GITIGNORE_FILES: usize = 64;

#[derive(Clone)]
struct CompiledSet {
    base_dir: String,
    patterns: Vec<ParsedPattern>,
}

impl CompiledSet {
    fn compile(base_dir: &str, content: &str) -> Self {
        let base_dir = base_dir.replace('\\', "/");
        let base_dir = base_dir.trim_matches('/').to_string();
        let patterns = content.lines().filter_map(parse_line).collect();
        Self { base_dir, patterns }
    }
}

fn relative_to_base<'a>(path: &'a str, base_dir: &str) -> Option<&'a str> {
    if base_dir.is_empty() {
        return Some(path);
    }
    if path == base_dir {
        return Some("");
    }
    path.strip_prefix(base_dir).and_then(|rest| rest.strip_prefix('/'))
}

fn evaluate_sets(sets: &[CompiledSet], path: &str, is_dir: bool) -> bool {
    let mut ignored = false;
    for set in sets {
        let Some(rel) = relative_to_base(path, &set.base_dir) else {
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

fn is_ignored_by_sets(sets: &[CompiledSet], relative_path: &str, is_dir: bool) -> bool {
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
        if i + 1 < segments.len() && evaluate_sets(sets, &prefix, true) {
            return true;
        }
    }
    evaluate_sets(sets, path, is_dir)
}

/// 编译后的 `.gitignore` 链判定器（`is_ignored(相对路径, 是否目录)`）。
#[cfg(test)]
pub(crate) struct GitignoreMatcher {
    sets: Vec<CompiledSet>,
}

#[cfg(test)]
impl GitignoreMatcher {
    /// 编译给定规则链（根在前、深层在后由调用方排序）。
    pub(crate) fn new(rule_sets: &[GitignoreRuleSet]) -> Self {
        let sets =
            rule_sets.iter().map(|set| CompiledSet::compile(&set.base_dir, &set.content)).collect();
        Self { sets }
    }

    /// 路径是否被忽略。父目录被排除后其下文件不可再被加回：先逐层判定祖先目录。
    pub(crate) fn is_ignored(&self, relative_path: &str, is_dir: bool) -> bool {
        is_ignored_by_sets(&self.sets, relative_path, is_dir)
    }
}

/// 单趟遍历时随目录进入/离开维护的活动 `.gitignore` 规则栈。
#[derive(Default)]
pub(crate) struct IgnoreStack {
    sets: Vec<CompiledSet>,
}

impl IgnoreStack {
    /// 创建空栈（根目录进入前）。
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 活动 `.gitignore` 链是否已达 64 个上限。
    pub(crate) fn is_full(&self) -> bool {
        self.sets.len() >= MAX_ACTIVE_GITIGNORE_FILES
    }

    /// 压入当前目录的 `.gitignore`；超过活动链上限时拒绝并返回 `false`。
    pub(crate) fn push_rule_set(&mut self, rule_set: &GitignoreRuleSet) -> bool {
        if self.is_full() {
            return false;
        }
        self.sets.push(CompiledSet::compile(&rule_set.base_dir, &rule_set.content));
        true
    }

    /// 离开当前目录时弹出其 `.gitignore` 规则集。
    pub(crate) fn pop(&mut self) {
        self.sets.pop();
    }

    /// 用当前活动链判定路径是否被忽略。
    pub(crate) fn is_ignored(&self, relative_path: &str, is_dir: bool) -> bool {
        is_ignored_by_sets(&self.sets, relative_path, is_dir)
    }
}

/// 活动链超过上限的告警：病态仓库才触发，每进程只记一次。
pub(crate) fn warn_gitignore_chain_limit() {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        tracing::warn!(
            "gitignore: more than {MAX_ACTIVE_GITIGNORE_FILES} active .gitignore files, deeper rules dropped"
        );
    }
}

fn warn_oversized_gitignore_once(path: &Path) {
    static WARNED_OVERSIZED: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    if !WARNED_OVERSIZED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        tracing::warn!(
            path = %path.display(),
            "gitignore: oversized .gitignore (>{MAX_GITIGNORE_BYTES} bytes) skipped"
        );
    }
}

/// 读取指定目录下的 `.gitignore`（有界读取；缺失静默跳过）。
pub(crate) fn read_gitignore_rule_set(root: &Path, dir_relative: &str) -> Option<GitignoreRuleSet> {
    let dir = if dir_relative.is_empty() { root.to_path_buf() } else { root.join(dir_relative) };
    read_gitignore_file(&dir.join(".gitignore"), dir_relative)
}

/// 读取已定位的 `.gitignore` 文件；最多读 `MAX_GITIGNORE_BYTES + 1` 字节，
/// 不先 stat，超大/非 UTF-8 跳过并记 warn/debug。
pub(crate) fn read_gitignore_file(path: &Path, base_dir: &str) -> Option<GitignoreRuleSet> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::debug!(path = %path.display(), error = %error, "gitignore: unreadable file, skipped");
            return None;
        },
    };
    let mut bytes = Vec::new();
    if let Err(error) = file.take(MAX_GITIGNORE_BYTES + 1).read_to_end(&mut bytes) {
        tracing::debug!(path = %path.display(), error = %error, "gitignore: read failed, skipped");
        return None;
    }
    if bytes.len() as u64 > MAX_GITIGNORE_BYTES {
        warn_oversized_gitignore_once(path);
        return None;
    }
    let content = match String::from_utf8(bytes) {
        Ok(content) => content,
        Err(error) => {
            tracing::debug!(path = %path.display(), error = %error, "gitignore: non-UTF-8 file, skipped");
            return None;
        },
    };
    Some(GitignoreRuleSet { base_dir: base_dir.to_string(), content })
}

/// `search_in_files` 用：按显式路径的祖先目录按需读取 `.gitignore`，调用内缓存
/// （同一目录只读一次），不扫描整棵工作区。
#[derive(Default)]
pub(crate) struct GitignorePathResolver {
    cache: HashMap<String, Option<CompiledSet>>,
}

impl GitignorePathResolver {
    /// 新建空缓存（一次 `search_in_files` 调用内复用）。
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 按路径祖先目录加载并缓存 `.gitignore` 后判定忽略。
    pub(crate) fn is_ignored(&mut self, root: &Path, relative_path: &str, is_dir: bool) -> bool {
        let path = relative_path.replace('\\', "/");
        let path = path.trim_matches('/');
        if path.is_empty() || path == "." || path.starts_with("../") {
            return false;
        }
        let segments: Vec<&str> = path.split('/').collect();
        let mut dirs = vec![String::new()];
        let mut prefix = String::new();
        for segment in &segments[..segments.len().saturating_sub(1)] {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            dirs.push(prefix.clone());
        }
        let mut active_sets: Vec<CompiledSet> = Vec::new();
        for dir in &dirs {
            if active_sets.len() >= MAX_ACTIVE_GITIGNORE_FILES {
                warn_gitignore_chain_limit();
                break;
            }
            if !self.cache.contains_key(dir) {
                let compiled = read_gitignore_rule_set(root, dir)
                    .map(|set| CompiledSet::compile(&set.base_dir, &set.content));
                self.cache.insert(dir.clone(), compiled);
            }
            if let Some(Some(set)) = self.cache.get(dir) {
                active_sets.push(set.clone());
            }
        }
        is_ignored_by_sets(&active_sets, path, is_dir)
    }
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

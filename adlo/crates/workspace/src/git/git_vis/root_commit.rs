//! 根提交年份查询：Git 可视化时间范围的起点（桌面与浏览器预览同语义）。

use std::path::Path;

/// 解析 `%aI` 行列表：取最早的 4 位 ASCII 年份；空/畸形行忽略，全无有效行返回 `None`。
fn parse_root_commit_years(stdout: &str) -> Option<i32> {
    fn parse_year(line: &str) -> Option<i32> {
        let bytes = line.trim().as_bytes();
        let head = bytes.get(..4)?;
        if !head.iter().all(u8::is_ascii_digit) {
            return None;
        }
        head.iter()
            .fold(Some(0i32), |acc, byte| acc.map(|value| value * 10 + i32::from(byte - b'0')))
    }

    stdout.lines().filter_map(parse_year).min()
}

/// 取工作区 Git 仓库 HEAD 可达的根提交中最早的作者年份。
/// 多根取最早；无提交 / 非仓库 / git 不可用 / 超时 / 输出不可解析 → `None`。
/// 调用方：`adl-server` 的 `POST /workspace/git-vis/first-commit-year`。
pub async fn first_commit_year(root: &Path) -> Option<i32> {
    let raw = super::super::git_helpers::run_git_with_timeout(
        root,
        &["log", "--max-parents=0", "--format=%aI", "HEAD"],
    )
    .await?;
    parse_root_commit_years(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_root_commit_years_takes_earliest_of_multiple_roots() {
        assert_eq!(
            parse_root_commit_years(
                "2020-03-04T05:06:07+00:00\n2019-01-02T00:00:00+00:00\n2021-12-31T23:59:59Z"
            ),
            Some(2019)
        );
        assert_eq!(parse_root_commit_years("2020-03-04T05:06:07+00:00\n"), Some(2020));
    }

    #[test]
    fn parse_root_commit_years_handles_malformed_and_short_lines() {
        assert_eq!(parse_root_commit_years(""), None);
        assert_eq!(parse_root_commit_years("20"), None);
        assert_eq!(parse_root_commit_years("abcd-03-04T05:06:07+00:00"), None);
        assert_eq!(
            parse_root_commit_years("nonsense\n\u{e9}abc-01-01T00:00:00Z\n2020-03-04T05:06:07Z"),
            Some(2020)
        );
    }

    fn run_git(dir: &Path, args: &[&str], date: Option<&str>) {
        let mut command = crate::git::git_helpers::git_command(dir);
        command.args(args);
        if let Some(date) = date {
            command.env("GIT_AUTHOR_DATE", date).env("GIT_COMMITTER_DATE", date);
        }
        let output = command.output().expect("git should be available");
        assert!(
            output.status.success(),
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[tokio::test]
    async fn first_commit_year_returns_root_year_not_head_year() {
        let dir = std::env::temp_dir().join(format!("adl-root-year-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        run_git(&dir, &["init"], None);
        run_git(&dir, &["config", "user.email", "adl-tests@example.com"], None);
        run_git(&dir, &["config", "user.name", "ADL Tests"], None);
        std::fs::write(dir.join("a.txt"), "root\n").unwrap();
        run_git(&dir, &["add", "."], None);
        run_git(&dir, &["commit", "-m", "root"], Some("2020-03-04T05:06:07+00:00"));
        std::fs::write(dir.join("b.txt"), "head\n").unwrap();
        run_git(&dir, &["add", "."], None);
        run_git(&dir, &["commit", "-m", "head"], Some("2026-06-07T08:09:10+00:00"));

        assert_eq!(first_commit_year(&dir).await, Some(2020));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn first_commit_year_returns_none_for_empty_and_non_repo() {
        let empty =
            std::env::temp_dir().join(format!("adl-root-year-empty-{}", uuid::Uuid::new_v4()));
        let plain =
            std::env::temp_dir().join(format!("adl-root-year-plain-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(&plain).unwrap();
        run_git(&empty, &["init"], None);

        assert_eq!(first_commit_year(&empty).await, None);
        assert_eq!(first_commit_year(&plain).await, None);
        let _ = std::fs::remove_dir_all(&empty);
        let _ = std::fs::remove_dir_all(&plain);
    }
}

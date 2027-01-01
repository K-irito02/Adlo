//! 插件标识与插件目录内的相对路径。两者都是不可信输入，构造时即校验。

use std::fmt;

use crate::error::PluginError;

/// 反向域名形式的插件标识。安装、授权与后续存储命名空间都以它为准。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PluginId(String);

impl PluginId {
    /// 注册表主键与授权记账使用的字符串形式。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn parse(raw: &str) -> Result<Self, PluginError> {
        let invalid =
            |reason: &str| PluginError::InvalidInput(format!("插件标识 {raw:?} 不合法：{reason}"));
        if !(3..=96).contains(&raw.len()) {
            return Err(invalid("长度必须在 3–96 之间"));
        }
        if raw.starts_with('.') || raw.ends_with('.') || raw.contains("..") {
            return Err(invalid("不能以点开头或结尾，也不能出现连续点"));
        }
        if !raw.contains('.') {
            return Err(invalid("必须是反向域名形式（至少包含一个点）"));
        }
        if !raw
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
        {
            return Err(invalid("只允许小写字母、数字、点与短横线"));
        }
        Ok(Self(raw.to_string()))
    }
}

impl fmt::Display for PluginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 插件目录内的相对路径。拒绝绝对路径、盘符、反斜杠与 `..`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeRelPath(String);

impl SafeRelPath {
    /// 相对插件目录的路径文本，供宿主拼接资源 URL。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn parse(field: &str, raw: &str) -> Result<Self, PluginError> {
        let invalid = |reason: &str| {
            PluginError::InvalidInput(format!("清单字段 {field} 的路径 {raw:?} 不合法：{reason}"))
        };
        if raw.is_empty() {
            return Err(invalid("不能为空"));
        }
        if raw.len() > 256 {
            return Err(invalid("长度超过 256"));
        }
        if raw.contains('\\') {
            return Err(invalid("必须使用正斜杠分隔"));
        }
        if raw.contains('\0') {
            return Err(invalid("包含空字节"));
        }
        if raw.starts_with('/') {
            return Err(invalid("不能是绝对路径"));
        }
        if raw.contains(':') {
            return Err(invalid("不能包含盘符或协议前缀"));
        }
        for segment in raw.split('/') {
            if segment.is_empty() {
                return Err(invalid("不能包含空路径段"));
            }
            if segment == "." || segment == ".." {
                return Err(invalid("不能包含 . 或 .. 路径段"));
            }
        }
        Ok(Self(raw.to_string()))
    }
}

impl fmt::Display for SafeRelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_reverse_domain_identifier() {
        let id = PluginId::parse("dev.example.page-highlight").unwrap();
        assert_eq!(id.as_str(), "dev.example.page-highlight");
    }

    #[test]
    fn rejects_identifier_without_dot() {
        let error = PluginId::parse("pagehighlight").unwrap_err();
        assert!(format!("{error}").contains("反向域名"), "{error}");
    }

    #[test]
    fn rejects_uppercase_identifier() {
        let error = PluginId::parse("Dev.Example").unwrap_err();
        assert!(format!("{error}").contains("小写字母"), "{error}");
    }

    #[test]
    fn rejects_escaping_relative_path() {
        let error = SafeRelPath::parse("entry.panel", "../outside.js").unwrap_err();
        assert!(format!("{error}").contains(".."), "{error}");
    }

    #[test]
    fn rejects_absolute_and_windows_paths() {
        assert!(SafeRelPath::parse("icon", "/abs/icon.png").is_err());
        assert!(SafeRelPath::parse("icon", "C:/icon.png").is_err());
        assert!(SafeRelPath::parse("icon", "assets\\icon.png").is_err());
    }

    #[test]
    fn accepts_nested_relative_path() {
        let path = SafeRelPath::parse("icon", "assets/icons/app.png").unwrap();
        assert_eq!(path.as_str(), "assets/icons/app.png");
    }
}

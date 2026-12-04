//! 单测共用的插件夹具：临时数据根 + 一个或多个插件源目录。
//!
//! 只放「造目录、开登记表」这类脚手架，不放断言；`registry` 与 `storage` 的单测
//! 共用同一份实现，避免两处各写一套临时目录与清单模板。

use std::path::PathBuf;

use semver::Version;
use tempfile::TempDir;

use crate::PluginRegistry;

/// 各用例统一的安装时间，避免断言里散落时间字符串。
pub(crate) const INSTALLED_AT: &str = "2026-12-03T12:00:00Z";

pub(crate) struct Fixture {
    pub(crate) temp: TempDir,
    /// 单插件用例的源目录；多插件用例用 [`Fixture::dir`] 取。
    pub(crate) source: PathBuf,
    pub(crate) db: PathBuf,
    pub(crate) plugins_dir: PathBuf,
}

impl Fixture {
    /// 夹具里某个插件源目录（按 [`fixture_multi`] 传入的名字）。
    pub(crate) fn dir(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }

    pub(crate) fn open(&self) -> PluginRegistry {
        PluginRegistry::open(&self.db, &self.plugins_dir, Version::parse("0.1.0").unwrap()).unwrap()
    }
}

/// 域对应的能力表：终端/应用域在 v1 只允许面板 UI，浏览器域额外给存储。
pub(crate) fn capabilities_for(domain: &str) -> &'static str {
    if domain == "browser" {
        r#"{ "id": "panel.ui" }, { "id": "plugin.storage", "quotaKb": 1024 }"#
    } else {
        r#"{ "id": "panel.ui" }"#
    }
}

/// 生成清单原文；`capabilities` 是能力数组的内层 JSON，`extra` 追加在清单末尾。
pub(crate) fn manifest_body(
    id: &str,
    version: &str,
    domain: &str,
    capabilities: &str,
    extra: &str,
) -> String {
    format!(
        r#"{{
          "spec": "adlo-plugin/0.1",
          "id": "{id}",
          "name": "演示插件",
          "version": "{version}",
          "domain": "{domain}",
          "entry": {{ "panel": "panel/index.html" }},
          "capabilities": [ {capabilities} ]{extra}
        }}"#
    )
}

/// 建一个数据根，并为每个 `(目录名, 清单原文)` 准备一个插件源目录。
pub(crate) fn fixture_multi(plugins: &[(&str, &str)]) -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    for (name, manifest) in plugins {
        let dir = temp.path().join(name);
        std::fs::create_dir_all(dir.join("panel")).unwrap();
        std::fs::write(dir.join("adlo-plugin.json"), manifest).unwrap();
        std::fs::write(dir.join("panel/index.html"), name).unwrap();
    }
    Fixture {
        source: temp.path().join("source"),
        db: temp.path().join("plugins.db"),
        plugins_dir: temp.path().join("plugins"),
        temp,
    }
}

/// 单插件夹具的便捷入口；入口页内容写成版本号，用例据此判断副本是否被替换。
pub(crate) fn fixture(
    id: &str,
    version: &str,
    domain: &str,
    capabilities: &str,
    extra: &str,
) -> Fixture {
    let fixture =
        fixture_multi(&[("source", &manifest_body(id, version, domain, capabilities, extra))]);
    std::fs::write(fixture.source.join("panel/index.html"), version).unwrap();
    fixture
}

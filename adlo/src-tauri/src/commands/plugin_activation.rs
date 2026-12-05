//! 插件在标签页上的运行时激活表。
//!
//! 纯内存、进程退出即清空：激活是一次性会话状态，不落库。判定只在宿主适配层做，
//! 内核（`adl-plugin`）仍只回答「这个插件对这个 URL 该不该注入」，不知道标签页。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn table() -> &'static Mutex<HashMap<(String, String), ()>> {
    static TABLE: OnceLock<Mutex<HashMap<(String, String), ()>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(plugin_id: &str, tab_id: &str) -> (String, String) {
    (plugin_id.to_string(), tab_id.to_string())
}

// 锁中毒时返回安全值（读为 false / 空表，写为无操作）：
// 激活表只是会话级缓存，不能让「这个插件是否激活」把整个进程 abort 掉。
fn warn_poisoned_lock() {
    tracing::warn!("插件激活表锁中毒，按安全值处理（不写入、不视为已激活）");
}

/// 该插件在当前标签页是否已激活；客户端注入闸门在每次注入前据此决定放行。
pub fn is_activated(plugin_id: &str, tab_id: &str) -> bool {
    let Ok(table) = table().lock() else {
        warn_poisoned_lock();
        return false;
    };
    table.contains_key(&key(plugin_id, tab_id))
}

/// 记录插件在标签页上的激活；客户端激活命令写入。
pub fn activate(plugin_id: &str, tab_id: &str) {
    let Ok(mut table) = table().lock() else {
        warn_poisoned_lock();
        return;
    };
    table.insert(key(plugin_id, tab_id), ());
}

/// 撤销插件在标签页上的激活；客户端取消激活命令调用。
pub fn deactivate(plugin_id: &str, tab_id: &str) {
    let Ok(mut table) = table().lock() else {
        warn_poisoned_lock();
        return;
    };
    table.remove(&key(plugin_id, tab_id));
}

/// 标签页关闭时清掉它的全部激活记录。
pub fn clear_tab(tab_id: &str) {
    let Ok(mut table) = table().lock() else {
        warn_poisoned_lock();
        return;
    };
    table.retain(|(_, tab), _| tab != tab_id);
}

/// 该标签页上已激活的插件 id，按字典序排序以保证调用方拿到稳定顺序。
pub fn active_plugins_for_tab(tab_id: &str) -> Vec<String> {
    let Ok(table) = table().lock() else {
        warn_poisoned_lock();
        return Vec::new();
    };
    let mut ids: Vec<String> =
        table.keys().filter(|(_, tab)| tab == tab_id).map(|(plugin, _)| plugin.clone()).collect();
    ids.sort();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试共享同一个全局表，用互不相同的 tab id 隔离用例。
    #[test]
    fn activation_is_scoped_to_one_tab() {
        activate("p.a", "tab-a");
        assert!(is_activated("p.a", "tab-a"));
        assert!(!is_activated("p.a", "tab-b"), "新标签页不得继承激活状态");
        clear_tab("tab-a");
    }

    #[test]
    fn clear_tab_removes_only_that_tab() {
        activate("p.a", "tab-x");
        activate("p.a", "tab-y");
        clear_tab("tab-x");
        assert!(!is_activated("p.a", "tab-x"));
        assert!(is_activated("p.a", "tab-y"));
        clear_tab("tab-y");
    }

    #[test]
    fn repeated_toggling_leaves_no_residue_for_the_key() {
        for _ in 0..20 {
            activate("p.b", "tab-z");
            deactivate("p.b", "tab-z");
        }
        assert!(!is_activated("p.b", "tab-z"), "反复开关不得留下残留激活记录");
        assert!(active_plugins_for_tab("tab-z").is_empty(), "反复开关不得泄漏条目");
    }
}

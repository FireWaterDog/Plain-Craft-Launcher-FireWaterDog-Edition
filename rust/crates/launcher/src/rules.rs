//! 版本 JSON 的 `rules` 判定：对应 VB `ModMinecraft.McJsonRuleCheck`。
//!
//! 与 rust-anything 录制版本不同，这里按真实的操作系统信息判定，而非录制时的退化行为。

use fancy_regex::Regex;
use serde_json::Value;

/// 用于判定 `os` 规则的运行环境信息。
#[derive(Clone, Debug)]
pub struct OsInfo {
    pub name: String,
    pub version: String,
    pub arch: String,
}

impl Default for OsInfo {
    fn default() -> Self {
        Self {
            name: "windows".into(),
            version: "Microsoft Windows NT 10.0.19045.0".into(),
            arch: "x64".into(),
        }
    }
}

/// 判断 `rules` 是否允许当前环境；`rules` 为 `null` 时返回 `true`。
pub fn check_rules(rules: Option<&Value>, os: &OsInfo) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    let Some(items) = rules.as_array() else {
        return false;
    };
    let mut required = false;
    for rule in items {
        let mut is_right = true;
        if let Some(os_rule) = rule.get("os") {
            if let Some(name) = os_rule.get("name").and_then(Value::as_str) {
                match name {
                    "unknown" => {}
                    "windows" => {
                        if let Some(pattern) = os_rule.get("version").and_then(Value::as_str) {
                            let matched = Regex::new(pattern)
                                .ok()
                                .and_then(|re| re.is_match(&os.version).ok())
                                .unwrap_or(false);
                            is_right &= matched;
                        }
                    }
                    _ => is_right = false,
                }
            }
            if let Some(arch) = os_rule.get("arch").and_then(Value::as_str) {
                is_right &= arch != "x86" && !arch.contains("arm");
            }
        }
        if let Some(features) = rule.get("features") {
            is_right &= features.get("is_demo_user").is_none();
            if let Some(map) = features.as_object() {
                if map.keys().any(|k| k.contains("quick_play")) {
                    is_right = false;
                }
            }
        }
        if rule.get("action").and_then(Value::as_str) == Some("allow") {
            if is_right {
                required = true;
            }
        } else if is_right {
            required = false;
        }
    }
    required
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn os() -> OsInfo {
        OsInfo {
            name: "windows".into(),
            version: "Microsoft Windows NT 10.0.19045.0".into(),
            arch: "x64".into(),
        }
    }
    fn check(v: Value) -> bool {
        check_rules(Some(&v), &os())
    }

    #[test]
    fn null_and_basic() {
        assert!(check_rules(None, &os()));
        assert!(check(json!([{"action": "allow"}])));
        assert!(!check(json!([{"action": "disallow"}])));
        assert!(check(
            json!([{"action": "allow"}, {"action": "disallow", "os": {"name": "linux"}}])
        ));
        assert!(!check(
            json!([{"action": "allow"}, {"action": "disallow", "os": {"name": "windows"}}])
        ));
    }

    #[test]
    fn os_rules() {
        assert!(check(
            json!([{"action": "allow", "os": {"name": "windows"}}])
        ));
        assert!(!check(
            json!([{"action": "allow", "os": {"name": "linux"}}])
        ));
        assert!(check(
            json!([{"action": "allow", "os": {"name": "unknown"}}])
        ));
        assert!(check(
            json!([{"action": "allow", "os": {"name": "windows", "version": "10\\."}}])
        ));
        assert!(!check(
            json!([{"action": "allow", "os": {"name": "windows", "version": "^11\\."}}])
        ));
        assert!(!check(json!([{"action": "allow", "os": {"arch": "x86"}}])));
        assert!(!check(
            json!([{"action": "allow", "os": {"arch": "arm64"}}])
        ));
        assert!(check(json!([{"action": "allow", "os": {"arch": "x64"}}])));
    }

    #[test]
    fn features() {
        assert!(!check(
            json!([{"action": "allow", "features": {"is_demo_user": false}}])
        ));
        assert!(!check(
            json!([{"action": "allow", "features": {"quick_play": true}}])
        ));
        assert!(!check(
            json!([{"action": "allow", "features": {"my_quick_play": false}}])
        ));
        assert!(check(
            json!([{"action": "allow", "features": {"has_custom_resolution": true}}])
        ));
    }
}

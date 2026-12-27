//! 启动参数组装：对应 VB `ModLaunch.McLaunchArguments*` 与 `DeduplicateJavaArguments`。
//!
//! 切分与 `Val` 直接复用已逐例校验的 `launchershim_rs::port`，规则判定复用 `rules`。

use serde_json::Value;

use crate::compat::{split_java_arguments, vb_val};
use crate::rules::{check_rules, OsInfo};

/// 对应 VB `Val(Args(i + 1).AfterFirst("-")) = 0`：取首个 `-` 之后部分的 VB `Val`。
fn val_after_first_dash(s: &str) -> f64 {
    let rest = match s.find('-') {
        Some(idx) => &s[idx + 1..],
        None => s,
    };
    vb_val(rest)
}

/// 对应 VB `DeduplicateJavaArguments(Args, IsJVMArgs)`。
pub fn deduplicate_java_arguments(args: &[String], is_jvm_args: bool) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let key = &args[i];
        let is_single = !key.starts_with('-')
            || (i + 1 >= args.len()
                || (args[i + 1].starts_with('-') && val_after_first_dash(&args[i + 1]) == 0.0));
        if is_single {
            i += 1;
            if !result.contains(key) {
                result.push(key.clone());
            }
        } else {
            let value = args[i + 1].clone();
            i += 2;
            let mut handled = false;
            if result.len() >= 2 {
                for j in 0..=result.len() - 2 {
                    if result[j] != *key {
                        continue;
                    }
                    if !is_jvm_args && key != "--tweakClass" {
                        result[j + 1] = value.clone();
                        handled = true;
                        break;
                    }
                    if result[j + 1] == value {
                        handled = true;
                        break;
                    }
                }
            }
            if !handled {
                result.push(key.clone());
                result.push(value);
            }
        }
    }
    result
}

/// 对应 VB `If(a.Contains(" ") AndAlso Not a.StartsWithF("""") ..., $"""{a.Replace("""", "\""")}""", a)`。
pub fn quote_if_needed(arg: &str) -> String {
    if arg.contains(' ') && !arg.starts_with('"') && !arg.ends_with('"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

/// 收集 `arguments.jvm` 或 `arguments.game` 中的参数（含 rules 判定与继承链）。
fn collect_argument_list(json: &Value, section: &str, os: &OsInfo, collect: &mut Vec<String>) {
    let Some(list) = json
        .pointer(&format!("/arguments/{section}"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for item in list {
        match item {
            Value::String(s) => collect.push(s.trim().to_string()),
            Value::Object(obj) => {
                if let Some(rules) = obj.get("rules") {
                    if !check_rules(Some(rules), os) {
                        continue;
                    }
                }
                let Some(value) = obj.get("value") else {
                    continue;
                };
                match value {
                    Value::String(s) => collect.push(s.trim().to_string()),
                    Value::Array(arr) => {
                        for v in arr {
                            if let Some(s) = v.as_str() {
                                collect.push(s.trim().to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// 沿 `inheritsFrom` 递归收集某一节参数（子在前、父在后，与 VB `GoTo NextInstance` 一致）。
fn collect_with_inherit(
    json: &Value,
    parents: &[Value],
    section: &str,
    os: &OsInfo,
    collect: &mut Vec<String>,
) {
    collect_argument_list(json, section, os, collect);
    let mut current = json;
    while let Some(inherit) = current.get("inheritsFrom").and_then(Value::as_str) {
        let Some(parent) = parents.iter().find(|p| {
            p.get("id").and_then(Value::as_str) == Some(inherit)
                || p.get("version").and_then(Value::as_str) == Some(inherit)
        }) else {
            break;
        };
        collect_argument_list(parent, section, os, collect);
        current = parent;
    }
}

/// 组装 JVM 参数（对应 `McLaunchArgumentsJVM` 的版本 JSON 部分）。
pub fn jvm_args(version_json: &Value, parents: &[Value], os: &OsInfo) -> Vec<String> {
    let has_new = version_json
        .pointer("/arguments/jvm")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    let mut args = Vec::new();
    if has_new {
        collect_with_inherit(version_json, parents, "jvm", os, &mut args);
        args.iter_mut().for_each(|a| *a = quote_if_needed(a));
    } else {
        args.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
        args.push("-Djava.library.path=${natives_directory}".into());
        args.push("-cp".into());
        args.push("${classpath}".into());
    }
    args
}

/// 组装游戏参数（对应 `McLaunchArgumentsGame` 的版本 JSON 部分）。
pub fn game_args(version_json: &Value, parents: &[Value], os: &OsInfo) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    if let Some(old) = version_json
        .get("minecraftArguments")
        .and_then(Value::as_str)
    {
        if !old.is_empty() {
            tokens.push(old.to_string());
            tokens.push(" --height ${resolution_height} --width ${resolution_width}".to_string());
        }
    }
    let has_new = version_json
        .pointer("/arguments/game")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    if has_new {
        let mut collected = Vec::new();
        collect_with_inherit(version_json, parents, "game", os, &mut collected);
        for a in collected {
            tokens.push(format!(" {}", quote_if_needed(&a)));
        }
    }
    let joined = tokens.concat();
    split_java_arguments(&joined)
}

/// 对应 `McLaunchArgumentMain` 的替换与特殊字符引号包裹，最终拼成命令行字符串。
pub fn apply_replacements_and_quote(
    args: Vec<String>,
    replacements: &[(String, String)],
) -> String {
    let mut line = String::new();
    for mut arg in args {
        for (key, value) in replacements {
            arg = arg.replace(key, value);
        }
        if arg.contains(['&', '|', '<', '>', '^', ' '])
            && !arg.starts_with('"')
            && !arg.ends_with('"')
        {
            arg = format!("\"{}\"", arg.replace('"', "\\\""));
        }
        line.push_str(&arg);
        line.push(' ');
    }
    line.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn split_and_quote() {
        assert_eq!(
            split_java_arguments("-Xmx2G -Dfoo=\"bar baz\" \"quoted arg\""),
            vec!["-Xmx2G", "-Dfoo=\"bar baz\"", "\"quoted arg\""]
        );
        assert_eq!(
            quote_if_needed("-Dos.name=Windows 10"),
            "\"-Dos.name=Windows 10\""
        );
        assert_eq!(quote_if_needed("-Xmx2G"), "-Xmx2G");
    }

    #[test]
    fn dedup_jvm_and_game() {
        let jvm = vec!["-Xmx2G", "-Xmx4G", "-Xmx4G", "-Dfoo=1", "-Dfoo=2"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        assert_eq!(
            deduplicate_java_arguments(&jvm, true),
            vec!["-Xmx2G", "-Xmx4G", "-Dfoo=1", "-Dfoo=2"]
        );
        let game = vec![
            "--width",
            "233",
            "--width",
            "854",
            "--tweakClass",
            "a",
            "--tweakClass",
            "b",
            "--uuid",
            "x",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
        assert_eq!(
            deduplicate_java_arguments(&game, false),
            vec![
                "--width",
                "854",
                "--tweakClass",
                "a",
                "--tweakClass",
                "b",
                "--uuid",
                "x"
            ]
        );
    }

    #[test]
    fn arguments_from_json() {
        let os = OsInfo::default();
        let json = json!({
            "arguments": {
                "jvm": ["-Xmx2G", {"rules": [{"action": "allow", "os": {"name": "linux"}}], "value": "-Dlinux=1"}, {"rules": [{"action": "allow", "os": {"name": "windows"}}], "value": ["-Dwin=1", "-Dwin=2"]}],
                "game": ["--username", "${auth_player_name}", {"rules": [{"action": "allow", "os": {"name": "unknown"}}], "value": "--demo"}]
            }
        });
        assert_eq!(
            jvm_args(&json, &[], &os),
            vec!["-Xmx2G", "-Dwin=1", "-Dwin=2"]
        );
        assert_eq!(
            game_args(&json, &[], &os),
            vec!["--username", "${auth_player_name}", "--demo"]
        );
    }

    #[test]
    fn legacy_arguments_and_replacements() {
        let os = OsInfo::default();
        let json = json!({"minecraftArguments": "--username ${auth_player_name} --version ${version_name}"});
        assert_eq!(
            game_args(&json, &[], &os),
            vec![
                "--username",
                "${auth_player_name}",
                "--version",
                "${version_name}",
                "--height",
                "${resolution_height}",
                "--width",
                "${resolution_width}"
            ]
        );
        let args = vec![
            "--username".into(),
            "${auth_player_name}".into(),
            "--path".into(),
            "${path}".into(),
        ];
        let repl = vec![
            ("${auth_player_name}".into(), "Steve".into()),
            ("${path}".into(), "C:\\PCL with space".into()),
        ];
        assert_eq!(
            apply_replacements_and_quote(args, &repl),
            "--username Steve --path \"C:\\PCL with space\""
        );
    }
}

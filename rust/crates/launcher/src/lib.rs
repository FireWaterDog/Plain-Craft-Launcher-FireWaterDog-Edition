//! `PCLFE-Next` 启动器核心：把 VB `ModLaunch.vb` 的启动参数组装流水线搬进纯 Rust。
//!
//! 承载的逻辑（对应 `ModLaunch.vb`）：
//! - [`rules::check_rules`] ← `ModMinecraft.McJsonRuleCheck`（版本 JSON 的 os/features/action 规则）
//! - [`arguments::split_java_arguments`] ← `ModLaunch.SplitJavaArguments`
//! - [`arguments::deduplicate_java_arguments`] ← `ModLaunch.DeduplicateJavaArguments`
//! - [`arguments::jvm_args`] / [`arguments::game_args`] ← `McLaunchArgumentsJVM` / `McLaunchArgumentsGame`
//! - [`arguments::apply_replacements_and_quote`] ← `McLaunchArgumentMain` + `McLaunchArgumentsReplace`
//! - [`assemble_command`] ← `McLaunchArgumentMain` 全流程
//!
//! 同时复用了已逐例校验的 `launchershim-rs` / `minecraft-rs` / `pclcs-shim-rs` 的 `port` 模块：
//! 离线 UUID、Maven 库坐标、版本比较与版本名解析。

pub mod arguments;
pub mod compat;
pub mod rules;

use serde_json::Value;

pub use arguments::{
    apply_replacements_and_quote, deduplicate_java_arguments, game_args, jvm_args,
};
pub use compat::split_java_arguments;
pub use rules::{check_rules, OsInfo};

/// 组装启动所需的全部环境变量与占位符替换值，对应 `McLaunchArgumentsReplace`。
#[derive(Clone, Debug)]
pub struct LaunchOptions {
    pub java_exe: String,
    pub main_class: Option<String>,
    pub classpath: String,
    pub natives_directory: String,
    pub library_directory: String,
    pub game_directory: String,
    pub assets_root: String,
    pub assets_index_name: String,
    pub version_name: String,
    pub launcher_version: String,
    pub player_name: String,
    pub uuid: String,
    pub access_token: String,
    pub resolution_width: i32,
    pub resolution_height: i32,
    pub extra_jvm_args: String,
    pub extra_game_args: String,
    pub fullscreen: bool,
    pub server_ip: Option<String>,
    pub user_type: String,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            java_exe: "java.exe".into(),
            main_class: None,
            classpath: String::new(),
            natives_directory: "natives".into(),
            library_directory: "libraries".into(),
            game_directory: ".minecraft".into(),
            assets_root: "assets".into(),
            assets_index_name: String::new(),
            version_name: "1.20.1".into(),
            launcher_version: "3.0.0.0".into(),
            player_name: "Steve".into(),
            uuid: String::new(),
            access_token: String::new(),
            resolution_width: 854,
            resolution_height: 480,
            extra_jvm_args: String::new(),
            extra_game_args: String::new(),
            fullscreen: false,
            server_ip: None,
            user_type: "msa".into(),
        }
    }
}

impl LaunchOptions {
    /// 生成 `${...}` 占位符替换表。
    pub fn replacements(&self) -> Vec<(String, String)> {
        vec![
            ("${classpath_separator}".into(), ";".into()),
            (
                "${natives_directory}".into(),
                self.natives_directory.clone(),
            ),
            (
                "${library_directory}".into(),
                self.library_directory.clone(),
            ),
            (
                "${libraries_directory}".into(),
                self.library_directory.clone(),
            ),
            ("${launcher_name}".into(), "PCL".into()),
            ("${launcher_version}".into(), self.launcher_version.clone()),
            ("${version_name}".into(), self.version_name.clone()),
            ("${game_directory}".into(), self.game_directory.clone()),
            ("${assets_root}".into(), self.assets_root.clone()),
            ("${user_properties}".into(), "{}".into()),
            ("${auth_player_name}".into(), self.player_name.clone()),
            ("${auth_uuid}".into(), self.uuid.clone()),
            ("${auth_access_token}".into(), self.access_token.clone()),
            ("${access_token}".into(), self.access_token.clone()),
            ("${auth_session}".into(), self.access_token.clone()),
            ("${user_type}".into(), self.user_type.clone()),
            (
                "${assets_index_name}".into(),
                self.assets_index_name.clone(),
            ),
            ("${classpath}".into(), self.classpath.clone()),
            (
                "${resolution_width}".into(),
                self.resolution_width.to_string(),
            ),
            (
                "${resolution_height}".into(),
                self.resolution_height.to_string(),
            ),
            ("${version_type}".into(), "\"release\"".into()),
        ]
    }
}

/// 组装完整启动命令行，返回 `java.exe <JVM参数> <mainClass> <游戏参数>`。
///
/// `version_json` 为版本 JSON 文本；`parents` 为可供 `inheritsFrom` 引用的父版本 JSON 文本列表。
pub fn assemble_command(
    version_json: &str,
    parents: &[&str],
    options: &LaunchOptions,
    os: &OsInfo,
) -> Result<String, String> {
    let json: Value = serde_json::from_str(version_json).map_err(|e| e.to_string())?;
    let parent_values: Vec<Value> = parents
        .iter()
        .map(|s| serde_json::from_str(s).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;

    let mut args = jvm_args(&json, &parent_values, os);
    if !options.extra_jvm_args.is_empty() {
        args.extend(split_java_arguments(&options.extra_jvm_args));
    }
    let mut args = deduplicate_java_arguments(&args, true);

    let main_class = options
        .main_class
        .clone()
        .or_else(|| {
            json.get("mainClass")
                .and_then(Value::as_str)
                .map(String::from)
        })
        .unwrap_or_else(|| "net.minecraft.client.main.Main".into());
    args.push(main_class);

    let mut game = game_args(&json, &parent_values, os);
    if !options.extra_game_args.is_empty() {
        game.extend(split_java_arguments(&options.extra_game_args));
    }
    if options.fullscreen {
        game.push("--fullscreen".into());
    }
    if let Some(server) = &options.server_ip {
        if !server.is_empty() {
            game.push("--quickPlayMultiplayer".into());
            game.push(server.clone());
        }
    }
    let game = deduplicate_java_arguments(&game, false);
    args.extend(game);

    let body = apply_replacements_and_quote(args, &options.replacements());
    Ok(format!("{} {}", options.java_exe, body))
}

/// 离线登录旧版 UUID（`ModLaunch.McLoginLegacyUuid`）。
pub fn legacy_uuid(name: &str) -> String {
    compat::legacy_uuid(name)
}

/// Maven 坐标拼支持库路径（`ModMinecraft.McLibGet`，`with_head=true`）。
pub fn lib_get(original: &str, with_head: bool, mc_folder: &str) -> Result<String, String> {
    compat::lib_get(original, with_head, mc_folder)
}

/// 版本名比较（`PCLCS.McUtils.CompareVersion`）。
pub fn compare_version(left: &str, right: &str) -> i64 {
    compat::compare_version(left, right) as i64
}

/// 版本号转换为三段式可比较版本（`PCLCS.McVersion.NameToVersion`）。
pub fn name_to_version(name: &str) -> String {
    compat::name_to_version(Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assemble_modern_version() {
        let json = r#"{
            "id": "1.20.1",
            "mainClass": "net.minecraft.client.main.Main",
            "assetIndex": {"id": "1.20"},
            "arguments": {
                "jvm": ["-Xmx2G", "-Djava.library.path=${natives_directory}", "-cp", "${classpath}"],
                "game": ["--username", "${auth_player_name}", "--version", "${version_name}", "--assetsDir", "${assets_root}", "--assetIndex", "${assets_index_name}"]
            }
        }"#;
        let mut opts = LaunchOptions {
            classpath: "C:\\mc\\libraries\\a.jar;C:\\mc\\versions\\1.20.1\\1.20.1.jar".into(),
            assets_index_name: "1.20".into(),
            ..Default::default()
        };
        opts.uuid = legacy_uuid("Steve");
        let cmd = assemble_command(json, &[], &opts, &OsInfo::default()).unwrap();
        assert!(cmd.starts_with("java.exe -Xmx2G"));
        assert!(cmd.contains("net.minecraft.client.main.Main"));
        assert!(cmd.contains("--username Steve"));
        assert!(cmd.contains("--assetIndex 1.20"));
        assert!(cmd.contains("-cp C:\\mc\\libraries\\a.jar;C:\\mc\\versions\\1.20.1\\1.20.1.jar"));
        assert_eq!(opts.uuid.len(), 32);
    }

    #[test]
    fn assemble_legacy_version() {
        let json = r#"{"id":"1.7.10","mainClass":"net.minecraft.client.main.Main","minecraftArguments":"--username ${auth_player_name} --version ${version_name}"}"#;
        let cmd =
            assemble_command(json, &[], &LaunchOptions::default(), &OsInfo::default()).unwrap();
        assert!(cmd.contains("-Djava.library.path=natives"));
        assert!(cmd.contains("--height 480 --width 854"));
        assert!(cmd.contains("--username Steve"));
    }

    #[test]
    fn inherited_and_rules() {
        let parent =
            r#"{"id":"1.20.1","arguments":{"jvm":["-Dparent=1"],"game":["--parentGame"]}}"#;
        let child = r#"{"id":"forge-1.20.1","inheritsFrom":"1.20.1","mainClass":"cpw.mods.modlauncher.Launcher","arguments":{"jvm":["-Dchild=1"],"game":["--childGame",{"rules":[{"action":"allow","os":{"name":"linux"}}],"value":"--linuxOnly"}]}}"#;
        let cmd = assemble_command(
            child,
            &[parent],
            &LaunchOptions::default(),
            &OsInfo::default(),
        )
        .unwrap();
        assert!(cmd.contains("-Dchild=1"));
        assert!(cmd.contains("-Dparent=1"));
        assert!(cmd.contains("--childGame"));
        assert!(cmd.contains("--parentGame"));
        assert!(!cmd.contains("--linuxOnly"));
        assert!(cmd.contains("cpw.mods.modlauncher.Launcher"));
    }

    #[test]
    fn version_helpers() {
        assert_eq!(compare_version("1.20.1", "1.20.2"), -1);
        assert_eq!(compare_version("1.20.1", "1.20.1"), 0);
        assert_eq!(name_to_version("1.20.1"), "20.0.1");
        assert_eq!(name_to_version("26.1"), "26.1.0");
        assert!(lib_get("com.mojang:authlib:1.5.21", true, "C:\\mc\\")
            .unwrap()
            .contains("com\\mojang\\authlib"));
    }
}

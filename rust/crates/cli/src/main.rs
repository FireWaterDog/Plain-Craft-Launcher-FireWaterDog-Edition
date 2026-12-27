//! PCLFE-Next Rust 命令行入口：把已移植到纯 Rust 的逻辑以独立 exe 暴露出来。
//!
//! 子命令：
//! - `validate <rule> <text> [参数...]`：调用 `validate` crate 的输入验证规则；
//! - `glass <宽> <高> <输出.ppm>`：调用 `glass` crate 生成液态玻璃背景并写为 PPM 图像；
//! - `launch <版本.json> [选项]`：调用 `launcher` 核心，从版本 JSON 组装 Minecraft 启动命令行；
//! - `selftest`：运行一组内置自检示例。

use std::env;
use std::fs;
use std::process::ExitCode;

use validate::{
    ValidateExcept, ValidateExceptSame, ValidateFileName, ValidateFolderName, ValidateFolderPath,
    ValidateHttp, ValidateInteger, ValidateLength, ValidateNullOrEmpty, ValidateNullOrWhiteSpace,
    ValidateNullable, ValidateRegex, ValidateRule, ValidateSame,
};

fn usage() {
    println!(
        "pcl-rs — PCLFE-Next Rust 可执行入口\n\
         \n\
         用法:\n\
           pcl-rs validate <rule> <text> [参数...]\n\
           pcl-rs glass <宽> <高> <输出.ppm>\n\
           pcl-rs launch <版本.json> [--parent <父版本.json> ...] [--player <名>] [--uuid <UUID>]\n\
                      [--java <java.exe>] [--classpath <CP>] [--game-dir <目录>]\n\
                      [--jvm <额外JVM参数>] [--game <额外游戏参数>] [--server <IP>]\n\
                      [--width <W>] [--height <H>] [--fullscreen] [--run]\n\
           pcl-rs selftest\n\
         \n\
         validate 规则:\n\
           nullable | nullorempty | nullorwhitespace | http\n\
           integer <min> <max> | length <min> <max>\n\
           except <子串1,子串2,...> [错误模板] | exceptsame <串1,串2,...> [忽略大小写]\n\
           same <目标> [忽略大小写] | regex <模式>\n\
           foldername [忽略列表] | filename [父文件夹] | folderpath [允许Minecraft字符检查]"
    );
}

/// 把规则三态结果格式化成可读文本。
fn show(label: &str, result: Option<String>) {
    match result {
        None => println!("{label}: <通过-中断>"),
        Some(msg) if msg.is_empty() => println!("{label}: <通过>"),
        Some(msg) => println!("{label}: {msg}"),
    }
}

fn run_validate(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("validate 需要至少 <rule> 与 <text> 两个参数".into());
    }
    let rule = args[0].as_str();
    let text = args[1].as_str();
    let rest = &args[2..];
    let input = if text == "<null>" { None } else { Some(text) };

    match rule {
        "nullable" => show(rule, ValidateNullable.validate(input)),
        "nullorempty" => show(rule, ValidateNullOrEmpty.validate(input)),
        "nullorwhitespace" => show(rule, ValidateNullOrWhiteSpace.validate(input)),
        "http" => show(rule, ValidateHttp.validate(input)),
        "integer" => {
            let min = rest
                .first()
                .ok_or("integer 需要 <min>")?
                .parse::<i64>()
                .map_err(|_| "min 不是整数")?;
            let max = rest
                .get(1)
                .ok_or("integer 需要 <max>")?
                .parse::<i64>()
                .map_err(|_| "max 不是整数")?;
            show(rule, ValidateInteger::new(min, max).validate(input));
        }
        "length" => {
            let min = rest
                .first()
                .ok_or("length 需要 <min>")?
                .parse::<i64>()
                .map_err(|_| "min 不是整数")?;
            let max = rest
                .get(1)
                .ok_or("length 需要 <max>")?
                .parse::<i64>()
                .map_err(|_| "max 不是整数")?;
            show(rule, ValidateLength::new(min, max).validate(input));
        }
        "except" => {
            let items: Vec<String> = rest
                .first()
                .map(|s| s.split(',').map(|x| x.to_string()).collect())
                .unwrap_or_default();
            let rule_obj = ValidateExcept::new(items);
            show(rule, rule_obj.validate(input));
        }
        "exceptsame" => {
            let items: Vec<String> = rest
                .first()
                .map(|s| s.split(',').map(|x| x.to_string()).collect())
                .unwrap_or_default();
            let ignore_case = rest
                .get(1)
                .map(|s| s == "true" || s == "1")
                .unwrap_or(false);
            let rule_obj = ValidateExceptSame::with_default_message(items, ignore_case);
            show(rule, rule_obj.validate(input));
        }
        "same" => {
            let required = rest.first().cloned();
            let ignore_case = rest
                .get(1)
                .map(|s| s == "true" || s == "1")
                .unwrap_or(false);
            show(
                rule,
                ValidateSame::with_default_message(required, ignore_case).validate(input),
            );
        }
        "regex" => {
            let pattern = rest.first().ok_or("regex 需要 <模式>")?;
            show(rule, ValidateRegex::new(pattern).validate(input));
        }
        "foldername" => {
            let ignore: Option<Vec<String>> = rest
                .first()
                .map(|s| s.split(',').map(|x| x.to_string()).collect());
            show(
                rule,
                ValidateFolderName::new(None, true, ignore).validate(input),
            );
        }
        "filename" => {
            let parent = rest.first().cloned();
            show(
                rule,
                ValidateFileName::new(None, true, true)
                    .with_parent_folder(parent)
                    .validate(input),
            );
        }
        "folderpath" => {
            let use_mc = rest
                .first()
                .map(|s| s != "false" && s != "0")
                .unwrap_or(true);
            show(rule, ValidateFolderPath::new(use_mc).validate(input));
        }
        other => return Err(format!("未知验证规则：{other}")),
    }
    Ok(())
}

/// 把 RGBA8 图像写为 PPM（P6，丢弃 alpha）。
fn write_ppm(path: &str, img: &glass::Image) -> std::io::Result<()> {
    let mut out = format!("P6\n{} {}\n255\n", img.width, img.height).into_bytes();
    for [r, g, b, _a] in img.data.as_chunks::<4>().0 {
        out.push(*r);
        out.push(*g);
        out.push(*b);
    }
    fs::write(path, out)
}

fn run_glass(args: &[String]) -> Result<(), String> {
    if args.len() < 3 {
        return Err("glass 需要 <宽> <高> <输出.ppm>".into());
    }
    let width = args[0].parse::<usize>().map_err(|_| "宽度不是整数")?;
    let height = args[1].parse::<usize>().map_err(|_| "高度不是整数")?;
    let img = glass::backdrop(width, height, 0.0, 210.0);
    write_ppm(&args[2], &img).map_err(|e| format!("写入 {} 失败：{e}", args[2]))?;
    println!("已生成 {}x{} 液态玻璃背景：{}", width, height, args[2]);
    Ok(())
}

fn run_selftest() {
    // 逐条展示规则判定
    let single = |name: &str, rule: &dyn ValidateRule, text: Option<&str>| {
        let outcome = match rule.validate(text) {
            None => "<通过-中断>".to_string(),
            Some(msg) if msg.is_empty() => "<通过>".to_string(),
            Some(msg) => msg,
        };
        println!("selftest {name} {text:?} => {outcome}");
    };
    single("nullorempty", &ValidateNullOrEmpty, Some(""));
    single("integer(0,100)", &ValidateInteger::new(0, 100), Some("123"));
    single("length(2,4)", &ValidateLength::new(2, 4), Some("😀"));
    single("http", &ValidateHttp, Some("https://a.com"));
    single("regex", &ValidateRegex::new(r"(?<=foo)\d+"), Some("foo123"));
    single(
        "foldername",
        &ValidateFolderName::new(None, true, None),
        Some("con"),
    );
    single(
        "folderpath",
        &ValidateFolderPath::new(true),
        Some("C:\\a\\b"),
    );

    // 展示调度器：规则链中首个非空错误立即返回
    let nullable: &dyn ValidateRule = &ValidateNullable;
    let null_empty: &dyn ValidateRule = &ValidateNullOrEmpty;
    let integer: &dyn ValidateRule = &ValidateInteger::new(0, 100);
    let rules: &[&dyn ValidateRule] = &[nullable, null_empty, integer];
    for text in [None, Some(""), Some("50"), Some("999")] {
        let result = validate::validate(text, rules);
        println!(
            "selftest chain {text:?} => {}",
            if result.is_empty() { "OK" } else { &result }
        );
    }
}

fn run_launch(args: &[String]) -> Result<(), String> {
    let version_path = args.first().ok_or("launch 需要 <版本.json>")?;
    let version_json = fs::read_to_string(version_path)
        .map_err(|e| format!("读取版本 JSON {} 失败：{e}", version_path))?;
    let mut parents: Vec<String> = Vec::new();
    let mut opts = launcher::LaunchOptions::default();
    let mut do_run = false;
    let mut i = 1usize;
    while i < args.len() {
        let key = args[i].as_str();
        let val = args.get(i + 1).map(|s| s.as_str());
        match key {
            "--parent" => {
                let p = val.ok_or("--parent 需要路径")?;
                parents.push(fs::read_to_string(p).map_err(|e| format!("读取 {p} 失败：{e}"))?);
                i += 2;
            }
            "--player" => {
                opts.player_name = val.ok_or("--player 需要值")?.into();
                i += 2;
            }
            "--uuid" => {
                opts.uuid = val.ok_or("--uuid 需要值")?.into();
                i += 2;
            }
            "--java" => {
                opts.java_exe = val.ok_or("--java 需要值")?.into();
                i += 2;
            }
            "--classpath" => {
                opts.classpath = val.ok_or("--classpath 需要值")?.into();
                i += 2;
            }
            "--game-dir" => {
                opts.game_directory = val.ok_or("--game-dir 需要值")?.into();
                i += 2;
            }
            "--natives" => {
                opts.natives_directory = val.ok_or("--natives 需要值")?.into();
                i += 2;
            }
            "--assets" => {
                opts.assets_root = val.ok_or("--assets 需要值")?.into();
                i += 2;
            }
            "--asset-index" => {
                opts.assets_index_name = val.ok_or("--asset-index 需要值")?.into();
                i += 2;
            }
            "--jvm" => {
                opts.extra_jvm_args = val.ok_or("--jvm 需要值")?.into();
                i += 2;
            }
            "--game" => {
                opts.extra_game_args = val.ok_or("--game 需要值")?.into();
                i += 2;
            }
            "--server" => {
                opts.server_ip = Some(val.ok_or("--server 需要值")?.into());
                i += 2;
            }
            "--width" => {
                opts.resolution_width = val
                    .ok_or("--width 需要值")?
                    .parse()
                    .map_err(|_| "width 不是整数")?;
                i += 2;
            }
            "--height" => {
                opts.resolution_height = val
                    .ok_or("--height 需要值")?
                    .parse()
                    .map_err(|_| "height 不是整数")?;
                i += 2;
            }
            "--fullscreen" => {
                opts.fullscreen = true;
                i += 1;
            }
            "--run" => {
                do_run = true;
                i += 1;
            }
            other => return Err(format!("未知 launch 选项：{other}")),
        }
    }
    if opts.uuid.is_empty() {
        opts.uuid = launcher::legacy_uuid(&opts.player_name);
    }
    let parent_refs: Vec<&str> = parents.iter().map(|s| s.as_str()).collect();
    let cmd = launcher::assemble_command(
        &version_json,
        &parent_refs,
        &opts,
        &launcher::OsInfo::default(),
    )?;
    println!("{cmd}");
    if do_run {
        // 用 shell 拆分命令行执行（Windows 下 cmd /C），保持与启动器参数加引号规则一致
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg(&cmd)
            .status()
            .map_err(|e| format!("启动进程失败：{e}"))?;
        println!("进程退出码：{status}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = match args.get(1).map(|s| s.as_str()) {
        Some("validate") => run_validate(&args[2..]),
        Some("glass") => run_glass(&args[2..]),
        Some("launch") => run_launch(&args[2..]),
        Some("selftest") => {
            run_selftest();
            Ok(())
        }
        Some("-h") | Some("--help") | None => {
            usage();
            Ok(())
        }
        Some(other) => Err(format!("未知子命令：{other}（用 --help 查看用法）")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("错误：{msg}");
            ExitCode::FAILURE
        }
    }
}

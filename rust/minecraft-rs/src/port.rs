//! The Rust port of `PCLCS/Minecraft/`.
//!
//! 由 `rust-anything bridge` 生成函数清单，本文件为手写移植实现。
//! 行为以录制用例（原始 C# 实现）为准：`rust-anything diff` / `gate` 校验。

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// 与 .NET 行为对齐的辅助函数
// ---------------------------------------------------------------------------

/// Unicode 十进制数字（Nd）范围表，用于模拟 .NET 正则里的 `\d`。
/// 由 Python `unicodedata` 的 Nd 分类生成。
const ND_RANGES: &[(u32, u32)] = &[
    (0x0030, 0x0039),
    (0x0660, 0x0669),
    (0x06f0, 0x06f9),
    (0x07c0, 0x07c9),
    (0x0966, 0x096f),
    (0x09e6, 0x09ef),
    (0x0a66, 0x0a6f),
    (0x0ae6, 0x0aef),
    (0x0b66, 0x0b6f),
    (0x0be6, 0x0bef),
    (0x0c66, 0x0c6f),
    (0x0ce6, 0x0cef),
    (0x0d66, 0x0d6f),
    (0x0de6, 0x0def),
    (0x0e50, 0x0e59),
    (0x0ed0, 0x0ed9),
    (0x0f20, 0x0f29),
    (0x1040, 0x1049),
    (0x1090, 0x1099),
    (0x17e0, 0x17e9),
    (0x1810, 0x1819),
    (0x1946, 0x194f),
    (0x19d0, 0x19d9),
    (0x1a80, 0x1a89),
    (0x1a90, 0x1a99),
    (0x1b50, 0x1b59),
    (0x1bb0, 0x1bb9),
    (0x1c40, 0x1c49),
    (0x1c50, 0x1c59),
    (0xa620, 0xa629),
    (0xa8d0, 0xa8d9),
    (0xa900, 0xa909),
    (0xa9d0, 0xa9d9),
    (0xa9f0, 0xa9f9),
    (0xaa50, 0xaa59),
    (0xabf0, 0xabf9),
    (0xff10, 0xff19),
    (0x104a0, 0x104a9),
    (0x10d30, 0x10d39),
    (0x11066, 0x1106f),
    (0x110f0, 0x110f9),
    (0x11136, 0x1113f),
    (0x111d0, 0x111d9),
    (0x112f0, 0x112f9),
    (0x11450, 0x11459),
    (0x114d0, 0x114d9),
    (0x11650, 0x11659),
    (0x116c0, 0x116c9),
    (0x11730, 0x11739),
    (0x118e0, 0x118e9),
    (0x11950, 0x11959),
    (0x11c50, 0x11c59),
    (0x11d50, 0x11d59),
    (0x11da0, 0x11da9),
    (0x11f50, 0x11f59),
    (0x16a60, 0x16a69),
    (0x16ac0, 0x16ac9),
    (0x16b50, 0x16b59),
    (0x1d7ce, 0x1d7ff),
    (0x1e140, 0x1e149),
    (0x1e2f0, 0x1e2f9),
    (0x1e4f0, 0x1e4f9),
    (0x1e950, 0x1e959),
    (0x1fbf0, 0x1fbf9),
];

/// .NET 正则中的 `\d`（Unicode Nd 数字）。
fn is_nd(c: char) -> bool {
    let cp = c as u32;
    ND_RANGES.iter().any(|&(lo, hi)| cp >= lo && cp <= hi)
}

/// .NET `string.Compare(a, b, StringComparison.Ordinal)`：
/// 按 UTF-16 码元逐个比较，返回首个不同码元之差；短的一侧缺失位视作 0
/// （例如 `Compare("ab", "a") == 'b' == 98`，与 .NET 10 实测一致）。
fn ordinal_compare(a: &str, b: &str) -> i32 {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    let min = a.len().min(b.len());
    for i in 0..min {
        if a[i] != b[i] {
            return a[i] as i32 - b[i] as i32;
        }
    }
    if a.len() == b.len() {
        return 0;
    }
    // .NET 的序数比较按 2 个 UTF-16 码元成对处理：
    // - 较短串长度为偶数时，返回长度差（如 "hell" vs "hello" → -1）；
    // - 较短串长度为奇数时，最后一个码元会与缺失位（按 0）比较（如 "ab" vs "a" → 98）。
    if min % 2 == 1 {
        let ca = *a.get(min).unwrap_or(&0) as i32;
        let cb = *b.get(min).unwrap_or(&0) as i32;
        return ca - cb;
    }
    a.len() as i32 - b.len() as i32
}

/// .NET `ToLowerInvariant` 的等价：逐字符简单小写。
/// 与 Rust `str::to_lowercase` 的区别：不做希腊词尾 σ 上下文转换；
/// 且 U+0130（İ）保持原样（.NET 10 实测 `"İstanbul".ToLowerInvariant()` 的 İ 不变）。
fn dotnet_lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == char::from_u32(0x0130).unwrap() {
            out.push(ch);
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

/// .NET `Regex.Matches(s, "[a-z]+|[0-9]+")`：按出现顺序取最大的 ASCII 小写字母段或 ASCII 数字段。
fn regex_search_alnum(s: &str) -> Vec<String> {
    #[derive(PartialEq, Clone, Copy)]
    enum Mode {
        None,
        Alpha,
        Digit,
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut mode = Mode::None;
    for ch in s.chars() {
        let m = if ch.is_ascii_lowercase() {
            Mode::Alpha
        } else if ch.is_ascii_digit() {
            Mode::Digit
        } else {
            Mode::None
        };
        if m == mode && m != Mode::None {
            cur.push(ch);
        } else {
            if mode != Mode::None {
                out.push(std::mem::take(&mut cur));
            }
            if m != Mode::None {
                cur.push(ch);
            }
            mode = m;
        }
    }
    if mode != Mode::None {
        out.push(cur);
    }
    out
}

/// `CompareVersion` 中把单个 token 转成用于比较的数字。
fn token_number(value: &str) -> i32 {
    match value {
        "rc" => -1,
        "pre" => -2,
        "snapshot" => -3,
        "experimental" => -4,
        _ => value.parse::<i32>().unwrap_or(0),
    }
}

// ---------------------------------------------------------------------------
// 导出函数（与 C# 原方法一一对应）
// ---------------------------------------------------------------------------

/// Port of `CompareVersion` (`PCLCS/Minecraft/MCUtils.cs:12`).
pub fn compare_version(left: String, right: String) -> Result<i64, String> {
    Ok(compare_version_impl(&left, &right) as i64)
}

fn compare_version_impl(left: &str, right: &str) -> i32 {
    if left == right {
        return 0;
    }
    if left == "未知版本" || right == "未知版本" {
        return if left == "未知版本" { 1 } else { -1 };
    }
    let left = dotnet_lower(left);
    let right = dotnet_lower(right);
    let left_parts = regex_search_alnum(&left.replace("快照", "snapshot").replace("预览版", "pre"));
    let right_parts =
        regex_search_alnum(&right.replace("快照", "snapshot").replace("预览版", "pre"));
    let mut i = 0usize;
    loop {
        if i >= left_parts.len() && i >= right_parts.len() {
            // 两边均缺失，按小写后的原始字符串序数比较
            return ordinal_compare(&left, &right);
        }
        let left_value: &str = left_parts.get(i).map(|s| s.as_str()).unwrap_or("0");
        let right_value: &str = right_parts.get(i).map(|s| s.as_str()).unwrap_or("0");
        if left_value == right_value {
            i += 1;
            continue;
        }
        let left_number = token_number(left_value);
        let right_number = token_number(right_value);
        if left_number == 0 && right_number == 0 {
            return ordinal_compare(left_value, right_value);
        }
        if left_number != right_number {
            return if left_number < right_number { -1 } else { 1 };
        }
        i += 1;
    }
}

/// Port of `CompareVersionGE` (`PCLCS/Minecraft/MCUtils.cs:45`).
pub fn compare_version_ge(left: String, right: String) -> Result<bool, String> {
    Ok(compare_version_impl(&left, &right) >= 0)
}

/// 从字符串开头取连续的 Nd 数字（对应 `^\d+`）；没有则返回 None。
fn leading_nd_digits(s: &str) -> Option<&str> {
    let mut end = 0usize;
    for (off, ch) in s.char_indices() {
        if is_nd(ch) {
            end = off + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 { None } else { Some(&s[..end]) }
}

/// Port of `IsStandardFormat` (`PCLCS/Minecraft/McVersion.cs:234`).
pub fn is_standard_format(version: Option<String>) -> Result<bool, String> {
    let version = match version {
        Some(v) => v,
        None => return Ok(false),
    };
    let chars: Vec<char> = version.chars().collect();
    // ^1\.\d
    if chars.len() >= 3 && chars[0] == '1' && chars[1] == '.' && is_nd(chars[2]) {
        return Ok(true);
    }
    // ^[2-9]\d\.\d+
    if chars.len() >= 4 && ('2'..='9').contains(&chars[0]) && is_nd(chars[1]) && chars[2] == '.' {
        let mut matched = String::new();
        matched.push(chars[0]);
        matched.push(chars[1]);
        matched.push(chars[2]);
        let mut count = 0usize;
        for ch in chars.iter().skip(3) {
            if is_nd(*ch) {
                matched.push(*ch);
                count += 1;
            } else {
                break;
            }
        }
        if count > 0
            && let Ok(value) = matched.parse::<f64>()
            && value >= 26.0
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// C# `McVersion.NameToVersion` 的移植（原方法留在 C# 侧，版本号三元组用元组表示）。
/// 返回 (Major, Minor, Build)。
fn name_to_version(name: Option<&str>) -> (i32, i32, i32) {
    let name = match name {
        Some(n) => n,
        None => return (9999, 0, 0),
    };
    let name = dotnet_lower(name)
        .replace("_unobfuscated", "")
        .replace(" unobfuscated", "");
    // 愚人节版本
    if name.starts_with("2.0") {
        return name_to_version(Some("1.5.1"));
    }
    if name == "15w14a" {
        return name_to_version(Some("1.8.3"));
    }
    if name.contains(".rv-pre") {
        return name_to_version(Some("1.9.2"));
    }
    if name.contains("shareware") {
        return name_to_version(Some("1.13.2"));
    }
    if name.starts_with("20w14") && name != "20w14a" {
        return name_to_version(Some("1.15.2"));
    }
    if name.contains("oneblockatatime") {
        return name_to_version(Some("1.18.2"));
    }
    if name.contains("23w13a") && name != "20w13a" {
        return name_to_version(Some("1.19.4"));
    }
    if name == "24w14potato" {
        return name_to_version(Some("1.20.4"));
    }
    if name == "25w14craftmine" {
        return name_to_version(Some("1.21.4"));
    }
    if name == "26w14a" {
        return name_to_version(Some("26.1.1"));
    }

    let segments: Vec<&str> = name.split([' ', '_', '-', '.']).collect();
    let parse_segment = |index: usize| -> i32 {
        if index >= segments.len() {
            return 0;
        }
        match leading_nd_digits(segments[index]) {
            Some(digits) => digits.parse::<i32>().unwrap_or(0),
            None => 0,
        }
    };
    if name.starts_with("1.") {
        (parse_segment(1), 0, parse_segment(2))
    } else if is_two_digit_dot_version(&name) {
        (parse_segment(0), parse_segment(1), parse_segment(2))
    } else {
        (9999, 0, 0)
    }
}

/// `^[2-9][0-9]\.`：注意这里是 ASCII 的 `[0-9]`，不是 `\d`。
fn is_two_digit_dot_version(name: &str) -> bool {
    let chars: Vec<char> = name.chars().collect();
    chars.len() >= 4
        && ('2'..='9').contains(&chars[0])
        && chars[1].is_ascii_digit()
        && chars[2] == '.'
}

/// Port of `VersionToDrop` (`PCLCS/Minecraft/McVersion.cs:244`).
pub fn version_to_drop(vanilla_name: Option<String>) -> Result<i64, String> {
    let name = match vanilla_name {
        Some(n) => n,
        None => return Ok(209),
    };
    let (major, minor, _) = name_to_version(Some(&name));
    let drop = if major >= 1000 {
        209
    } else {
        major * 10 + minor
    };
    Ok(drop as i64)
}

/// Port of `DropToVersion` (`PCLCS/Minecraft/McVersion.cs:253`).
pub fn drop_to_version(drop: i64) -> Result<String, String> {
    let drop = drop as i32;
    if drop >= 250 {
        return Ok(format!("{}.{}", drop / 10, drop % 10));
    }
    if drop != 209 {
        return Ok(format!("1.{}", drop / 10));
    }
    // 原实现此处会调用 Logger.Warn；移植版不写入启动器日志（不影响返回值）
    Ok("1.20".to_string())
}

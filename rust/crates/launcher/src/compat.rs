//! 启动器核心所需的纯函数，语义与 rust-anything 逐例校验过的 `port.rs` 一致。
//!
//! 自包含实现，避免依赖带独立 `[workspace]` 声明的 rust-anything 生成 crate。

/// VB `Conversion.Val` 的十进制数值部分（Java 参数里只用到数值判断）。
/// 跳过前导空白，解析可选符号 + 数字（含小数点与指数），失败返回 0。
pub fn vb_val(text: &str) -> f64 {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() && matches!(chars[i], '\t' | '\n' | '\r' | ' ' | '\u{3000}') {
        i += 1;
    }
    if i >= chars.len() {
        return 0.0;
    }
    let mut sign = 1.0;
    if chars[i] == '+' || chars[i] == '-' {
        if chars[i] == '-' {
            sign = -1.0;
        }
        i += 1;
    }
    let mut value = 0.0;
    let mut digits = 0;
    while i < chars.len() && chars[i].is_ascii_digit() {
        value = value * 10.0 + (chars[i] as u8 - b'0') as f64;
        digits += 1;
        i += 1;
    }
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        let mut scale = 0.1;
        while i < chars.len() && chars[i].is_ascii_digit() {
            value += (chars[i] as u8 - b'0') as f64 * scale;
            scale *= 0.1;
            digits += 1;
            i += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
        let mut j = i + 1;
        let mut esign = 1i32;
        if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
            if chars[j] == '-' {
                esign = -1;
            }
            j += 1;
        }
        let mut exp = 0i32;
        let mut edigits = 0;
        while j < chars.len() && chars[j].is_ascii_digit() {
            exp = exp
                .saturating_mul(10)
                .saturating_add((chars[j] as u8 - b'0') as i32);
            edigits += 1;
            j += 1;
        }
        if edigits > 0 {
            value *= 10f64.powi(esign * exp);
        }
    }
    sign * value
}

/// VB `SplitJavaArguments`：合并换行、按 ASCII 空格切分、识别 `\"` 转义。
pub fn split_java_arguments(arg: &str) -> Vec<String> {
    // ReplaceLineEndings(newValue: " ", mergeMultiple: true)
    let ends = ['\n', '\r', '\u{000C}', '\u{0085}', '\u{2028}', '\u{2029}'];
    let chars: Vec<char> = arg.chars().collect();
    let mut normalized = String::with_capacity(arg.len());
    let mut i = 0;
    while i < chars.len() {
        if ends.contains(&chars[i]) {
            while i < chars.len() && ends.contains(&chars[i]) {
                i += 1;
            }
            normalized.push(' ');
        } else {
            normalized.push(chars[i]);
            i += 1;
        }
    }
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut result = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && chars[i + 1] == '"' {
            current.push('\\');
            current.push('"');
            i += 1;
        } else if c == '"' {
            in_quotes = !in_quotes;
            current.push(c);
        } else if c == ' ' && !in_quotes {
            if !current.is_empty() {
                result.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
        i += 1;
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn ensure_length_zero_pad(value: u64, len: usize) -> String {
    let mut s = format!("{:x}", value);
    while s.len() < len {
        s.insert(0, '0');
    }
    s
}

/// VB `ModLaunch.McLoginLegacyUuid`：离线 UUID。
pub fn legacy_uuid(name: &str) -> String {
    let units: Vec<u16> = name.encode_utf16().collect();
    let length_hex = ensure_length_zero_pad(units.len() as u64, 16);
    let mut hash: u64 = 5381;
    for unit in &units {
        hash = (hash << 5) ^ hash ^ (*unit as u64);
    }
    hash ^= 0xA98F_501B_C684_032F;
    let hash_hex = ensure_length_zero_pad(hash, 16);
    let full: Vec<char> = format!("{}{}", length_hex, hash_hex).chars().collect();
    let mut result = String::with_capacity(32);
    result.extend(&full[0..12]);
    result.push('3');
    result.extend(&full[13..16]);
    result.push('9');
    result.extend(&full[17..32]);
    result
}

/// VB `ModMinecraft.McLibGet`：Maven 坐标拼支持库路径（`with_head=true`）。
pub fn lib_get(original: &str, with_head: bool, mc_folder: &str) -> Result<String, String> {
    let parts: Vec<&str> = original.split(':').collect();
    if parts.len() < 3 {
        return Err(
            "System.IndexOutOfRangeException: Index was outside the bounds of the array.".into(),
        );
    }
    let mut result = String::new();
    if with_head {
        result.push_str(mc_folder);
        result.push_str("libraries\\");
    }
    result.push_str(&parts[0].replace('.', "\\"));
    result.push('\\');
    result.push_str(parts[1]);
    result.push('\\');
    result.push_str(parts[2]);
    result.push('\\');
    result.push_str(&parts[1..].join("-"));
    result.push_str(".jar");
    Ok(result)
}

fn dotnet_lower(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c == '\u{0130}' {
                c
            } else {
                c.to_lowercase().next().unwrap_or(c)
            }
        })
        .collect()
}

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
    let shorter = a.len().min(b.len());
    if shorter % 2 == 0 {
        a.len() as i32 - b.len() as i32
    } else {
        let full = a.len().max(b.len());
        let last = if a.len() < b.len() {
            0
        } else {
            a[shorter] as i32
        };
        let other = if a.len() < b.len() {
            b[shorter] as i32
        } else {
            0
        };
        last - other + (shorter as i32 - full as i32)
    }
}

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

fn token_number(value: &str) -> i32 {
    match value {
        "rc" => -1,
        "pre" => -2,
        "snapshot" => -3,
        "experimental" => -4,
        _ => value.parse::<i32>().unwrap_or(0),
    }
}

/// `PCLCS.McUtils.CompareVersion`。
pub fn compare_version(left: &str, right: &str) -> i32 {
    if left == right {
        return 0;
    }
    if left == "未知版本" || right == "未知版本" {
        return if left == "未知版本" { 1 } else { -1 };
    }
    let left = dotnet_lower(&left.replace("快照", "snapshot").replace("预览版", "pre"));
    let right = dotnet_lower(&right.replace("快照", "snapshot").replace("预览版", "pre"));
    let left_parts = regex_search_alnum(&left);
    let right_parts = regex_search_alnum(&right);
    let mut i = 0;
    loop {
        if i >= left_parts.len() && i >= right_parts.len() {
            return ordinal_compare(&left, &right);
        }
        let lv = left_parts.get(i).map(|s| s.as_str()).unwrap_or("0");
        let rv = right_parts.get(i).map(|s| s.as_str()).unwrap_or("0");
        if lv == rv {
            i += 1;
            continue;
        }
        let ln = token_number(lv);
        let rn = token_number(rv);
        if ln == 0 && rn == 0 {
            return ordinal_compare(lv, rv);
        }
        if ln != rn {
            return if ln < rn { -1 } else { 1 };
        }
        i += 1;
    }
}

fn is_nd(c: char) -> bool {
    let cp = c as u32;
    // 常见 Unicode Nd 数字段
    (0x0030..=0x0039).contains(&cp)
        || (0x0660..=0x0669).contains(&cp)
        || (0x06F0..=0x06F9).contains(&cp)
        || (0xFF10..=0xFF19).contains(&cp)
}

/// `PCLCS.McVersion.NameToVersion`：版本名转三段式可比较版本号。
pub fn name_to_version(name: Option<&str>) -> String {
    let Some(name) = name else {
        return "9999.0.0".into();
    };
    let s = name
        .to_lowercase()
        .replace("_unobfuscated", "")
        .replace(" unobfuscated", "");
    let mapped = if s.starts_with("2.0") {
        Some("1.5.1")
    } else if s == "15w14a" {
        Some("1.8.3")
    } else if s.contains(".rv-pre") {
        Some("1.9.2")
    } else if s.contains("shareware") {
        Some("1.13.2")
    } else if s.starts_with("20w14") && s != "20w14a" {
        Some("1.15.2")
    } else if s.contains("oneblockatatime") {
        Some("1.18.2")
    } else if s.contains("23w13a") && s != "20w13a" {
        Some("1.19.4")
    } else if s == "24w14potato" {
        Some("1.20.4")
    } else if s == "25w14craftmine" {
        Some("1.21.4")
    } else if s == "26w14a" {
        Some("26.1.1")
    } else {
        None
    };
    if let Some(m) = mapped {
        return name_to_version(Some(m));
    }
    let segments: Vec<&str> = s.split([' ', '_', '-', '.']).collect();
    let parse_segment = |index: usize| -> i32 {
        let Some(seg) = segments.get(index) else {
            return 0;
        };
        let mut end = 0;
        for (off, ch) in seg.char_indices() {
            if is_nd(ch) {
                end = off + ch.len_utf8();
            } else {
                break;
            }
        }
        if end == 0 {
            return 0;
        }
        seg[..end].parse::<i32>().unwrap_or(0)
    };
    let bytes = s.as_bytes();
    let two_digit = bytes.len() >= 3
        && (b'2'..=b'9').contains(&bytes[0])
        && bytes[1].is_ascii_digit()
        && bytes[2] == b'.';
    if s.starts_with("1.") {
        format!("{}.0.{}", parse_segment(1), parse_segment(2))
    } else if two_digit {
        format!(
            "{}.{}.{}",
            parse_segment(0),
            parse_segment(1),
            parse_segment(2)
        )
    } else {
        "9999.0.0".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn val() {
        assert_eq!(vb_val("50"), 50.0);
        assert_eq!(vb_val("Xmx4G"), 0.0);
        assert_eq!(vb_val("-50"), -50.0);
        assert_eq!(vb_val("  +3.5e2 "), 350.0);
        assert_eq!(vb_val(""), 0.0);
    }

    #[test]
    fn compare_and_version() {
        assert_eq!(compare_version("1.20.1", "1.20.2"), -1);
        assert_eq!(compare_version("1.20.1", "1.20.1"), 0);
        assert_eq!(compare_version("1.20.1", "1.20"), 1);
        assert_eq!(name_to_version(Some("1.20.1")), "20.0.1");
        assert_eq!(name_to_version(Some("26.1")), "26.1.0");
        assert_eq!(name_to_version(None), "9999.0.0");
        assert_eq!(name_to_version(Some("24w14potato")), "20.0.4");
    }
}

//! .NET / VB 语义辅助：大小写折叠、空白、整数解析、Windows 文件名规则与目录枚举。

/// .NET 不变区域性逐字符简单大写映射中保持原样的字符（对应 `char.ToUpperInvariant`）。
const DOTNET_UPPER_KEEP: &[u32] = &[
    0x0131, 0x019B, 0x0264, 0x0277, 0x027C, 0x1C8A, 0x2C5F, 0xA7C1, 0xA7C8, 0xA7CA, 0xA7CD, 0xA7CF,
    0xA7D1, 0xA7D3, 0xA7D5, 0xA7D7, 0xA7D9, 0xA7DB, 0xA7F6, 0xAB4B, 0xAB4C,
];

/// .NET 不变区域性逐字符简单小写映射中保持原样的 20 个 BMP 字符。
const DOTNET_LOWER_KEEP: &[u32] = &[
    0x1C89, 0x2C2F, 0xA7C0, 0xA7C7, 0xA7C9, 0xA7CB, 0xA7CC, 0xA7CE, 0xA7D0, 0xA7D2, 0xA7D4, 0xA7D6,
    0xA7D8, 0xA7DA, 0xA7DC, 0xA7DD, 0xA7E2, 0xA7F5, 0xAB6C, 0xAB6D,
];

/// `char.ToUpperInvariant` 的逐字符近似。
pub fn dotnet_upper_char(c: char) -> char {
    let cp = c as u32;
    let mapped = match cp {
        0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => cp + 8,
        0x1FB3 => 0x1FBC,
        0x1FC3 => 0x1FCC,
        0x1FF3 => 0x1FFC,
        _ if DOTNET_UPPER_KEEP.contains(&cp) => cp,
        _ => {
            let mut up = c.to_uppercase();
            let first = up.next().unwrap_or(c);
            if up.next().is_some() {
                cp
            } else {
                first as u32
            }
        }
    };
    char::from_u32(mapped).unwrap_or(c)
}

/// `char.ToLowerInvariant` 的逐字符近似（U+0130 不变）。
pub fn dotnet_lower_char(c: char) -> char {
    let cp = c as u32;
    if cp == 0x0130 || DOTNET_LOWER_KEEP.contains(&cp) {
        return c;
    }
    let mut lo = c.to_lowercase();
    let first = lo.next().unwrap_or(c);
    if lo.next().is_some() {
        c
    } else {
        first
    }
}

/// `String.ToLowerInvariant` 的近似。
pub fn dotnet_lower(s: &str) -> String {
    s.chars().map(dotnet_lower_char).collect()
}

/// `String.IndexOf(sub, StringComparison.OrdinalIgnoreCase) >= 0`。
pub fn ordinal_ignore_case_contains(value: &str, sub: &str) -> bool {
    let v: Vec<char> = value.chars().map(dotnet_upper_char).collect();
    let s: Vec<char> = sub.chars().map(dotnet_upper_char).collect();
    if s.is_empty() {
        return true;
    }
    if s.len() > v.len() {
        return false;
    }
    v.windows(s.len()).any(|w| w == s.as_slice())
}

/// .NET 10 `Char.IsWhiteSpace`（Unicode White_Space 属性）。
pub fn is_white_space(c: char) -> bool {
    c.is_whitespace()
}

/// `String.IsNullOrWhiteSpace`。
pub fn is_null_or_white_space(s: Option<&str>) -> bool {
    match s {
        None => true,
        Some(s) => s.chars().all(is_white_space),
    }
}

/// UTF-16 码元长度（对应 .NET `String.Length` 与 VB `Len(String)`）。
pub fn utf16_len(s: Option<&str>) -> usize {
    s.map(|s| s.encode_utf16().count()).unwrap_or(0)
}

/// `Integer.TryParse(value, out i)`（NumberStyles.Integer，不变区域性）。
pub fn int_try_parse(s: &str) -> Option<i64> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() && is_white_space(chars[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
        neg = chars[i] == '-';
        i += 1;
    }
    let start = i;
    let mut val: i64 = 0;
    while i < chars.len() && chars[i].is_ascii_digit() {
        val = val * 10 + (chars[i] as i64 - '0' as i64);
        if val > 2_147_483_648 {
            return None;
        }
        i += 1;
    }
    if i == start {
        return None;
    }
    while i < chars.len() && is_white_space(chars[i]) {
        i += 1;
    }
    if i != chars.len() {
        return None;
    }
    let val = if neg { -val } else { val };
    if !(-2_147_483_648..=2_147_483_647).contains(&val) {
        return None;
    }
    Some(val)
}

/// Windows `Path.GetInvalidFileNameChars()`（41 个字符）。
pub const INVALID_FILE_NAME_CHARS: &[char] = &[
    '"', '<', '>', '|', '\0', '\u{0001}', '\u{0002}', '\u{0003}', '\u{0004}', '\u{0005}',
    '\u{0006}', '\u{0007}', '\u{0008}', '\u{0009}', '\u{000A}', '\u{000B}', '\u{000C}', '\u{000D}',
    '\u{000E}', '\u{000F}', '\u{0010}', '\u{0011}', '\u{0012}', '\u{0013}', '\u{0014}', '\u{0015}',
    '\u{0016}', '\u{0017}', '\u{0018}', '\u{0019}', '\u{001A}', '\u{001B}', '\u{001C}', '\u{001D}',
    '\u{001E}', '\u{001F}', ':', '*', '?', '\\', '/',
];

/// Windows 保留设备名（25 个）。
pub const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "CLOCK$", "NUL", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
    "COM7", "COM8", "COM9", "LPT0", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
    "LPT9",
];

/// `PathUtils.RemoveSlashSuffix`：去掉末尾的 `\` 与 `/`。
pub fn remove_slash_suffix(path: &str) -> &str {
    path.trim_end_matches(['\\', '/'])
}

/// `PathUtils.GetLastPart`：取路径的最后一段（网络路径先去查询串与片段）。
pub fn get_last_part(path: &str) -> &str {
    let trimmed = if path.contains("://") {
        let no_frag = path.split('#').next().unwrap_or(path);
        let no_query = no_frag.split('?').next().unwrap_or(no_frag);
        remove_slash_suffix(no_query)
    } else {
        remove_slash_suffix(path)
    };
    trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed)
}

/// 枚举存在的逻辑盘（对应 `Environment.GetLogicalDrives().Where(DirectoryUtils.Exists)`），
/// 返回形如 `C:\` 的字符串。
pub fn logical_drives() -> Vec<String> {
    let mut drives = Vec::new();
    for c in 'A'..='Z' {
        let drive = format!("{}:\\", c);
        if std::path::Path::new(&drive).is_dir() {
            drives.push(drive);
        }
    }
    drives
}

/// `DirectoryUtils.EnumerateDirectories(folder)`：顶层子目录的完整路径。
pub fn enumerate_directories(folder: &str) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            out.push(entry.path().to_string_lossy().into_owned());
        }
    }
    Ok(out)
}

/// `DirectoryInfo.EnumerateFiles("*").Select(f => f.Name)`：顶层文件名。
pub fn enumerate_file_names(folder: &str) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            out.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(out)
}

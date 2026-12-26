//! The Rust port of `MeloongCore/Shared/Utils/PathUtils.cs`.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// .NET 字符串小写（ToLowerInvariant）
// ---------------------------------------------------------------------------

const DOTNET_LOWER_KEEP: &[u32] = &[
    0x1C89, 0x2C2F, 0xA7C0, 0xA7C7, 0xA7C9, 0xA7CB, 0xA7CC, 0xA7CE, 0xA7D0, 0xA7D2, 0xA7D4, 0xA7D6,
    0xA7D8, 0xA7DA, 0xA7DC, 0xA7DD, 0xA7E2, 0xA7F5, 0xAB6C, 0xAB6D,
];

fn dotnet_lower_char(c: char) -> char {
    let cp = c as u32;
    if cp == 0x0130 || DOTNET_LOWER_KEEP.contains(&cp) {
        return c;
    }
    let mut lo = c.to_lowercase();
    let first = lo.next().unwrap_or(c);
    if lo.next().is_some() { c } else { first }
}

fn dotnet_lower(s: &str) -> String {
    s.chars().map(dotnet_lower_char).collect()
}

// ---------------------------------------------------------------------------
// 纯路径字符串工具（Windows 分隔符：\ 与 /）
// ---------------------------------------------------------------------------

fn remove_slash_suffix_str(s: &str) -> &str {
    s.trim_end_matches(['\\', '/'])
}

fn before_first<'a>(s: &'a str, needle: &str) -> &'a str {
    match s.find(needle) {
        Some(pos) => &s[..pos],
        None => s,
    }
}

fn before_last<'a>(s: &'a str, needle: &str) -> &'a str {
    match s.rfind(needle) {
        Some(pos) => &s[..pos],
        None => s,
    }
}

fn after_last<'a>(s: &'a str, needle: &str) -> &'a str {
    match s.rfind(needle) {
        Some(pos) => &s[pos + needle.len()..],
        None => s,
    }
}

fn before_last_of_slashes(s: &str) -> &str {
    match (s.rfind('\\'), s.rfind('/')) {
        (Some(a), Some(b)) => &s[..a.max(b)],
        (Some(a), None) => &s[..a],
        (None, Some(b)) => &s[..b],
        (None, None) => s,
    }
}

fn after_last_of_slashes(s: &str) -> &str {
    match (s.rfind('\\'), s.rfind('/')) {
        (Some(a), Some(b)) => &s[a.max(b) + 1..],
        (Some(a), None) => &s[a + 1..],
        (None, Some(b)) => &s[b + 1..],
        (None, None) => s,
    }
}

/// Port of `AddSlashSuffix` (`MeloongCore/Shared/Utils/PathUtils.cs:9`).
pub fn add_slash_suffix(folder: String) -> Result<String, String> {
    let has_suffix = folder.ends_with('\\') || folder.ends_with('/');
    if has_suffix {
        Ok(folder)
    } else {
        Ok(format!("{folder}\\"))
    }
}

/// Port of `RemoveSlashSuffix` (`MeloongCore/Shared/Utils/PathUtils.cs:15`).
pub fn remove_slash_suffix(folder: String) -> Result<String, String> {
    Ok(remove_slash_suffix_str(&folder).to_string())
}

/// Port of `ToExtendedFormat` (`MeloongCore/Shared/Utils/PathUtils.cs:121`).
pub fn to_extended_format(path_name: String) -> Result<String, String> {
    if path_name.chars().all(|c| c.is_whitespace()) {
        return Ok(path_name);
    }
    if !path_name.contains(':') {
        return Ok(path_name);
    }
    if path_name.starts_with("\\\\?\\") {
        return Ok(path_name);
    }
    let replaced = path_name.replace('/', "\\");
    let trimmed = remove_slash_suffix_str(&replaced);
    if let Some(rest) = trimmed.strip_prefix("\\\\") {
        Ok(format!("\\\\?\\UNC\\{rest}"))
    } else {
        Ok(format!("\\\\?\\{trimmed}"))
    }
}

/// Port of `RemoveExtendedPrefix` (`MeloongCore/Shared/Utils/PathUtils.cs:136`).
pub fn remove_extended_prefix(path_name: String) -> Result<String, String> {
    if path_name.starts_with("\\\\?\\UNC\\") {
        return Ok(format!("\\\\{}", after_last(&path_name, "\\\\?\\UNC\\")));
    }
    if path_name.starts_with("\\\\?\\") {
        return Ok(after_last(&path_name, "\\\\?\\").to_string());
    }
    Ok(path_name)
}

fn remove_last_part_inner(path_name: &str) -> String {
    let trimmed_storage;
    let current: &str = if path_name.contains("://") {
        let no_frag = before_first(path_name, "#");
        let no_query = before_first(no_frag, "?");
        trimmed_storage = remove_slash_suffix_str(no_query).to_string();
        &trimmed_storage
    } else {
        path_name
    };
    let trimmed = remove_slash_suffix_str(current);
    before_last_of_slashes(trimmed).to_string()
}

/// Port of `RemoveLastPart` (`MeloongCore/Shared/Utils/PathUtils.cs:155`).
pub fn remove_last_part(path_name: String) -> Result<String, String> {
    Ok(remove_last_part_inner(&path_name))
}

fn get_last_part_inner(path_name: &str) -> String {
    let trimmed = if path_name.contains("://") {
        let no_frag = before_first(path_name, "#");
        let no_query = before_first(no_frag, "?");
        remove_slash_suffix_str(no_query).to_string()
    } else {
        remove_slash_suffix_str(path_name).to_string()
    };
    after_last_of_slashes(&trimmed).to_string()
}

/// Port of `GetLastPart` (`MeloongCore/Shared/Utils/PathUtils.cs:170`).
pub fn get_last_part(path_name: String) -> Result<String, String> {
    Ok(get_last_part_inner(&path_name))
}

/// Port of `GetFileNameWithoutExtension` (`MeloongCore/Shared/Utils/PathUtils.cs:187`).
pub fn get_file_name_without_extension(path_name: String) -> Result<String, String> {
    let name = get_last_part_inner(&path_name);
    Ok(before_last(&name, ".").to_string())
}

/// Port of `GetExtension` (`MeloongCore/Shared/Utils/PathUtils.cs:200`).
pub fn get_extension(path_name: String) -> Result<String, String> {
    let name = get_last_part_inner(&path_name);
    if name.contains('.') {
        Ok(dotnet_lower(after_last(&name, ".")))
    } else {
        Ok(String::new())
    }
}

/// Port of `ForApi` (`MeloongCore/Shared/Utils/PathUtils.cs:253`).
pub fn for_api(path_name: String) -> Result<String, String> {
    let mut path = to_extended_format(path_name)?;
    if path.ends_with(':') {
        path.push('\\');
    }
    if path.ends_with(":\\") {
        return Ok(path);
    }
    Ok(remove_slash_suffix_str(&path).to_string())
}

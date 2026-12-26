//! The Rust port of `MeloongCore/Shared/Extensions/StringExtensions.cs`.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// .NET 大小写与序数比较
// ---------------------------------------------------------------------------

const DOTNET_UPPER_KEEP: &[u32] = &[
    0x0131, 0x019B, 0x0264, 0x0277, 0x027C, 0x1C8A, 0x2C5F, 0xA7C1, 0xA7C8, 0xA7CA, 0xA7CD, 0xA7CF,
    0xA7D1, 0xA7D3, 0xA7D5, 0xA7D7, 0xA7D9, 0xA7DB, 0xA7F6, 0xAB4B, 0xAB4C,
];

const DOTNET_LOWER_KEEP: &[u32] = &[
    0x1C89, 0x2C2F, 0xA7C0, 0xA7C7, 0xA7C9, 0xA7CB, 0xA7CC, 0xA7CE, 0xA7D0, 0xA7D2, 0xA7D4, 0xA7D6,
    0xA7D8, 0xA7DA, 0xA7DC, 0xA7DD, 0xA7E2, 0xA7F5, 0xAB6C, 0xAB6D,
];

fn dotnet_upper_char(c: char) -> char {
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

fn dotnet_lower_char(c: char) -> char {
    let cp = c as u32;
    if cp == 0x0130 || DOTNET_LOWER_KEEP.contains(&cp) {
        return c;
    }
    let mut lo = c.to_lowercase();
    let first = lo.next().unwrap_or(c);
    if lo.next().is_some() { c } else { first }
}

/// .NET `StringComparison.OrdinalIgnoreCase` 的大小写映射：
/// 与 `ToUpperInvariant` 仅差 U+017F LATIN SMALL LETTER LONG S（保持原样，历史上不参与序数忽略大小写折叠）。
fn dotnet_ordinal_upper_char(c: char) -> char {
    if c == '\u{017F}' {
        c
    } else {
        dotnet_upper_char(c)
    }
}

/// 按 UTF-16 码元（成对代理视为一个标量）逐字符映射，长度保持不变。
fn map_units_with(units: &[u16], map: impl Fn(char) -> char) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut i = 0usize;
    while i < units.len() {
        let u = units[i];
        if (0xD800..=0xDBFF).contains(&u)
            && i + 1 < units.len()
            && (0xDC00..=0xDFFF).contains(&units[i + 1])
        {
            let cp = 0x10000u32 + (((u as u32 - 0xD800) << 10) | (units[i + 1] as u32 - 0xDC00));
            if let Some(c) = char::from_u32(cp) {
                let mapped = map(c);
                let mut buf = [0u16; 2];
                let encoded = mapped.encode_utf16(&mut buf);
                out.extend_from_slice(encoded);
                i += 2;
                continue;
            }
        }
        if (0xD800..=0xDFFF).contains(&u) {
            out.push(u);
        } else if let Some(c) = char::from_u32(u as u32) {
            let mapped = map(c);
            let mut buf = [0u16; 2];
            let encoded = mapped.encode_utf16(&mut buf);
            out.extend_from_slice(encoded);
        } else {
            out.push(u);
        }
        i += 1;
    }
    out
}

fn find_units(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(hay.len()));
    }
    if from > hay.len() || needle.len() > hay.len() - from {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn last_find_units(hay: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(hay.len());
    }
    if needle.len() > hay.len() {
        return None;
    }
    hay.windows(needle.len()).rposition(|w| w == needle)
}

fn index_of_f(units: &[u16], text: &[u16], ignore_case: bool, from: usize) -> Option<usize> {
    if ignore_case {
        let hay = map_units_with(units, dotnet_ordinal_upper_char);
        let needle = map_units_with(text, dotnet_ordinal_upper_char);
        find_units(&hay, &needle, from)
    } else {
        find_units(units, text, from)
    }
}

fn last_index_of_f(units: &[u16], text: &[u16], ignore_case: bool) -> Option<usize> {
    if ignore_case {
        let hay = map_units_with(units, dotnet_ordinal_upper_char);
        let needle = map_units_with(text, dotnet_ordinal_upper_char);
        last_find_units(&hay, &needle)
    } else {
        last_find_units(units, text)
    }
}

fn units_to_string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

// ---------------------------------------------------------------------------
// 导出函数
// ---------------------------------------------------------------------------

/// Port of `ContainsIgnoreCase` (`MeloongCore/Shared/Extensions/StringExtensions.cs:36`).
pub fn contains_ignore_case(value: String, sub_string: String) -> Result<bool, String> {
    let hay: Vec<u16> = value.encode_utf16().collect();
    let needle: Vec<u16> = sub_string.encode_utf16().collect();
    Ok(index_of_f(&hay, &needle, true, 0).is_some())
}

/// Port of `Lower` (`MeloongCore/Shared/Extensions/StringExtensions.cs:69`).
pub fn lower(str: String) -> Result<String, String> {
    let units: Vec<u16> = str.encode_utf16().collect();
    Ok(units_to_string(&map_units_with(&units, dotnet_lower_char)))
}

/// Port of `Upper` (`MeloongCore/Shared/Extensions/StringExtensions.cs:75`).
pub fn upper(str: String) -> Result<String, String> {
    let units: Vec<u16> = str.encode_utf16().collect();
    Ok(units_to_string(&map_units_with(&units, dotnet_upper_char)))
}

/// 把 .NET 换行序列（CRLF 视作一个）替换为 new_value；merge 时把连续换行合并为一个。
fn replace_line_endings_impl(input: &str, new_value: &str, merge: bool) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let is_newline = matches!(
            c,
            '\n' | '\r' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
        );
        if !is_newline {
            out.push(c);
            i += 1;
            continue;
        }
        if merge {
            out.push_str(new_value);
            while i < chars.len() {
                let d = chars[i];
                if d == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                    i += 2;
                } else if matches!(
                    d,
                    '\n' | '\r' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
                ) {
                    i += 1;
                } else {
                    break;
                }
            }
        } else {
            out.push_str(new_value);
            if c == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 2;
            } else {
                i += 1;
            }
        }
    }
    out
}

/// Port of `SplitLines` (`MeloongCore/Shared/Extensions/StringExtensions.cs:116`).
///
/// `skip_empty_lines` defaults to `false` in the source.
pub fn split_lines(input: String, skip_empty_lines: bool) -> Result<Vec<String>, String> {
    let replaced = replace_line_endings_impl(&input, "\n", false);
    let parts: Vec<String> = replaced.split('\n').map(str::to_string).collect();
    if skip_empty_lines {
        Ok(parts.into_iter().filter(|s| !s.is_empty()).collect())
    } else {
        Ok(parts)
    }
}

/// Port of `BeforeFirst` (`MeloongCore/Shared/Extensions/StringExtensions.cs:127`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn before_first(
    str: String,
    text: Option<String>,
    ignore_case: bool,
) -> Result<String, String> {
    let text = text.unwrap_or_default();
    if text.is_empty() {
        return Ok(str);
    }
    let units: Vec<u16> = str.encode_utf16().collect();
    let needle: Vec<u16> = text.encode_utf16().collect();
    match index_of_f(&units, &needle, ignore_case, 0) {
        Some(pos) => Ok(units_to_string(&units[..pos])),
        None => Ok(str),
    }
}

/// Port of `BeforeFirstOfAny` (`MeloongCore/Shared/Extensions/StringExtensions.cs:136`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn before_first_of_any(
    str: String,
    texts: Option<Vec<Option<String>>>,
    ignore_case: bool,
) -> Result<String, String> {
    let Some(texts) = texts else {
        return Ok(str);
    };
    let units: Vec<u16> = str.encode_utf16().collect();
    let mut pos: Option<usize> = None;
    for text in texts.into_iter().flatten() {
        if text.is_empty() {
            continue;
        }
        let needle: Vec<u16> = text.encode_utf16().collect();
        if let Some(p) = index_of_f(&units, &needle, ignore_case, 0)
            && pos.is_none_or(|old| old > p)
        {
            pos = Some(p);
        }
    }
    match pos {
        Some(p) => Ok(units_to_string(&units[..p])),
        None => Ok(str),
    }
}

/// Port of `BeforeLast` (`MeloongCore/Shared/Extensions/StringExtensions.cs:152`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn before_last(str: String, text: Option<String>, ignore_case: bool) -> Result<String, String> {
    let text = text.unwrap_or_default();
    if text.is_empty() {
        return Ok(str);
    }
    let units: Vec<u16> = str.encode_utf16().collect();
    let needle: Vec<u16> = text.encode_utf16().collect();
    match last_index_of_f(&units, &needle, ignore_case) {
        Some(pos) => Ok(units_to_string(&units[..pos])),
        None => Ok(str),
    }
}

/// Port of `BeforeLastOfAny` (`MeloongCore/Shared/Extensions/StringExtensions.cs:161`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn before_last_of_any(
    str: String,
    texts: Option<Vec<Option<String>>>,
    ignore_case: bool,
) -> Result<String, String> {
    let Some(texts) = texts else {
        return Ok(str);
    };
    let units: Vec<u16> = str.encode_utf16().collect();
    let mut pos: Option<usize> = None;
    for text in texts.into_iter().flatten() {
        if text.is_empty() {
            continue;
        }
        let needle: Vec<u16> = text.encode_utf16().collect();
        if let Some(p) = last_index_of_f(&units, &needle, ignore_case)
            && pos.is_none_or(|old| old < p)
        {
            pos = Some(p);
        }
    }
    match pos {
        Some(p) => Ok(units_to_string(&units[..p])),
        None => Ok(str),
    }
}

/// Port of `AfterFirst` (`MeloongCore/Shared/Extensions/StringExtensions.cs:177`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn after_first(str: String, text: Option<String>, ignore_case: bool) -> Result<String, String> {
    let text = text.unwrap_or_default();
    if text.is_empty() {
        return Ok(str);
    }
    let units: Vec<u16> = str.encode_utf16().collect();
    let needle: Vec<u16> = text.encode_utf16().collect();
    match index_of_f(&units, &needle, ignore_case, 0) {
        Some(pos) => Ok(units_to_string(&units[pos + needle.len()..])),
        None => Ok(str),
    }
}

/// Port of `AfterFirstOfAny` (`MeloongCore/Shared/Extensions/StringExtensions.cs:186`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn after_first_of_any(
    str: String,
    texts: Option<Vec<Option<String>>>,
    ignore_case: bool,
) -> Result<String, String> {
    let Some(texts) = texts else {
        return Ok(str);
    };
    let units: Vec<u16> = str.encode_utf16().collect();
    let mut pos: Option<usize> = None;
    let mut len = 0usize;
    for text in texts.into_iter().flatten() {
        if text.is_empty() {
            continue;
        }
        let needle: Vec<u16> = text.encode_utf16().collect();
        if let Some(p) = index_of_f(&units, &needle, ignore_case, 0)
            && pos.is_none_or(|old| old > p)
        {
            pos = Some(p);
            len = needle.len();
        }
    }
    match pos {
        Some(p) => Ok(units_to_string(&units[p + len..])),
        None => Ok(str),
    }
}

/// Port of `AfterLast` (`MeloongCore/Shared/Extensions/StringExtensions.cs:206`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn after_last(str: String, text: Option<String>, ignore_case: bool) -> Result<String, String> {
    let text = text.unwrap_or_default();
    if text.is_empty() {
        return Ok(str);
    }
    let units: Vec<u16> = str.encode_utf16().collect();
    let needle: Vec<u16> = text.encode_utf16().collect();
    match last_index_of_f(&units, &needle, ignore_case) {
        Some(pos) => Ok(units_to_string(&units[pos + needle.len()..])),
        None => Ok(str),
    }
}

/// Port of `AfterLastOfAny` (`MeloongCore/Shared/Extensions/StringExtensions.cs:215`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn after_last_of_any(
    str: String,
    texts: Option<Vec<Option<String>>>,
    ignore_case: bool,
) -> Result<String, String> {
    let Some(texts) = texts else {
        return Ok(str);
    };
    let units: Vec<u16> = str.encode_utf16().collect();
    let mut pos: Option<usize> = None;
    let mut len = 0usize;
    for text in texts.into_iter().flatten() {
        if text.is_empty() {
            continue;
        }
        let needle: Vec<u16> = text.encode_utf16().collect();
        if let Some(p) = last_index_of_f(&units, &needle, ignore_case)
            && pos.is_none_or(|old| old < p)
        {
            pos = Some(p);
            len = needle.len();
        }
    }
    match pos {
        Some(p) => Ok(units_to_string(&units[p + len..])),
        None => Ok(str),
    }
}

/// Port of `Between` (`MeloongCore/Shared/Extensions/StringExtensions.cs:236`).
///
/// `ignore_case` defaults to `false` in the source.
pub fn between(
    str: String,
    after: Option<String>,
    before: Option<String>,
    ignore_case: bool,
) -> Result<String, String> {
    let after = after.unwrap_or_default();
    let before = before.unwrap_or_default();
    let units: Vec<u16> = str.encode_utf16().collect();
    let start_pos = if after.is_empty() {
        0usize
    } else {
        let needle: Vec<u16> = after.encode_utf16().collect();
        match last_index_of_f(&units, &needle, ignore_case) {
            Some(p) => p + needle.len(),
            None => 0,
        }
    };
    let end_pos = if before.is_empty() {
        None
    } else {
        let needle: Vec<u16> = before.encode_utf16().collect();
        index_of_f(&units, &needle, ignore_case, start_pos)
    };
    if let Some(end) = end_pos {
        Ok(units_to_string(&units[start_pos..end]))
    } else if start_pos > 0 {
        Ok(units_to_string(&units[start_pos..]))
    } else {
        Ok(str)
    }
}

/// Port of `ReplaceLineEndings` (`MeloongCore/Shared/Extensions/StringExtensions.cs:269`).
///
/// `merge_multiple` defaults to `false` in the source.
pub fn replace_line_endings(
    input: String,
    new_value: String,
    merge_multiple: bool,
) -> Result<String, String> {
    Ok(replace_line_endings_impl(
        &input,
        &new_value,
        merge_multiple,
    ))
}

/// Port of `Capitalize` (`MeloongCore/Shared/Extensions/StringExtensions.cs:369`).
pub fn capitalize(word: String) -> Result<String, String> {
    if word.is_empty() {
        return Ok(word);
    }
    let units: Vec<u16> = word.encode_utf16().collect();
    let first = map_units_with(&units[..1], dotnet_upper_char);
    let rest = map_units_with(&units[1..], dotnet_lower_char);
    let mut out = first;
    out.extend_from_slice(&rest);
    Ok(units_to_string(&out))
}

/// Port of `IsAsciiOnly` (`MeloongCore/Shared/Extensions/StringExtensions.cs:386`).
pub fn is_ascii_only(input: String) -> Result<bool, String> {
    Ok(input.chars().all(|c| (c as u32) < 128))
}

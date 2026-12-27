//! The Rust port of `rust/vb-shim/LauncherShim.cs`（启动器 VB 主体的薄封装）.
//!
//! 其中 `Val` 依据 .NET 运行时 `Microsoft.VisualBasic.Conversion.Val` 与
//! `Conversions.HexOrOctValue` 的官方实现逐行移植；`MyColor` 按启动器
//! `Modules/Base/ModBase.vb` 的 VB 源码移植。

#![forbid(unsafe_code)]

use serde_json::Value;

// ---------------------------------------------------------------------------
// 通用小工具
// ---------------------------------------------------------------------------

/// 与 rust-anything C# 调度器的错误类约定：`<异常类型全名>: <消息>`。
fn err_overflow() -> String {
    "System.OverflowException: Arithmetic operation resulted in an overflow.".to_string()
}
fn err_type_mismatch() -> String {
    "System.InvalidCastException: Conversion from type 'Double' to type 'Short' is not valid."
        .to_string()
}
fn err_index() -> String {
    "System.IndexOutOfRangeException: Index was outside the bounds of the array.".to_string()
}
fn err_invalid() -> String {
    "System.FormatException: Input string was not in a correct format.".to_string()
}

/// VB `Val` / `Conversion.Val` 视为空白并跳过/忽略的字符。
fn is_val_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' ' | '\u{3000}')
}

/// VB `CShort(Double)`：四舍六入五成双后转 Short，非有限值或越界视为溢出错误。
fn cshort_from_f64(value: f64) -> Result<i16, String> {
    if !value.is_finite() {
        return Err(err_overflow());
    }
    let rounded = value.round_ties_even();
    if rounded < i16::MIN as f64 || rounded > i16::MAX as f64 {
        return Err(err_overflow());
    }
    Ok(rounded as i16)
}

/// VB `CInt(Double)`：四舍六入五成双后转 Integer，非有限值或越界视为溢出错误。
fn cint_from_f64(value: f64) -> Result<i32, String> {
    if !value.is_finite() {
        return Err(err_overflow());
    }
    let rounded = value.round_ties_even();
    if rounded < i32::MIN as f64 || rounded > i32::MAX as f64 {
        return Err(err_overflow());
    }
    Ok(rounded as i32)
}

// ---------------------------------------------------------------------------
// Val（PCL.ModBase.Val -> Conversion.Val）
// ---------------------------------------------------------------------------

/// VB `Conversion.Val` 的 `HexOrOctValue` 部分（`&H` / `&O` 前缀）。
/// 返回 `Err` 表示原始实现会抛异常（随后由 PCL 的 Try/Catch 变成 0）。
fn hex_or_oct(chars: &[char], mut i: usize) -> Result<f64, String> {
    let len = chars.len();
    if i >= len {
        return Err(err_index());
    }
    let mut ch = chars[i];
    i += 1;
    let mut digits: i32 = 0;
    let mut ivalue: i64 = 0;
    let mut digit_value: i32;

    if ch == 'H' || ch == 'h' {
        while i < len && digits < 17 {
            ch = chars[i];
            i += 1;
            if is_val_ws(ch) {
                continue;
            }
            match ch {
                '0' => {
                    if digits == 0 {
                        // 前导零不影响类型判定
                        continue;
                    }
                    digit_value = 0;
                }
                '1'..='9' => digit_value = ch as i32 - '0' as i32,
                'A'..='F' => digit_value = ch as i32 - ('A' as i32 - 10),
                'a'..='f' => digit_value = ch as i32 - ('a' as i32 - 10),
                _ => break,
            }
            // 与源码保持一致；作为有符号 Long，该条件实际恒为假
            if digits == 15 && ivalue > 0x07FF_FFFF_FFFF_FFFF {
                // 源码：(&H7FFFFFFFFFFFFFFL) * 16 Or &H8000000000000000L
                ivalue = ((ivalue & 0x07FF_FFFF_FFFF_FFFF) * 16) | i64::MIN;
            } else {
                ivalue = ivalue.checked_mul(16).ok_or_else(err_overflow)?;
            }
            ivalue = ivalue
                .checked_add(digit_value as i64)
                .ok_or_else(err_overflow)?;
            digits += 1;
        }

        if digits == 16 {
            i += 1;
            if i < len {
                ch = chars[i];
            }
        }

        if digits > 8 {
            // 保留 ivalue 不变
        } else if digits > 4 || ch == '&' {
            if ivalue > 0x7FFF_FFFF {
                ivalue = i32::MIN as i64 + (ivalue & 0x7FFF_FFFF);
            }
        } else if (digits > 2 || ch == '%') && ivalue > 0x7FFF {
            ivalue = i16::MIN as i64 + (ivalue & 0x7FFF);
        }

        if ch == '%' {
            ivalue = i16::try_from(ivalue).map_err(|_| err_overflow())? as i64;
        } else if ch == '&' {
            ivalue = i32::try_from(ivalue).map_err(|_| err_overflow())? as i64;
        }
        return Ok(ivalue as f64);
    }

    if ch == 'O' || ch == 'o' {
        while i < len && digits < 22 {
            ch = chars[i];
            i += 1;
            if is_val_ws(ch) {
                continue;
            }
            match ch {
                '0' => {
                    if digits == 0 {
                        continue;
                    }
                    digit_value = 0;
                }
                '1'..='7' => digit_value = ch as i32 - '0' as i32,
                _ => break,
            }
            // 源码：If ivalue >= &O100000000000000000000L（2^60）
            if ivalue >= (1i64 << 60) {
                ivalue = (ivalue & ((1i64 << 60) - 1)).wrapping_mul(8) | (1i64 << 60);
            } else {
                ivalue = ivalue.checked_mul(8).ok_or_else(err_overflow)?;
            }
            ivalue = ivalue
                .checked_add(digit_value as i64)
                .ok_or_else(err_overflow)?;
            digits += 1;
        }

        if digits == 22 {
            i += 1;
            if i < len {
                ch = chars[i];
            }
        }

        if ivalue > 0x1_0000_0000 {
            // 保留 ivalue 不变
        } else if ivalue > 0xFFFF || ch == '&' {
            if ivalue > 0x7FFF_FFFF {
                ivalue = i32::MIN as i64 + (ivalue & 0x7FFF_FFFF);
            }
        } else if (ivalue > 0xFF || ch == '%') && ivalue > 0x7FFF {
            ivalue = i16::MIN as i64 + (ivalue & 0x7FFF);
        }

        if ch == '%' {
            ivalue = i16::try_from(ivalue).map_err(|_| err_overflow())? as i64;
        } else if ch == '&' {
            ivalue = i32::try_from(ivalue).map_err(|_| err_overflow())? as i64;
        }
        return Ok(ivalue as f64);
    }

    Err(err_invalid())
}

/// VB `Conversion.Val(String)` 的十进制部分与整体流程（含前缀分派）。
fn vb_val_core(s: &str) -> Result<f64, String> {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let mut i = 0usize;

    // 跳过前导空白
    while i < len {
        let c = chars[i];
        if is_val_ws(c) {
            i += 1;
        } else {
            break;
        }
    }
    if i >= len {
        return Ok(0.0);
    }

    let mut ch = chars[i];
    if ch == '&' {
        return hex_or_oct(&chars, i + 1);
    }

    let mut value: f64 = 0.0;
    let mut afterdecimal = false;
    let mut aftere = false;
    let mut negative = false;
    let mut eval: f64 = 0.0;
    let mut digits: i32 = 0;
    let mut digits_after_decimal: i32 = 0;
    let mut digits_before_decimal: i32 = 0;

    // 符号
    if ch == '-' {
        negative = true;
        i += 1;
    } else if ch == '+' {
        i += 1;
    }

    // 小数点或 E 之前的数字
    while i < len {
        ch = chars[i];
        match ch {
            '\t' | '\n' | '\r' | ' ' | '\u{3000}' => {
                i += 1;
            }
            '0' => {
                if digits != 0 || afterdecimal {
                    value = value * 10.0 + ch as i32 as f64 - '0' as i32 as f64;
                    i += 1;
                    digits += 1;
                } else {
                    i += 1;
                }
            }
            '1'..='9' => {
                value = value * 10.0 + ch as i32 as f64 - '0' as i32 as f64;
                i += 1;
                digits += 1;
            }
            '.' => {
                i += 1;
                if !afterdecimal {
                    afterdecimal = true;
                    digits_before_decimal = digits;
                } else {
                    break;
                }
            }
            'e' | 'E' | 'd' | 'D' => {
                aftere = true;
                i += 1;
                break;
            }
            _ => break,
        }
    }

    if afterdecimal {
        digits_after_decimal = digits - digits_before_decimal;
    }

    if aftere {
        let mut afterplusminus = false;
        let mut enegative = false;
        while i < len {
            ch = chars[i];
            match ch {
                '\t' | '\n' | '\r' | ' ' | '\u{3000}' => {
                    i += 1;
                }
                '0'..='9' => {
                    eval = eval * 10.0 + ch as i32 as f64 - '0' as i32 as f64;
                    i += 1;
                }
                '+' => {
                    if !afterplusminus {
                        afterplusminus = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                '-' => {
                    if !afterplusminus {
                        afterplusminus = true;
                        enegative = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }

        if enegative {
            eval += digits_after_decimal as f64;
            value *= 10f64.powf(-eval);
        } else {
            eval -= digits_after_decimal as f64;
            value *= 10f64.powf(eval);
        }
    } else if afterdecimal && digits_after_decimal != 0 {
        value /= 10f64.powf(digits_after_decimal as f64);
    }

    if value.is_infinite() {
        return Err(err_overflow());
    }

    if negative {
        value = -value;
    }

    match ch {
        '%' => {
            if digits_after_decimal > 0 {
                return Err(err_type_mismatch());
            }
            value = cshort_from_f64(value)? as f64;
        }
        '&' => {
            if digits_after_decimal > 0 {
                return Err(err_type_mismatch());
            }
            value = cint_from_f64(value)? as f64;
        }
        '!' => {
            value = value as f32 as f64;
        }
        '@' => {
            // 原实现为 CDec(value)；在常见数量级下回读 Double 值不变
        }
        _ => {}
    }

    Ok(value)
}

/// Port of `Val` (`rust/vb-shim/LauncherShim.cs:13`).
///
/// 对应启动器 `ModBase.Val`：对 `"&"` 直接返回 0，其余交给 `Conversion.Val`，
/// 任何异常都被捕获并返回 0。
pub fn val(text: String) -> Result<f64, String> {
    if text == "&" {
        return Ok(0.0);
    }
    Ok(vb_val_core(&text).unwrap_or(0.0))
}

// ---------------------------------------------------------------------------
// MyColor（ModBase.MyColor）
// ---------------------------------------------------------------------------

/// Port of `ClampToByte` (`rust/vb-shim/LauncherShim.cs:16`).
pub fn clamp_to_byte(value: f64) -> Result<i64, String> {
    // VB: If d < 0 Then d = 0 : If d > 255 Then d = 255（clamp 对 NaN 同样返回 NaN）
    let d = value.clamp(0.0, 255.0);
    if !d.is_finite() {
        return Err(err_overflow());
    }
    // VB: Return Math.Round(d) 并隐式转为 Byte
    Ok(d.round_ties_even() as i64)
}

fn hue(v1: f64, v2: f64, mut vh: f64) -> f64 {
    if vh < 0.0 {
        vh += 1.0;
    }
    if vh > 1.0 {
        vh -= 1.0;
    }
    let hue_low = 0.16667;
    if vh < hue_low {
        return v1 + (v2 - v1) * 6.0 * vh;
    }
    if vh < 0.5 {
        return v2;
    }
    let hue_high = 0.66667;
    if vh < hue_high {
        return v1 + (v2 - v1) * (4.0 - vh * 6.0);
    }
    v1
}

fn from_hsl_inner(sh: f64, ss: f64, sl: f64) -> Vec<f64> {
    let a = 255.0;
    if ss == 0.0 {
        let r = sl * 2.55;
        return vec![a, r, r, r];
    }
    let h = sh / 360.0;
    let s0 = ss / 100.0;
    let l0 = sl / 100.0;
    let s = if l0 < 0.5 {
        s0 * l0 + l0
    } else {
        s0 * (1.0 - l0) + l0
    };
    let l = 2.0 * l0 - s;
    let r = 255.0 * hue(l, s, h + 1.0 / 3.0);
    let g = 255.0 * hue(l, s, h);
    let b = 255.0 * hue(l, s, h - 1.0 / 3.0);
    vec![a, r, g, b]
}

/// Port of `ColorFromHsl` (`rust/vb-shim/LauncherShim.cs:19`).
pub fn color_from_hsl(h: f64, s: f64, l: f64) -> Result<Vec<f64>, String> {
    Ok(from_hsl_inner(h, s, l))
}

/// Port of `ColorFromHsl2` (`rust/vb-shim/LauncherShim.cs:27`).
pub fn color_from_hsl2(h: f64, s: f64, l: f64) -> Result<Vec<f64>, String> {
    if s == 0.0 {
        let r = l * 2.55;
        return Ok(vec![255.0, r, r, r]);
    }
    // VB: sH = (sH + 3600000) Mod 360 —— 浮点 Mod 与 IEEE 取余一致
    let sh = (h + 3600000.0) % 360.0;

    const CENT: [f64; 14] = [
        0.1, -0.06, -0.3, -0.19, -0.15, -0.24, -0.32, -0.09, 0.18, 0.05, -0.12, -0.02, 0.1, -0.06,
    ];

    let center = sh / 30.0;
    let int_center_f = center.floor();
    // VB: Dim intCenter As Integer = Math.Floor(center) —— NaN/Inf/越界会溢出
    if !int_center_f.is_finite() || int_center_f < i32::MIN as f64 || int_center_f > i32::MAX as f64
    {
        return Err(err_overflow());
    }
    let int_center = int_center_f as i32;
    let idx0 = int_center;
    let idx1 = int_center + 1;
    if idx0 < 0 || idx0 as usize >= CENT.len() || idx1 < 0 || idx1 as usize >= CENT.len() {
        return Err(err_index());
    }

    let center2 = 50.0
        - ((1.0 - center + int_center as f64) * CENT[idx0 as usize]
            + (center - int_center as f64) * CENT[idx1 as usize])
            * s;
    let s_l = if l < center2 {
        l / center2
    } else {
        1.0 + (l - center2) / (100.0 - center2)
    } * 50.0;

    Ok(from_hsl_inner(sh, s, s_l))
}

// ---------------------------------------------------------------------------
// ModDownload.DlSourceModGet
// ---------------------------------------------------------------------------

/// Port of `DlSourceModGet` (`rust/vb-shim/LauncherShim.cs:35`).
pub fn dl_source_mod_get(original: String) -> Result<String, String> {
    let mut s = original;
    for (from, to) in [
        ("api.modrinth.com", "mod.mcimirror.top/modrinth"),
        ("staging-api.modrinth.com", "mod.mcimirror.top/modrinth"),
        ("cdn.modrinth.com", "mod.mcimirror.top"),
        ("api.curseforge.com", "mod.mcimirror.top/curseforge"),
        ("edge.forgecdn.net", "mod.mcimirror.top"),
        ("mediafilez.forgecdn.net", "mod.mcimirror.top"),
        ("media.forgecdn.net", "mod.mcimirror.top"),
    ] {
        s = s.replace(from, to);
    }
    Ok(s)
}

// ---------------------------------------------------------------------------
// MyColor.Hue / Lerp / Round（ModBase.MyColor）
// ---------------------------------------------------------------------------

/// .NET `Math.Round(Double, Int32)`（.NET 10 / v10.0.0 实现，四舍六入五成双）。
fn math_round_digits(value: f64, digits: i64) -> Result<f64, String> {
    if !(0..=15).contains(&digits) {
        return Err(
            "System.ArgumentOutOfRangeException: Rounding digits must be between 0 and 15, inclusive. (Parameter 'digits')"
                .to_string(),
        );
    }
    if value.abs() < 1e16 {
        const POW10: [f64; 16] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
        ];
        let power10 = POW10[digits as usize];
        return Ok((value * power10).round_ties_even() / power10);
    }
    Ok(value)
}

/// Port of `ColorHue` (`rust/vb-shim/LauncherShim.cs:44`).
pub fn color_hue(v1: f64, v2: f64, vh: f64) -> Result<f64, String> {
    Ok(hue(v1, v2, vh))
}

/// Port of `ColorLerp` (`rust/vb-shim/LauncherShim.cs:48`).
// 对应 C# 薄封装的 9 个参数（两色各 4 通道 + 百分比），保持与桥接签名一致。
#[allow(clippy::too_many_arguments)]
pub fn color_lerp(
    a_a: f64,
    a_r: f64,
    a_g: f64,
    a_b: f64,
    b_a: f64,
    b_r: f64,
    b_g: f64,
    b_b: f64,
    percent: f64,
) -> Result<Vec<f64>, String> {
    let lerp = |x: f64, y: f64| -> Result<f64, String> {
        math_round_digits(x * (1.0 - percent) + y * percent, 6)
    };
    Ok(vec![
        lerp(a_a, b_a)?,
        lerp(a_r, b_r)?,
        lerp(a_g, b_g)?,
        lerp(a_b, b_b)?,
    ])
}

/// Port of `ColorRound` (`rust/vb-shim/LauncherShim.cs:55`).
pub fn color_round(a: f64, r: f64, g: f64, b: f64, digits: i64) -> Result<Vec<f64>, String> {
    Ok(vec![
        math_round_digits(a, digits)?,
        math_round_digits(r, digits)?,
        math_round_digits(g, digits)?,
        math_round_digits(b, digits)?,
    ])
}

// ---------------------------------------------------------------------------
// ModBase.Search（多段文本加权搜索）
// ---------------------------------------------------------------------------

/// .NET 不变区域性逐字符简单大写映射（与 Rust `char::to_uppercase` 有差异的 48 个 BMP 字符）。
const DOTNET_UPPER_KEEP: &[u32] = &[
    0x0131, 0x019B, 0x0264, 0x0277, 0x027C, 0x1C8A, 0x2C5F, 0xA7C1, 0xA7C8, 0xA7CA, 0xA7CD, 0xA7CF,
    0xA7D1, 0xA7D3, 0xA7D5, 0xA7D7, 0xA7D9, 0xA7DB, 0xA7F6, 0xAB4B, 0xAB4C,
];

/// .NET 不变区域性逐字符简单小写映射中保持原样的 20 个 BMP 字符。
const DOTNET_LOWER_KEEP: &[u32] = &[
    0x1C89, 0x2C2F, 0xA7C0, 0xA7C7, 0xA7C9, 0xA7CB, 0xA7CC, 0xA7CE, 0xA7D0, 0xA7D2, 0xA7D4, 0xA7D6,
    0xA7D8, 0xA7DA, 0xA7DC, 0xA7DD, 0xA7E2, 0xA7F5, 0xAB6C, 0xAB6D,
];

/// .NET 不变区域性大小写映射中的单个字符（对应 `char.ToUpperInvariant`）。
fn dotnet_upper_char(c: char) -> char {
    let cp = c as u32;
    let mapped = match cp {
        // 带下加 ι 的希腊字符：.NET 给出预组合单字符，Rust 给出双字符展开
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

/// .NET 不变区域性小写映射中的单个字符（对应 `char.ToLowerInvariant`）。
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

/// .NET `IndexOf(sub, StringComparison.OrdinalIgnoreCase) >= 0`。
fn ordinal_ignore_case_contains(value: &str, sub: &str) -> bool {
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

/// VB `ModBase.SearchSimilarity`：按 UTF-16 码元计算匹配相似度。
fn search_similarity(source: &str, query: &str) -> f64 {
    if source.is_empty() || query.is_empty() {
        return 0.0;
    }
    let lower_source = dotnet_lower(source);
    let mut str_units: Vec<u16> = lower_source
        .encode_utf16()
        .filter(|&u| u != b' ' as u16)
        .collect();
    let lower_query = dotnet_lower(query);
    let query_units: Vec<u16> = lower_query
        .encode_utf16()
        .filter(|&u| u != b' ' as u16)
        .collect();
    let source_length = str_units.len();
    let query_length = query_units.len();
    if query_length == 0 {
        return 0.0;
    }

    let mut qp = 0usize;
    let mut len_sum = 0.0f64;
    while qp < query_length {
        let mut sp = 0usize;
        let mut len_max = 0usize;
        let mut sp_max = 0usize;
        let current_source_length = str_units.len();
        while sp < current_source_length {
            let mut len = 0usize;
            while qp + len < query_length
                && sp + len < current_source_length
                && str_units[sp + len] == query_units[qp + len]
            {
                len += 1;
            }
            if len > len_max {
                len_max = len;
                sp_max = sp;
            }
            sp += if len > 0 { len } else { 1 };
        }
        if len_max > 0 {
            str_units.drain(sp_max..sp_max + len_max);
            let mut inc_weight = 1.4f64.powf((3 + len_max) as f64) - 3.6;
            let distance = (qp as u64).abs_diff(sp_max as u64);
            let position_bonus = (3i64 - distance as i64).max(0) as f64;
            inc_weight *= 1.0 + 0.3 * position_bonus;
            len_sum += inc_weight;
        }
        qp += if len_max > 0 { len_max } else { 1 };
    }
    (len_sum / query_length as f64)
        * (3.0 / ((source_length + 15) as f64).sqrt())
        * if query_length <= 2 {
            (3 - query_length) as f64
        } else {
            1.0
        }
}

struct SearchSourceData {
    aliases: Vec<String>,
    weight: f64,
}

struct SearchInputEntry {
    item: Value,
    sources: Vec<SearchSourceData>,
}

struct SearchCandidate {
    item: Value,
    similarity: f64,
    absolute_right: bool,
}

fn json_num(value: &Value) -> Result<f64, String> {
    match value {
        Value::Number(n) => n
            .as_f64()
            .ok_or_else(|| "System.FormatException: number is out of range".to_string()),
        Value::Object(o) => match o.get("$num").and_then(Value::as_str) {
            // 调度器 $num 协议只有 NaN / -0 / 负无穷 / 正无穷 四种标记
            Some("NaN") => Ok(f64::NAN),
            Some("-0") => Ok(-0.0),
            Some(s) if s.starts_with('-') => Ok(f64::NEG_INFINITY),
            Some(_) => Ok(f64::INFINITY),
            _ => Err("System.FormatException: not a number".to_string()),
        },
        _ => Err("System.FormatException: not a number".to_string()),
    }
}

/// 与 rust-anything 调度器一致的特殊浮点编码（NaN/Infinity/-0 走 `$num`）。
fn out_num(x: f64) -> Value {
    if x.is_nan() {
        serde_json::json!({"$num": "NaN"})
    } else if x.is_infinite() {
        serde_json::json!({"$num": if x > 0.0 { "Infinity" } else { "-Infinity" }})
    } else if x == 0.0 && x.is_sign_negative() {
        serde_json::json!({"$num": "-0"})
    } else {
        serde_json::json!(x)
    }
}

/// Port of `SearchText` (`rust/vb-shim/LauncherShim.cs:82`).
pub fn search_text(
    entries: Option<Vec<Value>>,
    query: Option<String>,
    max_blur_count: i64,
    min_blur_similarity: f64,
) -> Result<Vec<Value>, String> {
    let query = query.unwrap_or_default();
    let entries = entries.unwrap_or_default();

    let mut parsed: Vec<SearchInputEntry> = Vec::with_capacity(entries.len());
    for entry in &entries {
        let item = entry.get("Item").cloned().unwrap_or(Value::Null);
        let mut sources = Vec::new();
        if let Some(list) = entry.get("Sources").and_then(Value::as_array) {
            for source in list {
                let aliases = source
                    .get("Aliases")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .map(|a| a.as_str().unwrap_or_default().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let weight = match source.get("Weight") {
                    Some(w) => json_num(w)?,
                    None => 0.0,
                };
                sources.push(SearchSourceData { aliases, weight });
            }
        }
        parsed.push(SearchInputEntry { item, sources });
    }

    if parsed.is_empty() {
        return Ok(Vec::new());
    }

    let query_parts: Vec<&str> = query.split(' ').filter(|s| !s.is_empty()).collect();

    let mut candidates: Vec<SearchCandidate> = Vec::new();
    for entry in parsed {
        let weighted = {
            let mut total_weight = 0.0f64;
            let mut sum = 0.0f64;
            for source in &entry.sources {
                if !source.aliases.is_empty() {
                    let max_similarity = source
                        .aliases
                        .iter()
                        .map(|a| search_similarity(a, &query))
                        .fold(f64::NEG_INFINITY, f64::max);
                    sum += max_similarity * source.weight;
                }
                total_weight += source.weight;
            }
            sum / total_weight
        };
        let absolute_right = query_parts.iter().all(|part| {
            entry.sources.iter().any(|source| {
                source.aliases.iter().any(|alias| {
                    let compact: String = alias.chars().filter(|&c| c != ' ').collect();
                    ordinal_ignore_case_contains(&compact, part)
                })
            })
        });
        if absolute_right || weighted >= min_blur_similarity {
            candidates.push(SearchCandidate {
                item: entry.item,
                similarity: weighted,
                absolute_right,
            });
        }
    }

    // 选择排序：返回第一个对象是否应排在前面（与 ModBase.SortByComparison 一致）
    let mut ordered: Vec<SearchCandidate> = Vec::with_capacity(candidates.len());
    while !candidates.is_empty() {
        let mut highest = 0usize;
        for i in 1..candidates.len() {
            let left = &candidates[i];
            let right = &candidates[highest];
            let before = if left.absolute_right != right.absolute_right {
                left.absolute_right
            } else {
                left.similarity > right.similarity
            };
            if before {
                highest = i;
            }
        }
        ordered.push(candidates.remove(highest));
    }

    let mut result = Vec::new();
    let mut blur_count = 0i64;
    for entry in ordered {
        if entry.absolute_right {
            result.push(serde_json::json!({
                "Item": entry.item,
                "Similarity": out_num(entry.similarity),
                "AbsoluteRight": entry.absolute_right,
            }));
        } else {
            if blur_count == max_blur_count {
                break;
            }
            result.push(serde_json::json!({
                "Item": entry.item,
                "Similarity": out_num(entry.similarity),
                "AbsoluteRight": entry.absolute_right,
            }));
            blur_count += 1;
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// ModAnimation.AniEase* 缓动函数
// ---------------------------------------------------------------------------

fn err_null_ref() -> String {
    "System.NullReferenceException: Object reference not set to an instance of an object."
        .to_string()
}

/// C# `MathUtils.Clamp<T>`（`value.CompareTo(min)`）：NaN 的 CompareTo 恒为 -1，会被夹到下界。
fn clamp01(t: f64) -> f64 {
    if t.is_nan() || t < 0.0 {
        0.0
    } else if t > 1.0 {
        1.0
    } else {
        t
    }
}

fn ease_in_fluent_value(t: f64, power: f64) -> f64 {
    clamp01(t).powf(power)
}

fn ease_out_fluent_value(t: f64, power: f64) -> f64 {
    1.0 - clamp01(1.0 - t).powf(power)
}

fn ease_back_power(power: i64) -> f64 {
    3.0 - (power as f64) * 0.5
}

fn ease_in_back_value(t: f64, back_power: f64) -> f64 {
    let tc = clamp01(t);
    tc.powf(back_power) * (1.5 * std::f64::consts::PI * (1.0 - tc)).cos()
}

fn ease_out_back_value(t: f64, back_power: f64) -> f64 {
    let tc = clamp01(t);
    1.0 - (1.0 - tc).powf(back_power) * (1.5 * std::f64::consts::PI * tc).cos()
}

fn ease_inout_value(
    t: f64,
    middle: f64,
    ease_in: impl Fn(f64) -> f64,
    ease_out: impl Fn(f64) -> f64,
) -> f64 {
    if t < middle {
        middle * ease_in(t / middle)
    } else {
        (1.0 - middle) * ease_out((t - middle) / (1.0 - middle)) + middle
    }
}

fn elastic_power(power: i64) -> Result<i32, String> {
    let p = i32::try_from(power).map_err(|_| err_overflow())?;
    p.checked_add(4).ok_or_else(err_overflow)
}

/// Port of `EaseLinear` (`rust/vb-shim/LauncherShim.cs:117`).
pub fn ease_linear(t: f64) -> Result<f64, String> {
    Ok(clamp01(t))
}

/// Port of `EaseInFluent` (`rust/vb-shim/LauncherShim.cs:121`).
pub fn ease_in_fluent(t: f64, power: i64) -> Result<f64, String> {
    Ok(ease_in_fluent_value(t, power as f64))
}

/// Port of `EaseOutFluent` (`rust/vb-shim/LauncherShim.cs:125`).
pub fn ease_out_fluent(t: f64, power: i64) -> Result<f64, String> {
    Ok(ease_out_fluent_value(t, power as f64))
}

/// Port of `EaseInoutFluent` (`rust/vb-shim/LauncherShim.cs:129`).
pub fn ease_inout_fluent(t: f64, power: i64, middle: f64) -> Result<f64, String> {
    let p = power as f64;
    Ok(ease_inout_value(
        t,
        middle,
        |x| ease_in_fluent_value(x, p),
        |x| ease_out_fluent_value(x, p),
    ))
}

/// Port of `EaseOutFluentWithInitial` (`rust/vb-shim/LauncherShim.cs:133`).
pub fn ease_out_fluent_with_initial(
    percent: f64,
    initial_pixel_per_second: f64,
    total_second: f64,
    total_distance: f64,
) -> Result<f64, String> {
    let v0_norm = initial_pixel_per_second * total_second / total_distance;
    let mut alpha = v0_norm - 1.0;
    if alpha < 0.0 {
        alpha = 0.0;
    }
    let p = clamp01(percent);
    if alpha == 0.0 {
        return Ok(p);
    }
    Ok((alpha + 1.0) * p / (1.0 + alpha * p))
}

/// Port of `EaseInBack` (`rust/vb-shim/LauncherShim.cs:139`).
pub fn ease_in_back(t: f64, power: i64) -> Result<f64, String> {
    Ok(ease_in_back_value(t, ease_back_power(power)))
}

/// Port of `EaseOutBack` (`rust/vb-shim/LauncherShim.cs:143`).
pub fn ease_out_back(t: f64, power: i64) -> Result<f64, String> {
    Ok(ease_out_back_value(t, ease_back_power(power)))
}

/// Port of `EaseInCar` (`rust/vb-shim/LauncherShim.cs:147`).
pub fn ease_in_car(t: f64, middle: f64, power: i64) -> Result<f64, String> {
    let back_power = ease_back_power(power);
    let p = power as f64;
    Ok(ease_inout_value(
        t,
        middle,
        |x| ease_in_back_value(x, back_power),
        |x| ease_out_fluent_value(x, p),
    ))
}

/// Port of `EaseOutCar` (`rust/vb-shim/LauncherShim.cs:151`).
pub fn ease_out_car(t: f64, middle: f64, power: i64) -> Result<f64, String> {
    let back_power = ease_back_power(power);
    let p = power as f64;
    Ok(ease_inout_value(
        t,
        middle,
        |x| ease_in_fluent_value(x, p),
        |x| ease_out_back_value(x, back_power),
    ))
}

/// Port of `EaseInElastic` (`rust/vb-shim/LauncherShim.cs:155`).
pub fn ease_in_elastic(t: f64, power: i64) -> Result<f64, String> {
    let p = elastic_power(power)?;
    let tc = clamp01(t);
    let exponent = ((p - 1) as f64) * 0.25;
    let angle = ((p as f64) - 3.5) * std::f64::consts::PI * (1.0 - tc).powf(1.5);
    Ok(tc.powf(exponent) * angle.cos())
}

/// Port of `EaseOutElastic` (`rust/vb-shim/LauncherShim.cs:159`).
pub fn ease_out_elastic(t: f64, power: i64) -> Result<f64, String> {
    let p = elastic_power(power)?;
    let t2 = 1.0 - clamp01(t);
    let exponent = ((p - 1) as f64) * 0.25;
    let angle = ((p as f64) - 3.5) * std::f64::consts::PI * (1.0 - t2).powf(1.5);
    Ok(1.0 - t2.powf(exponent) * angle.cos())
}

// ---------------------------------------------------------------------------
// ModMinecraft 纯字符串函数
// ---------------------------------------------------------------------------

fn contains_utf16(haystack: &[u16], needle: &str) -> bool {
    let needle: Vec<u16> = needle.encode_utf16().collect();
    if needle.is_empty() {
        return true;
    }
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_slice())
}

/// VB `Regex.Replace(raw, "(?<=<prefix>)[^<stop>]+", New String(filterChar, Token.Length))`。
fn replace_user_segment(units: &[u16], prefix: &str, stop: u16, filter: u16) -> Vec<u16> {
    let prefix_units: Vec<u16> = prefix.encode_utf16().collect();
    let mut out = Vec::with_capacity(units.len());
    let mut i = 0usize;
    while i < units.len() {
        if i + prefix_units.len() <= units.len()
            && units[i..i + prefix_units.len()] == prefix_units[..]
        {
            out.extend_from_slice(&units[i..i + prefix_units.len()]);
            let k = i + prefix_units.len();
            let mut j = k;
            while j < units.len() && units[j] != stop {
                j += 1;
            }
            let run = j - k;
            if run > 0 {
                for _ in 0..run {
                    out.push(filter);
                }
                i = j;
            } else {
                i = k;
            }
        } else {
            out.push(units[i]);
            i += 1;
        }
    }
    out
}

/// Port of `FilterUserName` (`rust/vb-shim/LauncherShim.cs:165`).
pub fn filter_user_name(raw: Option<String>, filter_code: i64) -> Result<String, String> {
    if !(0..=0xFFFF).contains(&filter_code) || (0xD800..=0xDFFF).contains(&filter_code) {
        return Err("System.ArgumentOutOfRangeException: filterCode".to_string());
    }
    let raw = raw.ok_or_else(err_null_ref)?;
    let units: Vec<u16> = raw.encode_utf16().collect();
    let filter = filter_code as u16;
    let mut current = units;
    for (prefix, stop) in [(":\\Users\\", b'\\' as u16), (":/Users/", b'/' as u16)] {
        if contains_utf16(&current, prefix) {
            current = replace_user_segment(&current, prefix, stop, filter);
        }
    }
    String::from_utf16(&current).map_err(|e| e.to_string())
}

/// Port of `McSkinSex` (`rust/vb-shim/LauncherShim.cs:173`).
pub fn mc_skin_sex(uuid: Option<String>) -> Result<String, String> {
    let uuid = uuid.ok_or_else(err_null_ref)?;
    let units: Vec<u16> = uuid.encode_utf16().collect();
    if units.len() != 32 {
        return Ok("Steve".to_string());
    }
    let hex_at = |idx: usize| -> Result<i32, String> {
        match units[idx] {
            48..=57 => Ok((units[idx] - 48) as i32),
            65..=70 => Ok((units[idx] - 55) as i32),
            97..=102 => Ok((units[idx] - 87) as i32),
            _ => {
                Err("System.FormatException: Input string was not in a correct format.".to_string())
            }
        }
    };
    let a = hex_at(7)?;
    let b = hex_at(15)?;
    let c = hex_at(23)?;
    let d = hex_at(31)?;
    Ok(if (a ^ b ^ c ^ d) % 2 != 0 {
        "Alex".to_string()
    } else {
        "Steve".to_string()
    })
}

// ---------------------------------------------------------------------------
// ModLaunch / ModMinecraft / CrashAnalyzer 的其它纯逻辑
// ---------------------------------------------------------------------------

fn err_arg_null_input() -> String {
    "System.ArgumentNullException: Value cannot be null. (Parameter 'input')".to_string()
}

fn err_arg_null_custom_mc_folder() -> String {
    "System.ArgumentNullException: Value cannot be null. (Parameter 'customMcFolder')".to_string()
}

/// `StringExtensions.EnsureLength(char, int)`：过短左侧补零，过长截左段。
fn ensure_length_zero_pad(value: u64, length: usize) -> String {
    let mut text = format!("{:X}", value);
    if text.len() > length {
        text.truncate(length);
    } else if text.len() < length {
        text = format!("{:0>width$}", text, width = length);
    }
    text
}

/// Port of `McLoginLegacyUuid` (`rust/vb-shim/LauncherShim.cs:180`).
pub fn mc_login_legacy_uuid(name: Option<String>) -> Result<String, String> {
    let name = name.ok_or_else(err_null_ref)?;
    let units: Vec<u16> = name.encode_utf16().collect();
    let length_hex = ensure_length_zero_pad(units.len() as u64, 16);
    // `StringExtensions.GetStableHashCode`：5381 初值，逐 UTF-16 码元 (h << 5) ^ h ^ v。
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
    Ok(result)
}

/// Port of `McLibGet` (`rust/vb-shim/LauncherShim.cs:183`).
pub fn mc_lib_get(
    original: Option<String>,
    with_head: bool,
    custom_mc_folder: Option<String>,
) -> Result<String, String> {
    let original = original.ok_or_else(err_null_ref)?;
    let custom = custom_mc_folder.ok_or_else(err_arg_null_custom_mc_folder)?;
    let parts: Vec<&str> = original.split(':').collect();
    if parts.len() < 3 {
        return Err(err_index());
    }
    let mut result = String::new();
    if with_head {
        result.push_str(&custom);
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

/// 判断一个字符是否属于 `ReplaceLineEndings` 正则里的换行符集合。
fn is_line_ending_char(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

/// `StringExtensions.ReplaceLineEndings(newValue, mergeMultiple: true)`：
/// 等价于正则 `(?:\r\n|[\n\r\f\u0085\u2028\u2029])+` 整体替换。
fn replace_line_endings_merge(input: &str, new_value: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < chars.len() {
        if is_line_ending_char(chars[i]) {
            while i < chars.len() && is_line_ending_char(chars[i]) {
                i += 1;
            }
            out.push_str(new_value);
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Port of `SplitJavaArguments` (`rust/vb-shim/LauncherShim.cs:190`).
pub fn split_java_arguments(arg: Option<String>) -> Result<Vec<String>, String> {
    let arg = arg.ok_or_else(err_arg_null_input)?;
    let normalized = replace_line_endings_merge(&arg, " ");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut result: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && chars[i + 1] == '"' {
            // 转义的双引号：原样保留反斜杠与引号，不切换 in_quotes。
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
    Ok(result)
}

/// Port of `GetHeadTailLines` (`rust/vb-shim/LauncherShim.cs:201`).
pub fn get_head_tail_lines(
    raw: Option<Vec<String>>,
    head_lines: i64,
    tail_lines: i64,
) -> Result<String, String> {
    let raw = raw.ok_or_else(err_null_ref)?;
    let head_lines = head_lines as i32;
    let tail_lines = tail_lines as i32;
    let total = head_lines
        .checked_add(tail_lines)
        .ok_or_else(err_overflow)?;
    let n = raw.len();
    if n as i64 <= total as i64 {
        let mut seen: Vec<&str> = Vec::new();
        let mut parts: Vec<&str> = Vec::new();
        for line in &raw {
            if !seen.contains(&line.as_str()) {
                seen.push(line.as_str());
                parts.push(line.as_str());
            }
        }
        return Ok(parts.join("\n"));
    }
    let mut lines: Vec<String> = Vec::new();
    let mut real_head: i32 = 0;
    let mut viewed: usize = 0;
    if n > 0 {
        let mut idx = 0usize;
        loop {
            if !lines.contains(&raw[idx]) {
                real_head += 1;
                lines.push(raw[idx].clone());
                if real_head >= head_lines {
                    break;
                }
            }
            idx += 1;
            if idx >= n {
                break;
            }
        }
        viewed = if idx >= n { n - 1 } else { idx };
    }
    let mut real_tail: i32 = 0;
    if n > 0 {
        let mut i = n - 1;
        loop {
            if i < viewed {
                break;
            }
            if !lines.contains(&raw[i]) {
                real_tail += 1;
                lines.insert(real_head as usize, raw[i].clone());
                if real_tail >= tail_lines {
                    break;
                }
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
    }
    let mut result = String::new();
    for line in &lines {
        if line.is_empty() {
            continue;
        }
        result.push_str(line);
        result.push('\n');
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// ResourceProject / McLibEntry / ModSecret 的纯逻辑
// ---------------------------------------------------------------------------

fn dotnet_upper(s: &str) -> String {
    s.chars().map(dotnet_upper_char).collect()
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// .NET `String.Split(string[], StringSplitOptions.RemoveEmptyEntries)`。
fn split_remove_empty(input: &str, separators: &[&str]) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut pos = 0usize;
    while pos <= input.len() {
        let mut found: Option<(usize, usize)> = None; // (位置, 分隔符长度)
        for sep in separators {
            if let Some(offset) = input[pos..].find(sep) {
                let at = pos + offset;
                if found.is_none_or(|(best, _)| at < best) {
                    found = Some((at, sep.len()));
                }
            }
        }
        let Some((at, len)) = found else {
            let tail = &input[pos..];
            if !tail.is_empty() {
                parts.push(tail.to_string());
            }
            break;
        };
        if at > pos {
            parts.push(input[pos..at].to_string());
        }
        pos = at + len;
    }
    parts
}

fn trim_chars(s: &str, chars: &[char]) -> String {
    s.trim_matches(|c| chars.contains(&c)).to_string()
}

fn before_first(s: &str, text: &str) -> String {
    if text.is_empty() {
        return s.to_string();
    }
    match s.find(text) {
        Some(pos) => s[..pos].to_string(),
        None => s.to_string(),
    }
}

fn before_last(s: &str, text: &str) -> String {
    if text.is_empty() {
        return s.to_string();
    }
    match s.rfind(text) {
        Some(pos) => s[..pos].to_string(),
        None => s.to_string(),
    }
}

fn after_last(s: &str, text: &str) -> String {
    if text.is_empty() {
        return s.to_string();
    }
    match s.rfind(text) {
        Some(pos) => s[pos + text.len()..].to_string(),
        None => s.to_string(),
    }
}

/// `StringExtensions.RegexCheck("[a-z]+")`：是否包含任意 ASCII 小写字母。
fn has_ascii_lower(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_lowercase())
}

/// .NET `String.Replace(oldValue, newValue)`；`oldValue` 为空抛 ArgumentException。
fn dotnet_replace(s: &str, old: &str, new: &str) -> Result<String, String> {
    if old.is_empty() {
        return Err(
            "System.ArgumentException: The value cannot be an empty string. (Parameter 'oldValue')"
                .to_string(),
        );
    }
    Ok(s.replace(old, new))
}

/// `StringExtensions.Capitalize`：首字符大写，其余小写。
fn capitalize(word: &str) -> String {
    if word.is_empty() {
        return String::new();
    }
    let mut chars = word.chars();
    let first = chars.next().unwrap_or('\0');
    let mut out = String::new();
    out.push(dotnet_upper_char(first));
    for c in chars {
        out.push(dotnet_lower_char(c));
    }
    out
}

const TITLE_SEPARATORS: &[&str] = &[" | ", " - ", "(", ")", "[", "]", "{", "}"];

/// Port of `GetProjectTitle` (`rust/vb-shim/LauncherShim.cs:234`).
pub fn get_project_title(
    raw_name: Option<String>,
    translated_name: Option<String>,
    has_mod_loader_description: bool,
) -> Result<Vec<String>, String> {
    // TranslatedName = If(WikiEntry?.ChineseName, RawName)（两参数 If 为 null 合并）
    let translated = match translated_name {
        Some(value) => Some(value),
        None => raw_name.clone(),
    };
    let same_name = match (&translated, &raw_name) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    };
    let no_subtitle = |title: Option<String>| vec![title.unwrap_or_default(), String::new()];

    let mut title = raw_name.clone();
    let mut subtitle_list: Vec<String>;
    if same_name {
        let Some(translated_str) = translated.as_deref() else {
            return Err(err_null_ref());
        };
        let name_lists: Vec<String> = split_remove_empty(translated_str, TITLE_SEPARATORS)
            .iter()
            .map(|s| trim_chars(s, &[' ', '/', '\\']))
            .filter(|w| !w.is_empty())
            .collect();
        if name_lists.len() == 1 {
            return Ok(no_subtitle(title));
        }
        subtitle_list = Vec::new();
        let mut normal_name_list: Vec<String> = Vec::new();
        for name in &name_lists {
            let lower_name = dotnet_lower(name);
            let is_all_upper =
                name.as_str() == dotnet_upper(name).as_str() && name != "FPS" && name != "HUD";
            let is_loader_token = ["neoforge", "forge", "fabric", "quilt"]
                .iter()
                .any(|l| lower_name.contains(l))
                && !has_ascii_lower(
                    &lower_name
                        .replace("neoforge", "")
                        .replace("forge", "")
                        .replace("fabric", "")
                        .replace("quilt", ""),
                );
            if is_all_upper || is_loader_token {
                subtitle_list.push(name.clone());
            } else {
                normal_name_list.push(name.clone());
            }
        }
        if normal_name_list.is_empty() || subtitle_list.is_empty() {
            return Ok(no_subtitle(title));
        }
        title = Some(normal_name_list.join(" - "));
    } else {
        let Some(translated_str) = translated.as_deref() else {
            return Err(err_null_ref());
        };
        let title_str = if translated_str.contains(" (") {
            before_first(translated_str, " (")
        } else {
            before_last(translated_str, " - ")
        };
        let mut suffix = String::new();
        let after_paren = after_last(translated_str, ")");
        if after_paren.contains(" - ") {
            suffix = after_last(&after_paren, " - ");
        }
        let mut english_name = translated_str.to_string();
        if !suffix.is_empty() {
            english_name = dotnet_replace(&english_name, &format!(" - {}", suffix), "")?;
        }
        english_name = dotnet_replace(&english_name, &title_str, "")?;
        english_name = trim_chars(&english_name, &['(', ')', ' ']);
        subtitle_list = split_remove_empty(&english_name, TITLE_SEPARATORS)
            .iter()
            .map(|s| trim_chars(s, &[' ', '/']))
            .filter(|w| !w.is_empty())
            .collect();
        if subtitle_list.len() > 1
            && !subtitle_list.iter().any(|s| {
                let lower = dotnet_lower(s);
                lower.contains("forge") || lower.contains("fabric") || lower.contains("quilt")
            })
            && !(subtitle_list.len() == 2
                && subtitle_list
                    .last()
                    .is_some_and(|last| dotnet_upper(last) == *last))
        {
            subtitle_list = vec![english_name];
        }
        if !suffix.is_empty() {
            subtitle_list.push(suffix);
        }
        title = Some(title_str);
    }

    let mut unique: Vec<String> = Vec::new();
    for item in subtitle_list {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    let mut subtitle = String::new();
    for ex in &mut unique {
        let lower_ex = dotnet_lower(ex);
        let is_loader_description = lower_ex.contains("neoforge")
            || lower_ex.contains("forge")
            || lower_ex.contains("fabric")
            || lower_ex.contains("quilt");
        if !has_mod_loader_description && is_loader_description {
            continue;
        }
        if utf16_len(ex) < 16 && lower_ex.contains("fabric") && lower_ex.contains("forge") {
            continue;
        }
        if is_loader_description && !ex.contains("版") {
            let stripped = lower_ex
                .replace("neoforge", "")
                .replace("forge", "")
                .replace("fabric", "")
                .replace("quilt", "");
            if utf16_len(&stripped) <= 3 {
                let replaced = ex.replace("Edition", "").replace("edition", "");
                let trimmed = replaced.trim();
                *ex = format!("{} 版", capitalize(trimmed));
            }
        }
        *ex = ex
            .replace("neoforge", "NeoForge")
            .replace("forge", "Forge")
            .replace("neo", "Neo")
            .replace("fabric", "Fabric")
            .replace("quilt", "Quilt");
        subtitle.push_str("  |  ");
        subtitle.push_str(ex.trim());
    }
    Ok(vec![title.unwrap_or_default(), subtitle])
}

/// Port of `McLibName` (`rust/vb-shim/LauncherShim.cs:254`).
pub fn mc_lib_name(original_name: Option<String>) -> Result<Option<String>, String> {
    let Some(original) = original_name else {
        return Ok(None);
    };
    let mut parts: Vec<String> = original.split(':').map(ToString::to_string).collect();
    if parts.len() <= 2 {
        return Err(
            "System.ArgumentOutOfRangeException: Index was out of range. Must be non-negative and less than the size of the collection. (Parameter 'index')"
                .to_string(),
        );
    }
    parts.remove(2);
    Ok(Some(parts.join(":")))
}

/// Port of `SecretCdnSign` (`rust/vb-shim/LauncherShim.cs:261`).
pub fn secret_cdn_sign(url_with_mark: Option<String>) -> Result<Option<String>, String> {
    let Some(url) = url_with_mark else {
        return Ok(None);
    };
    if !url.ends_with("{CDN}") {
        return Ok(Some(url));
    }
    Ok(Some(url.replace("{CDN}", "").replace(" ", "%20")))
}

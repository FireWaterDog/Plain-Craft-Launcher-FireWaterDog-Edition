//! The Rust port of `rust/vb-shim/LauncherShim.cs`（启动器 VB 主体的薄封装）.
//!
//! 其中 `Val` 依据 .NET 运行时 `Microsoft.VisualBasic.Conversion.Val` 与
//! `Conversions.HexOrOctValue` 的官方实现逐行移植；`MyColor` 按启动器
//! `Modules/Base/ModBase.vb` 的 VB 源码移植。

#![forbid(unsafe_code)]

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
    if vh < 0.16667 {
        return v1 + (v2 - v1) * 6.0 * vh;
    }
    if vh < 0.5 {
        return v2;
    }
    if vh < 0.66667 {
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

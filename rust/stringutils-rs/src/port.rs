//! The Rust port of `MeloongCore/Shared/Utils/StringUtils.cs`.

#![forbid(unsafe_code)]

use unicode_general_category::{GeneralCategory, get_general_category};

// ---------------------------------------------------------------------------
// 通用工具
// ---------------------------------------------------------------------------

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

fn is_hex_digit(c: char) -> bool {
    c.is_ascii_hexdigit()
}

fn hex_value(c: char) -> u8 {
    match c {
        '0'..='9' => c as u8 - b'0',
        'a'..='f' => c as u8 - b'a' + 10,
        'A'..='F' => c as u8 - b'A' + 10,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// 转义
// ---------------------------------------------------------------------------

/// Port of `XmlEscape` (`MeloongCore/Shared/Utils/StringUtils.cs:12`).
pub fn xml_escape(str: String) -> Result<String, String> {
    let mut s = str;
    if s.starts_with('{') {
        s = format!("{{}}{}", s);
    }
    s = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;");
    // ReplaceLineEndings("&#xa;"): CR, LF, FF, NEL, LS, PS；CRLF 作为一个换行序列
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let is_newline = matches!(
            c,
            '\r' | '\n' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
        );
        if is_newline {
            out.push_str("&#xa;");
            if c == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 2;
            } else {
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

/// Port of `LikePatternEscape` (`MeloongCore/Shared/Utils/StringUtils.cs:22`).
pub fn like_pattern_escape(input: String) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if matches!(c, '[' | ']' | '*' | '?' | '#') {
            out.push('[');
            out.push(c);
            out.push(']');
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

/// Port of `RegexEscape` (`MeloongCore/Shared/Utils/StringUtils.cs:39`).
pub fn regex_escape(value: String) -> Result<String, String> {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{000C}' => out.push_str("\\f"),
            ' ' | '#' | '$' | '(' | ')' | '*' | '+' | '.' | '?' | '[' | '\\' | '^' | '{' | '|' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

const ASCII_WORD_BITMAP: [u8; 16] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x03, 0xFE, 0xFF, 0xFF, 0x87, 0xFE, 0xFF, 0xFF, 0x07,
];

/// .NET `RegexCharClass.IsBoundaryWordChar(char)`（按 UTF-16 码元）。
fn is_boundary_word_char(u: u16) -> bool {
    if u < 128 {
        return (ASCII_WORD_BITMAP[(u >> 3) as usize] & (1 << (u & 7))) != 0;
    }
    if (0xD800..=0xDFFF).contains(&u) {
        return false;
    }
    if u == 0x200C || u == 0x200D {
        return true;
    }
    let Some(c) = char::from_u32(u as u32) else {
        return false;
    };
    matches!(
        get_general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
            | GeneralCategory::NonspacingMark
            | GeneralCategory::DecimalNumber
            | GeneralCategory::ConnectorPunctuation
    )
}

fn regex_parse_error() -> String {
    "System.Text.RegularExpressions.RegexParseException: Invalid pattern".to_string()
}

fn scan_octal(units: &[u16], pos: &mut usize) -> u16 {
    let c = 3usize.min(units.len() - *pos);
    let mut i: u32 = 0;
    let mut remaining = c;
    while remaining > 0 {
        let d = units[*pos].wrapping_sub(b'0' as u16);
        if d > 7 {
            break;
        }
        *pos += 1;
        i = (i * 8) + d as u32;
        remaining -= 1;
    }
    (i & 0xFF) as u16
}

fn scan_hex(units: &[u16], pos: &mut usize, mut c: usize) -> Result<u16, String> {
    let mut i: u32 = 0;
    if *pos + c <= units.len() {
        while c > 0 {
            let ch = units[*pos];
            *pos += 1;
            let Some(v) = char::from_u32(ch as u32).and_then(|ch| {
                if is_hex_digit(ch) {
                    Some(hex_value(ch) as u32)
                } else {
                    None
                }
            }) else {
                break;
            };
            i = (i * 0x10) + v;
            c -= 1;
        }
    }
    if c > 0 {
        return Err(regex_parse_error());
    }
    Ok(i as u16)
}

fn scan_control(units: &[u16], pos: &mut usize) -> Result<u16, String> {
    if *pos == units.len() {
        return Err(regex_parse_error());
    }
    let mut ch = units[*pos];
    *pos += 1;
    if (b'a' as u16..=b'z' as u16).contains(&ch) {
        ch -= b'a' as u16 - b'A' as u16;
    }
    let v = ch.wrapping_sub(b'@' as u16);
    if v < 0x20 {
        Ok(v)
    } else {
        Err(regex_parse_error())
    }
}

fn scan_char_escape(units: &[u16], pos: &mut usize) -> Result<u16, String> {
    let ch = units[*pos];
    *pos += 1;
    if (b'0' as u16..=b'7' as u16).contains(&ch) {
        *pos -= 1;
        return Ok(scan_octal(units, pos));
    }
    match ch as u8 {
        b'x' => scan_hex(units, pos, 2),
        b'u' => scan_hex(units, pos, 4),
        b'a' => Ok(0x07),
        b'b' => Ok(0x08),
        b'e' => Ok(0x1B),
        b'f' => Ok(0x0C),
        b'n' => Ok(0x0A),
        b'r' => Ok(0x0D),
        b't' => Ok(0x09),
        b'v' => Ok(0x0B),
        b'c' => scan_control(units, pos),
        _ => {
            // 注意：ch 是 UTF-16 码元，非 ASCII 时转成 char 再判断（代理项永远不是单词字符）
            let is_word =
                char::from_u32(ch as u32).is_some_and(|c| is_boundary_word_char(c as u16));
            if is_word {
                return Err(regex_parse_error());
            }
            Ok(ch)
        }
    }
}

/// Port of `RegexUnescape` (`MeloongCore/Shared/Utils/StringUtils.cs:47`).
pub fn regex_unescape(value: String) -> Result<String, String> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let first = units.iter().position(|&u| u == b'\\' as u16);
    let Some(first) = first else {
        return Ok(value);
    };
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    out.extend_from_slice(&units[..first]);
    let mut i = first;
    while i < units.len() {
        let mut pos = i + 1;
        if pos < units.len() {
            let ch = scan_char_escape(&units, &mut pos)?;
            out.push(ch);
        }
        i = pos;
        let last = i;
        while i < units.len() && units[i] != b'\\' as u16 {
            i += 1;
        }
        out.extend_from_slice(&units[last..i]);
    }
    String::from_utf16(&out).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// URL 转义
// ---------------------------------------------------------------------------

fn is_uri_unreserved_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

/// Port of `UrlEscape` (`MeloongCore/Shared/Utils/StringUtils.cs:55`).
pub fn url_escape(value: String) -> Result<String, String> {
    let mut out = String::with_capacity(value.len());
    let mut buf = [0u8; 4];
    for c in value.chars() {
        let encoded = c.encode_utf8(&mut buf);
        for &b in encoded.as_bytes() {
            if is_uri_unreserved_byte(b) {
                out.push(b as char);
            } else {
                out.push('%');
                out.push_str(&format!("{:02X}", b));
            }
        }
    }
    Ok(out)
}

fn decode_percent_utf8(tokens: &[u8]) -> Option<char> {
    let lead = *tokens.first()?;
    let need = match lead {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return None,
    };
    if tokens.len() < need {
        return None;
    }
    let s = std::str::from_utf8(&tokens[..need]).ok()?;
    let mut chars = s.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(c)
}

/// Port of `UrlUnescape` (`MeloongCore/Shared/Utils/StringUtils.cs:63`).
pub fn url_unescape(value: String) -> Result<String, String> {
    let chars: Vec<char> = value.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(value.len());
    let mut i = 0usize;
    while i < n {
        if chars[i] == '%' && i + 2 < n && is_hex_digit(chars[i + 1]) && is_hex_digit(chars[i + 2])
        {
            let b = (hex_value(chars[i + 1]) << 4) | hex_value(chars[i + 2]);
            if b < 0x80 {
                out.push(b as char);
                i += 3;
                continue;
            }
            // 连续收集百分号编码字节，尝试严格 UTF-8 解码
            let mut bytes = vec![b];
            let max_tokens = match b {
                0xC2..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF4 => 4,
                _ => 1,
            };
            let mut j = i + 3;
            while bytes.len() < max_tokens
                && j + 2 < n
                && chars[j] == '%'
                && is_hex_digit(chars[j + 1])
                && is_hex_digit(chars[j + 2])
            {
                let nb = (hex_value(chars[j + 1]) << 4) | hex_value(chars[j + 2]);
                if !(0x80..=0xBF).contains(&nb) {
                    break;
                }
                bytes.push(nb);
                j += 3;
            }
            if let Some(c) = decode_percent_utf8(&bytes) {
                out.push(c);
                i += bytes.len() * 3;
                continue;
            }
            // 无效序列：保留原始的 %XX 文本
            out.push('%');
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    Ok(out)
}

fn is_form_url_safe_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'!' | b'*' | b'(' | b')')
}

/// Port of `FormUrlEscape` (`MeloongCore/Shared/Utils/StringUtils.cs:71`).
pub fn form_url_escape(value: String) -> Result<String, String> {
    let mut out = String::with_capacity(value.len());
    for &b in value.as_bytes() {
        if is_form_url_safe_byte(b) {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", b));
        }
    }
    Ok(out)
}

/// .NET UTF8 解码（替换回退）：按 Unicode 最大有效前缀消费无效字节并发出 U+FFFD。
fn utf8_lossy_net(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
            continue;
        }
        let (need, lo1, hi1): (usize, u8, u8) = match b {
            0xC2..=0xDF => (2, 0x80, 0xBF),
            0xE0 => (3, 0xA0, 0xBF),
            0xE1..=0xEC => (3, 0x80, 0xBF),
            0xED => (3, 0x80, 0x9F),
            0xEE..=0xEF => (3, 0x80, 0xBF),
            0xF0 => (4, 0x90, 0xBF),
            0xF1..=0xF3 => (4, 0x80, 0xBF),
            0xF4 => (4, 0x80, 0x8F),
            _ => {
                out.push('\u{FFFD}');
                i += 1;
                continue;
            }
        };
        let mut valid = 1usize;
        let mut failed = false;
        for k in 1..need {
            if i + k >= bytes.len() {
                failed = true;
                break;
            }
            let c = bytes[i + k];
            let (lo, hi) = if k == 1 { (lo1, hi1) } else { (0x80, 0xBF) };
            if c < lo || c > hi {
                failed = true;
                break;
            }
            valid += 1;
        }
        if !failed
            && valid == need
            && let Ok(s) = std::str::from_utf8(&bytes[i..i + need])
        {
            out.push_str(s);
            i += need;
            continue;
        }
        out.push('\u{FFFD}');
        i += valid;
    }
    out
}

/// Port of `FormUrlUnescape` (`MeloongCore/Shared/Utils/StringUtils.cs:79`).
pub fn form_url_unescape(value: String) -> Result<String, String> {
    let chars: Vec<char> = value.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(value.len());
    let mut pending: Vec<u8> = Vec::new();
    let flush = |pending: &mut Vec<u8>, out: &mut String| {
        if !pending.is_empty() {
            out.push_str(&utf8_lossy_net(pending));
            pending.clear();
        }
    };
    let mut i = 0usize;
    while i < n {
        let ch = chars[i];
        if ch == '+' {
            pending.push(b' ');
            i += 1;
            continue;
        }
        if ch == '%' && i + 2 < n && is_hex_digit(chars[i + 1]) && is_hex_digit(chars[i + 2]) {
            let b = (hex_value(chars[i + 1]) << 4) | hex_value(chars[i + 2]);
            pending.push(b);
            i += 3;
            continue;
        }
        if ch.is_ascii() {
            pending.push(ch as u8);
        } else {
            flush(&mut pending, &mut out);
            out.push(ch);
        }
        i += 1;
    }
    flush(&mut pending, &mut out);
    Ok(out)
}

// ---------------------------------------------------------------------------
// HTML 转义
// ---------------------------------------------------------------------------

/// Port of `HtmlEscape` (`MeloongCore/Shared/Utils/StringUtils.cs:87`).
pub fn html_escape(value: String) -> Result<String, String> {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        let code = c as u32;
        if code <= 0x3E {
            match c {
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&#39;"),
                '&' => out.push_str("&amp;"),
                _ => out.push(c),
            }
        } else if (0xA0..=0xFF).contains(&code) || code > 0xFFFF {
            out.push_str(&format!("&#{};", code));
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

const HTML_ENTITIES: &str = "quot=22;amp=26;apos=27;lt=3C;gt=3E;nbsp=A0;iexcl=A1;cent=A2;pound=A3;curren=A4;yen=A5;brvbar=A6;sect=A7;uml=A8;copy=A9;ordf=AA;laquo=AB;not=AC;shy=AD;reg=AE;macr=AF;deg=B0;plusmn=B1;sup2=B2;sup3=B3;acute=B4;micro=B5;para=B6;middot=B7;cedil=B8;sup1=B9;ordm=BA;raquo=BB;frac14=BC;frac12=BD;frac34=BE;iquest=BF;Agrave=C0;Aacute=C1;Acirc=C2;Atilde=C3;Auml=C4;Aring=C5;AElig=C6;Ccedil=C7;Egrave=C8;Eacute=C9;Ecirc=CA;Euml=CB;Igrave=CC;Iacute=CD;Icirc=CE;Iuml=CF;ETH=D0;Ntilde=D1;Ograve=D2;Oacute=D3;Ocirc=D4;Otilde=D5;Ouml=D6;times=D7;Oslash=D8;Ugrave=D9;Uacute=DA;Ucirc=DB;Uuml=DC;Yacute=DD;THORN=DE;szlig=DF;agrave=E0;aacute=E1;acirc=E2;atilde=E3;auml=E4;aring=E5;aelig=E6;ccedil=E7;egrave=E8;eacute=E9;ecirc=EA;euml=EB;igrave=EC;iacute=ED;icirc=EE;iuml=EF;eth=F0;ntilde=F1;ograve=F2;oacute=F3;ocirc=F4;otilde=F5;ouml=F6;divide=F7;oslash=F8;ugrave=F9;uacute=FA;ucirc=FB;uuml=FC;yacute=FD;thorn=FE;yuml=FF;OElig=152;oelig=153;Scaron=160;scaron=161;Yuml=178;fnof=192;circ=2C6;tilde=2DC;Alpha=391;Beta=392;Gamma=393;Delta=394;Epsilon=395;Zeta=396;Eta=397;Theta=398;Iota=399;Kappa=39A;Lambda=39B;Mu=39C;Nu=39D;Xi=39E;Omicron=39F;Pi=3A0;Rho=3A1;Sigma=3A3;Tau=3A4;Upsilon=3A5;Phi=3A6;Chi=3A7;Psi=3A8;Omega=3A9;alpha=3B1;beta=3B2;gamma=3B3;delta=3B4;epsilon=3B5;zeta=3B6;eta=3B7;theta=3B8;iota=3B9;kappa=3BA;lambda=3BB;mu=3BC;nu=3BD;xi=3BE;omicron=3BF;pi=3C0;rho=3C1;sigmaf=3C2;sigma=3C3;tau=3C4;upsilon=3C5;phi=3C6;chi=3C7;psi=3C8;omega=3C9;thetasym=3D1;upsih=3D2;piv=3D6;ensp=2002;emsp=2003;thinsp=2009;zwnj=200C;zwj=200D;lrm=200E;rlm=200F;ndash=2013;mdash=2014;lsquo=2018;rsquo=2019;sbquo=201A;ldquo=201C;rdquo=201D;bdquo=201E;dagger=2020;Dagger=2021;bull=2022;hellip=2026;permil=2030;prime=2032;Prime=2033;lsaquo=2039;rsaquo=203A;oline=203E;frasl=2044;euro=20AC;image=2111;weierp=2118;real=211C;trade=2122;alefsym=2135;larr=2190;uarr=2191;rarr=2192;darr=2193;harr=2194;crarr=21B5;lArr=21D0;uArr=21D1;rArr=21D2;dArr=21D3;hArr=21D4;forall=2200;part=2202;exist=2203;empty=2205;nabla=2207;isin=2208;notin=2209;ni=220B;prod=220F;sum=2211;minus=2212;lowast=2217;radic=221A;prop=221D;infin=221E;ang=2220;and=2227;or=2228;cap=2229;cup=222A;int=222B;there4=2234;sim=223C;cong=2245;asymp=2248;ne=2260;equiv=2261;le=2264;ge=2265;sub=2282;sup=2283;nsub=2284;sube=2286;supe=2287;oplus=2295;otimes=2297;perp=22A5;sdot=22C5;lceil=2308;rceil=2309;lfloor=230A;rfloor=230B;lang=2329;rang=232A;loz=25CA;spades=2660;clubs=2663;hearts=2665;diams=2666";

fn lookup_html_entity(name: &str) -> Option<u16> {
    for entry in HTML_ENTITIES.split(';') {
        if let Some((n, code)) = entry.split_once('=')
            && n == name
        {
            return u16::from_str_radix(code, 16).ok();
        }
    }
    None
}

fn is_net_whitespace(u: u16) -> bool {
    matches!(
        u,
        0x0009..=0x000D
            | 0x0020
            | 0x0085
            | 0x00A0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
    )
}

fn parse_uint_dec(units: &[u16]) -> Option<u32> {
    let mut start = 0usize;
    let mut end = units.len();
    while start < end && is_net_whitespace(units[start]) {
        start += 1;
    }
    while end > start && is_net_whitespace(units[end - 1]) {
        end -= 1;
    }
    if start == end {
        return None;
    }
    let mut negative = false;
    if units[start] == b'+' as u16 {
        start += 1;
    } else if units[start] == b'-' as u16 {
        negative = true;
        start += 1;
    }
    if start == end {
        return None;
    }
    let mut value: u64 = 0;
    for &u in &units[start..end] {
        if !(b'0' as u16..=b'9' as u16).contains(&u) {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add((u - b'0' as u16) as u64)?;
        if value > u32::MAX as u64 {
            return None;
        }
    }
    let value = value as u32;
    if negative && value != 0 {
        return None;
    }
    Some(value)
}

fn parse_uint_hex(units: &[u16]) -> Option<u32> {
    if units.is_empty() {
        return None;
    }
    let mut value: u64 = 0;
    for &u in units {
        let c = char::from_u32(u as u32)?;
        if !is_hex_digit(c) {
            return None;
        }
        value = value.checked_mul(16)?.checked_add(hex_value(c) as u64)?;
        if value > u32::MAX as u64 {
            return None;
        }
    }
    Some(value as u32)
}

fn push_scalar(out: &mut Vec<u16>, code: u32) {
    if let Some(c) = char::from_u32(code) {
        let mut buf = [0u16; 2];
        let units = c.encode_utf16(&mut buf);
        out.extend_from_slice(units);
    }
}

/// Port of `HtmlUnescape` (`MeloongCore/Shared/Utils/StringUtils.cs:95`).
pub fn html_unescape(value: String) -> Result<String, String> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut i = 0usize;
    while i < units.len() {
        let ch = units[i];
        if ch == b'&' as u16 {
            let slice = &units[i + 1..];
            let mut entity_len: Option<usize> = None;
            for (idx, &u) in slice.iter().enumerate() {
                if u == b';' as u16 {
                    entity_len = Some(idx);
                    break;
                }
                if u == b'&' as u16 {
                    break;
                }
            }
            if let Some(el) = entity_len {
                let end_pos = i + 1 + el;
                if el > 1 && slice[0] == b'#' as u16 {
                    let is_hex = slice[1] == b'x' as u16 || slice[1] == b'X' as u16;
                    let parsed = if is_hex {
                        parse_uint_hex(&slice[2..el])
                    } else {
                        parse_uint_dec(&slice[1..el])
                    };
                    if let Some(code) = parsed
                        && char::from_u32(code).is_some()
                    {
                        push_scalar(&mut out, code);
                        i = end_pos + 1;
                        continue;
                    }
                } else {
                    let name = String::from_utf16_lossy(&slice[..el]);
                    if let Some(code) = lookup_html_entity(&name) {
                        out.push(code);
                        i = end_pos + 1;
                        continue;
                    } else {
                        out.push(b'&' as u16);
                        out.extend_from_slice(&slice[..el]);
                        out.push(b';' as u16);
                        i = end_pos + 1;
                        continue;
                    }
                }
            }
        }
        out.push(ch);
        i += 1;
    }
    String::from_utf16(&out).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// 格式化
// ---------------------------------------------------------------------------

/// Port of `FormatByteSize` (`MeloongCore/Shared/Utils/StringUtils.cs:105`).
pub fn format_byte_size(byte_size: i64) -> Result<String, String> {
    let mut size = byte_size;
    let sign = if size < 0 { "-" } else { "" };
    if size < 0 {
        size = size.wrapping_mul(-1);
    }
    if size < 1000 {
        return Ok(format!("{}{} B", sign, size));
    }
    let (divisor, unit): (f64, &str) = if size < 1024 * 1000 {
        (1024.0, "K")
    } else if size < 1024 * 1024 * 1000 {
        (1024.0 * 1024.0, "M")
    } else {
        (1024.0 * 1024.0 * 1024.0, "G")
    };
    // 保持源码的逐步除法顺序（size / 1024D / 1024D ...）
    let scaled = if unit == "K" {
        size as f64 / 1024.0
    } else if unit == "M" {
        size as f64 / 1024.0 / 1024.0
    } else {
        size as f64 / 1024.0 / 1024.0 / 1024.0
    };
    let _ = divisor;
    let round_result = math_round_digits(scaled, 0)?;
    let round_len = format!("{}", round_result).len() as i64;
    let digits = (3 - round_len).clamp(0, 2);
    let final_value = math_round_digits(scaled, digits)?;
    Ok(format!("{}{} {}", sign, final_value, unit))
}

//! The Rust port of `rust/cs-shim/PclCsShim.cs`（PCLCS 纯逻辑的薄封装）.
//!
//! 每个函数对照 PCLCS 的原始 C# 实现移植：
//! `Resource.FromCurseForgeModLoaderType` / `Resource.ToCurseForgeModLoaderType`、
//! `WikiEntry.ToString`、`McComponents.OptiFineVersion` 与 `McComponents.IsEquivalentTo`。

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

/// `McComponents.OptiFineVersion` 使用的分隔标记。
const OPTIFINE_MARKER: &str = "-OptiFine_"; // recorded-literal: 原实现 `AfterLast("-OptiFine_")` 的分隔符

/// 与 rust-anything C# 调度器的错误类约定：`<异常类型全名>: <消息>`。
fn err_null_ref() -> String {
    "System.NullReferenceException: Object reference not set to an instance of an object."
        .to_string()
}

/// `.NET` 中 `McComponents.OptiFineVersion` 的 `InstanceName.AfterLast("-OptiFine_")`。
fn after_optifine_marker(name: &str) -> String {
    match name.rfind(OPTIFINE_MARKER) {
        Some(pos) => name[pos + OPTIFINE_MARKER.len()..].to_string(),
        None => name.to_string(),
    }
}

/// `.NET` 对 `ModLoaders` 这个 `[Flags]` 枚举调用 `ToString()` 的结果。
///
/// 完全等于某个已定义枚举值（`All = 23` 也算）时使用其名字；否则若值只由已定义的
/// 单个位（`1 | 2 | 4 | 16`）组成，则按位值升序以 `", "` 连接名字；其余情况输出十进制值。
fn mod_loaders_text(value: i32) -> String {
    const DEFINED: [(i32, &str); 6] = [
        (0, "None"),
        (1, "Forge"),
        (2, "LiteLoader"),
        (4, "Fabric"),
        (16, "NeoForge"),
        (23, "All"),
    ];
    for (defined_value, name) in DEFINED {
        if value == defined_value {
            return name.to_string();
        }
    }
    if value > 0 && (value & !23) == 0 {
        const BITS: [(i32, &str); 4] = [
            (1, "Forge"),
            (2, "LiteLoader"),
            (4, "Fabric"),
            (16, "NeoForge"),
        ];
        let mut parts: Vec<&str> = Vec::new();
        for (bit, name) in BITS {
            if value & bit != 0 {
                parts.push(name);
            }
        }
        return parts.join(", ");
    }
    value.to_string()
}

/// Port of `FromCurseForgeModLoaderType` (`rust/cs-shim/PclCsShim.cs:15`).
pub fn from_curse_forge_mod_loader_type(mod_loader_type: i64) -> Result<i64, String> {
    Ok(match mod_loader_type as i32 {
        1 => 1,  // Forge
        3 => 2,  // LiteLoader
        4 => 4,  // Fabric
        6 => 16, // NeoForge
        _ => 0,  // None
    })
}

/// Port of `ToCurseForgeModLoaderType` (`rust/cs-shim/PclCsShim.cs:19`).
pub fn to_curse_forge_mod_loader_type(loaders: i64) -> Result<i64, String> {
    let value = loaders as i32;
    if value == 0 {
        return Ok(0);
    }
    // `loaders.Flags()` 只看 2 的幂的已定义标志（Forge/LiteLoader/Fabric/NeoForge），
    // `IsSingle()` 要求命中恰好一个。
    let flag_count = [1, 2, 4, 16]
        .into_iter()
        .filter(|bit| value & *bit == *bit)
        .count();
    if flag_count != 1 {
        return Err(format!(
            "System.ArgumentException: 传入的枚举值 {} 并非单个 Mod Loader (Parameter 'loaders')",
            mod_loaders_text(value)
        ));
    }
    Ok(match value {
        1 => 1,  // Forge
        2 => 3,  // LiteLoader
        4 => 4,  // Fabric
        16 => 6, // NeoForge
        _ => 0,
    })
}

/// Port of `WikiEntryText` (`rust/cs-shim/PclCsShim.cs:23`).
pub fn wiki_entry_text(
    curse_forge_slug: Option<String>,
    modrinth_slug: Option<String>,
    id: i64,
    chinese_name: Option<String>,
    popularity: i64,
) -> Result<String, String> {
    Ok(format!(
        "{}&{}|{}|{}，浏览量 {}",
        curse_forge_slug.unwrap_or_default(),
        modrinth_slug.unwrap_or_default(),
        id,
        chinese_name.unwrap_or_default(),
        popularity
    ))
}

/// Port of `OptiFineVersion` (`rust/cs-shim/PclCsShim.cs:32`).
pub fn opti_fine_version(instance_name: Option<String>) -> Result<Option<String>, String> {
    Ok(instance_name.map(|name| after_optifine_marker(&name)))
}

/// 构造 `McComponents` 并取出 `IsEquivalentTo` 所需的比较字段。
struct Components {
    minecraft_version: Option<String>,
    opti_fine_version: Option<String>,
    fabric_api_version: Option<String>,
    opti_fabric_version: Option<String>,
    mod_loader_versions: BTreeMap<i32, Option<String>>,
}

fn make_components(
    minecraft_version: Option<String>,
    opti_fine_instance_name: Option<String>,
    fabric_api_version: Option<String>,
    opti_fabric_version: Option<String>,
    mod_loader_keys: Option<Vec<i64>>,
    mod_loader_values: Option<Vec<Option<String>>>,
) -> Result<Components, String> {
    let keys = mod_loader_keys.ok_or_else(err_null_ref)?;
    let values = mod_loader_values.ok_or_else(err_null_ref)?;
    let mut map = BTreeMap::new();
    // 与薄封装一致：只配对到两者较短的长度。
    for i in 0..keys.len().min(values.len()) {
        map.insert(keys[i] as i32, values[i].clone());
    }
    Ok(Components {
        minecraft_version,
        opti_fine_version: opti_fine_instance_name.map(|name| after_optifine_marker(&name)),
        fabric_api_version,
        opti_fabric_version,
        mod_loader_versions: map,
    })
}

impl Components {
    fn is_equivalent_to(&self, other: &Components) -> bool {
        self.minecraft_version == other.minecraft_version
            && self.opti_fine_version == other.opti_fine_version
            && self.fabric_api_version == other.fabric_api_version
            && self.opti_fabric_version == other.opti_fabric_version
            && self.mod_loader_versions.len() == other.mod_loader_versions.len()
            && self
                .mod_loader_versions
                .iter()
                .all(|(key, version)| other.mod_loader_versions.get(key) == Some(version))
    }
}

/// Port of `McComponentsEquivalent` (`rust/cs-shim/PclCsShim.cs:50`).
#[allow(clippy::too_many_arguments)]
pub fn mc_components_equivalent(
    minecraft_version1: Option<String>,
    opti_fine_instance_name1: Option<String>,
    fabric_api_version1: Option<String>,
    opti_fabric_version1: Option<String>,
    mod_loader_keys1: Option<Vec<i64>>,
    mod_loader_values1: Option<Vec<Option<String>>>,
    minecraft_version2: Option<String>,
    opti_fine_instance_name2: Option<String>,
    fabric_api_version2: Option<String>,
    opti_fabric_version2: Option<String>,
    mod_loader_keys2: Option<Vec<i64>>,
    mod_loader_values2: Option<Vec<Option<String>>>,
) -> Result<bool, String> {
    let left = make_components(
        minecraft_version1,
        opti_fine_instance_name1,
        fabric_api_version1,
        opti_fabric_version1,
        mod_loader_keys1,
        mod_loader_values1,
    )?;
    let right = make_components(
        minecraft_version2,
        opti_fine_instance_name2,
        fabric_api_version2,
        opti_fabric_version2,
        mod_loader_keys2,
        mod_loader_values2,
    )?;
    Ok(left.is_equivalent_to(&right))
}

/// 无法解析时 `.NET` `Version` 的默认值（9999.0.0）。
fn default_version() -> String {
    format!("{}.0.0", 9999)
}

/// Port of `McVersion.NameToVersion` (`rust/cs-shim/PclCsShim.cs:59`).
pub fn name_to_version_text(name: Option<String>) -> Result<String, String> {
    let mut name = match name {
        Some(n) => n.to_lowercase(),
        None => return Ok(default_version()),
    };
    name = name
        .replace("_unobfuscated", "")
        .replace(" unobfuscated", "");
    let fool = if name.starts_with("2.0") {
        Some("1.5.1")
    } else if name == "15w14a" {
        Some("1.8.3")
    } else if name.contains(".rv-pre") {
        Some("1.9.2")
    } else if name.contains("shareware") {
        Some("1.13.2")
    } else if name.starts_with("20w14") && name != "20w14a" {
        Some("1.15.2")
    } else if name.contains("oneblockatatime") {
        Some("1.18.2")
    } else if name.contains("23w13a") && name != "20w13a" {
        Some("1.19.4")
    } else if name == "24w14potato" {
        Some("1.20.4")
    } else if name == "25w14craftmine" {
        Some("1.21.4")
    } else if name == "26w14a" {
        Some("26.1.1")
    } else {
        None
    };
    if let Some(mapped) = fool {
        return name_to_version_text(Some(mapped.to_string()));
    }

    let segments: Vec<&str> = name.split([' ', '_', '-', '.']).collect();
    let parse_segment = |index: usize| -> i64 {
        let Some(segment) = segments.get(index) else {
            return 0;
        };
        let mut digit_end = 0usize;
        for (i, ch) in segment.char_indices() {
            if ch.is_numeric() {
                digit_end = i + ch.len_utf8();
            } else {
                break;
            }
        }
        if digit_end == 0 {
            return 0;
        }
        let digits = &segment[..digit_end];
        if !digits.chars().all(|c| c.is_ascii_digit()) {
            return 0;
        }
        digits.parse::<i32>().map(i64::from).unwrap_or(0)
    };
    let bytes = name.as_bytes();
    let is_two_digit_drop = bytes.len() >= 3
        && (b'2'..=b'9').contains(&bytes[0])
        && bytes[1].is_ascii_digit()
        && bytes[2] == b'.';
    if name.starts_with("1.") {
        Ok(format!("{}.0.{}", parse_segment(1), parse_segment(2)))
    } else if is_two_digit_drop {
        Ok(format!(
            "{}.{}.{}",
            parse_segment(0),
            parse_segment(1),
            parse_segment(2)
        ))
    } else {
        Ok(default_version())
    }
}

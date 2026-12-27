# Decisions

## ADR-001: Allow `rust/vb-shim/LauncherShim.cs` a larger port
Status: accepted (2026-12-26)
Context: the Rust port of `rust/vb-shim/LauncherShim.cs` needs more than 3 times the original's lines, plus the fixed allowance
Decision: allow up to 25 times the original's lines, because 薄封装单元：C# 仅 20 行，真正被移植的逻辑在 VB 启动器源码中（Val 对应 Microsoft.VisualBasic Conversion.Val 约 300 行、MyColor 来自 Modules/Base/ModBase.vb、DlSourceModGet 来自 Modules/Minecraft/ModDownload.vb）。rust-anything 不解析 VB，因此 Rust 侧行数与原 C# 行数的比例失真。
Consequences: `gate` accepts the unit's `size` check only while the port stays within this limit; a larger port still fails

## ADR-002: Allow `MeloongCore/Shared/Utils/StringUtils.cs` a larger port
Status: accepted (2026-12-26)
Context: the Rust port of `MeloongCore/Shared/Utils/StringUtils.cs` needs more than 3 times the original's lines, plus the fixed allowance
Decision: allow up to 10 times the original's lines, because StringUtils 的 11 个函数均委托给 .NET 运行时（Uri/WebUtility/Regex 的转义与 UTF-8/UTF-16 语义、253 条 HTML 实体表、锁定区域性数字格式化）；Rust std 没有这些能力，原生实现必须包含完整转义算法、UTF-16 单元处理与实体表，因此行数高于 C# 源码。
Consequences: `gate` accepts the unit's `size` check only while the port stays within this limit; a larger port still fails

## ADR-003: Allow `rust/cs-shim/PclCsShim.cs` a larger port
Status: accepted (2026-12-27)
Context: the Rust port of `rust/cs-shim/PclCsShim.cs` needs more than 3 times the original's lines, plus the fixed allowance
Decision: allow up to 8 times the original's lines, because NameToVersion 需要逐条移植 10 个愚人节版本映射、分段整数解析与版本号格式判断；这些规则集中在 PCLCS/Minecraft/McVersion.cs 中，而薄封装单元 PclCsShim.cs 只含一行转发，行数比例因此偏大。
Consequences: `gate` accepts the unit's `size` check only while the port stays within this limit; a larger port still fails

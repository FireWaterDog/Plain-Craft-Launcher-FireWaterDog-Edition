# Decisions

## ADR-001: Allow `rust/vb-shim/LauncherShim.cs` a larger port
Status: accepted (2026-12-26)
Context: the Rust port of `rust/vb-shim/LauncherShim.cs` needs more than 3 times the original's lines, plus the fixed allowance
Decision: allow up to 25 times the original's lines, because 薄封装单元：C# 仅 20 行，真正被移植的逻辑在 VB 启动器源码中（Val 对应 Microsoft.VisualBasic Conversion.Val 约 300 行、MyColor 来自 Modules/Base/ModBase.vb、DlSourceModGet 来自 Modules/Minecraft/ModDownload.vb）。rust-anything 不解析 VB，因此 Rust 侧行数与原 C# 行数的比例失真。
Consequences: `gate` accepts the unit's `size` check only while the port stays within this limit; a larger port still fails

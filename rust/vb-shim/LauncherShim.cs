using System;

namespace PclVbShim;

/// <summary>
/// 启动器 VB 主体的 C# 薄封装（试水）。
/// 每个方法只做参数适配并直接调用 `Plain Craft Launcher 2.exe` 中的原始 VB 实现，
/// 不复制任何逻辑；由 rust-anything 通过 record / diff / gate 校验 Rust 移植。
/// </summary>
public static class LauncherShim
{
    /// <summary>VB <c>ModBase.Val</c>：不会报错的 VB Val。</summary>
    public static double Val(string text) => PCL.ModBase.Val(text);

    /// <summary>VB <c>MyColor.ClampToByte</c>：限制到 0~255 并四舍六入五成双。</summary>
    public static long ClampToByte(double value) => PCL.ModBase.MyColor.ClampToByte(value);

    /// <summary>VB <c>MyColor.FromHSL</c>：返回 [A, R, G, B]。</summary>
    public static double[] ColorFromHsl(double h, double s, double l)
    {
        var color = new PCL.ModBase.MyColor();
        color.FromHSL(h, s, l);
        return new[] { color.A, color.R, color.G, color.B };
    }

    /// <summary>VB <c>MyColor.FromHSL2</c>：返回 [A, R, G, B]。</summary>
    public static double[] ColorFromHsl2(double h, double s, double l)
    {
        var color = new PCL.ModBase.MyColor();
        color.FromHSL2(h, s, l);
        return new[] { color.A, color.R, color.G, color.B };
    }

    /// <summary>VB <c>ModDownload.DlSourceModGet</c>：把 Mod 下载地址替换为镜像域名。</summary>
    public static string DlSourceModGet(string original) => PCL.ModDownload.DlSourceModGet(original);
}

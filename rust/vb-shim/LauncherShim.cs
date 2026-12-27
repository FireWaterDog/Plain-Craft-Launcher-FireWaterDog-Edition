using System;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.Serialization;

namespace PclVbShim;

/// <summary>
/// 启动器 VB 主体的 C# 薄封装（试水）。
/// 每个方法只做参数适配并直接调用 `Plain Craft Launcher 2.exe` 中的原始 VB 实现，
/// 不复制任何逻辑；由 rust-anything 通过 record / diff / gate 校验 Rust 移植。
/// </summary>

/// <summary>搜索结果条目输入：对应 VB <c>ModBase.SearchEntry(Of T)</c> 的文本部分。</summary>
public class SearchEntryDto
{
    public string Item { get; set; }
    public SearchSourceDto[] Sources { get; set; }
}

/// <summary>文本搜索源：别名列表与权重。</summary>
public class SearchSourceDto
{
    public string[] Aliases { get; set; }
    public double Weight { get; set; }
}

/// <summary>搜索结果输出。</summary>
public class SearchResultDto
{
    public string Item { get; set; }
    public double Similarity { get; set; }
    public bool AbsoluteRight { get; set; }
}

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

    private static PCL.ModBase.MyColor MakeColor(double a, double r, double g, double b)
        => new PCL.ModBase.MyColor(a, r, g, b);

    private static double[] ToArray(PCL.ModBase.MyColor color)
        => new[] { color.A, color.R, color.G, color.B };

    /// <summary>VB <c>MyColor.Hue</c>：HSL 色相分量插值。</summary>
    public static double ColorHue(double v1, double v2, double vh)
        => new PCL.ModBase.MyColor().Hue(v1, v2, vh);

    /// <summary>VB <c>MyColor.Lerp</c>：两颜色按百分比插值并保留 6 位小数，返回 [A, R, G, B]。</summary>
    public static double[] ColorLerp(
        double aA, double aR, double aG, double aB,
        double bA, double bR, double bG, double bB,
        double percent)
        => ToArray(PCL.ModBase.MyColor.Lerp(MakeColor(aA, aR, aG, aB), MakeColor(bA, bR, bG, bB), percent));

    /// <summary>VB <c>MyColor.Round</c>：每个分量保留指定位小数，返回 [A, R, G, B]。</summary>
    public static double[] ColorRound(double a, double r, double g, double b, int digits)
        => ToArray(PCL.ModBase.MyColor.Round(MakeColor(a, r, g, b), digits));

    /// <summary>VB <c>ModBase.Search</c>：按相似度返回匹配条目（含 Similarity/AbsoluteRight）。</summary>
    public static SearchResultDto[] SearchText(SearchEntryDto[] entries, string query, int maxBlurCount, double minBlurSimilarity)
    {
        var list = new List<PCL.ModBase.SearchEntry<string>>();
        if (entries != null)
        {
            foreach (var e in entries)
            {
                var sources = new List<PCL.ModBase.SearchSource>();
                if (e.Sources != null)
                {
                    foreach (var src in e.Sources)
                    {
                        sources.Add(new PCL.ModBase.SearchSource(src.Aliases ?? new string[0], src.Weight));
                    }
                }
                list.Add(new PCL.ModBase.SearchEntry<string> { Item = e.Item, SearchSource = sources });
            }
        }
        var result = PCL.ModBase.Search(list, query ?? "", maxBlurCount, minBlurSimilarity);
        var output = new SearchResultDto[result.Count];
        for (int i = 0; i < result.Count; i++)
        {
            output[i] = new SearchResultDto
            {
                Item = result[i].Item,
                Similarity = result[i].Similarity,
                AbsoluteRight = result[i].AbsoluteRight,
            };
        }
        return output;
    }

    // ---------------- ModAnimation.AniEase* 缓动函数 ----------------

    /// <summary>VB <c>AniEaseLinear.GetValue</c>。</summary>
    public static double EaseLinear(double t)
        => new PCL.ModAnimation.AniEaseLinear().GetValue(t);

    /// <summary>VB <c>AniEaseInFluent.GetValue</c>。</summary>
    public static double EaseInFluent(double t, int power)
        => new PCL.ModAnimation.AniEaseInFluent((PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseOutFluent.GetValue</c>。</summary>
    public static double EaseOutFluent(double t, int power)
        => new PCL.ModAnimation.AniEaseOutFluent((PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseInoutFluent.GetValue</c>。</summary>
    public static double EaseInoutFluent(double t, int power, double middle)
        => new PCL.ModAnimation.AniEaseInoutFluent((PCL.ModAnimation.AniEasePower)power, middle).GetValue(t);

    /// <summary>VB <c>AniEaseOutFluentWithInitial.GetValue</c>。</summary>
    public static double EaseOutFluentWithInitial(
        double percent, double initialPixelPerSecond, double totalSecond, double totalDistance)
        => new PCL.ModAnimation.AniEaseOutFluentWithInitial(initialPixelPerSecond, totalSecond, totalDistance)
            .GetValue(percent);

    /// <summary>VB <c>AniEaseInBack.GetValue</c>。</summary>
    public static double EaseInBack(double t, int power)
        => new PCL.ModAnimation.AniEaseInBack((PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseOutBack.GetValue</c>。</summary>
    public static double EaseOutBack(double t, int power)
        => new PCL.ModAnimation.AniEaseOutBack((PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseInCar.GetValue</c>。</summary>
    public static double EaseInCar(double t, double middle, int power)
        => new PCL.ModAnimation.AniEaseInCar(middle, (PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseOutCar.GetValue</c>。</summary>
    public static double EaseOutCar(double t, double middle, int power)
        => new PCL.ModAnimation.AniEaseOutCar(middle, (PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseInElastic.GetValue</c>。</summary>
    public static double EaseInElastic(double t, int power)
        => new PCL.ModAnimation.AniEaseInElastic((PCL.ModAnimation.AniEasePower)power).GetValue(t);

    /// <summary>VB <c>AniEaseOutElastic.GetValue</c>。</summary>
    public static double EaseOutElastic(double t, int power)
        => new PCL.ModAnimation.AniEaseOutElastic((PCL.ModAnimation.AniEasePower)power).GetValue(t);

    // ---------------- ModMinecraft 纯字符串函数 ----------------

    /// <summary>VB <c>ModMinecraft.FilterUserName</c>：把 Windows 用户目录段替换为指定字符。</summary>
    public static string FilterUserName(string raw, int filterCode)
    {
        if (filterCode < 0 || filterCode > 0xFFFF || (filterCode >= 0xD800 && filterCode <= 0xDFFF))
            throw new ArgumentOutOfRangeException(nameof(filterCode));
        return PCL.ModMinecraft.FilterUserName(raw, (char)filterCode);
    }

    /// <summary>VB <c>ModMinecraft.McSkinSex</c>：按 UUID 推导 Steve / Alex。</summary>
    public static string McSkinSex(string uuid) => PCL.ModMinecraft.McSkinSex(uuid);

    // ---------------- ModLaunch / ModMinecraft / CrashAnalyzer 的纯逻辑 ----------------

    /// <summary>VB <c>ModLaunch.McLoginLegacyUuid</c>：离线登录使用的旧版 UUID。</summary>
    public static string McLoginLegacyUuid(string name) => (string)PCL.ModLaunch.McLoginLegacyUuid(name);

    /// <summary>VB <c>ModMinecraft.McLibGet</c>：由 Maven 坐标拼出支持库文件路径。</summary>
    public static string McLibGet(string original, bool withHead, string customMcFolder)
    {
        if (customMcFolder == null) throw new ArgumentNullException(nameof(customMcFolder));
        return PCL.ModMinecraft.McLibGet(original, withHead, false, customMcFolder);
    }

    /// <summary>VB <c>ModLaunch.SplitJavaArguments</c>：按双引号与空格切分 Java 参数。</summary>
    public static string[] SplitJavaArguments(string arg)
    {
        var method = typeof(PCL.ModLaunch).GetMethod(
            "SplitJavaArguments", BindingFlags.NonPublic | BindingFlags.Static);
        var parts = new List<string>();
        foreach (string part in (IEnumerable<string>)method.Invoke(null, new object[] { arg }))
            parts.Add(part);
        return parts.ToArray();
    }

    /// <summary>VB <c>CrashAnalyzer.GetHeadTailLines</c>：截取日志首尾若干行并去空行去重。</summary>
    public static string GetHeadTailLines(string[] raw, int headLines, int tailLines)
    {
        var method = typeof(PCL.CrashAnalyzer).GetMethod(
            "GetHeadTailLines", BindingFlags.NonPublic | BindingFlags.Instance);
        var analyzer = FormatterServices.GetUninitializedObject(typeof(PCL.CrashAnalyzer));
        try
        {
            return (string)method.Invoke(analyzer, new object[] { raw, headLines, tailLines });
        }
        catch (TargetInvocationException ex) when (ex.InnerException != null)
        {
            ExceptionDispatchInfo.Capture(ex.InnerException).Throw();
            throw;
        }
    }

    // ---------------- ResourceProject / McLibEntry / ModSecret 的纯逻辑 ----------------

    private static object InvokeUnwrapped(MethodInfo method, object target, params object[] args)
    {
        try
        {
            return method.Invoke(target, args);
        }
        catch (TargetInvocationException ex) when (ex.InnerException != null)
        {
            ExceptionDispatchInfo.Capture(ex.InnerException).Throw();
            throw;
        }
    }

    /// <summary>VB <c>ResourceProject.GetControlTitle</c>：由工程原名与中文译名推导标题与副标题。</summary>
    public static string[] GetProjectTitle(string rawName, string translatedName, bool hasModLoaderDescription)
    {
        var type = typeof(PCL.ResourceProject);
        var project = FormatterServices.GetUninitializedObject(type);
        type.GetField("RawName", BindingFlags.Public | BindingFlags.Instance).SetValue(project, rawName);
        // 通过私有 WikiEntry 属性注入译名，避免触发内置百科数据库的懒加载。
        var wikiProperty = type.GetProperty("WikiEntry", BindingFlags.NonPublic | BindingFlags.Instance);
        var wiki = Activator.CreateInstance(wikiProperty.PropertyType);
        wikiProperty.PropertyType.GetField("ChineseName").SetValue(wiki, translatedName);
        wikiProperty.SetValue(project, wiki);
        var tuple = InvokeUnwrapped(
            type.GetMethod("GetControlTitle"), project, new object[] { hasModLoaderDescription });
        return new[]
        {
            (string)tuple.GetType().GetField("Item1").GetValue(tuple),
            (string)tuple.GetType().GetField("Item2").GetValue(tuple),
        };
    }

    /// <summary>VB <c>McLibEntry.Name</c>：去掉 Maven 坐标的版本段后拼回名称。</summary>
    public static string McLibName(string originalName)
    {
        var entry = new PCL.ModMinecraft.McLibEntry { OriginalName = originalName };
        return entry.Name;
    }

    /// <summary>VB <c>ModSecret.SecretCdnSign</c>：去掉末尾 CDN 标记并把空格转义为 %20。</summary>
    public static string SecretCdnSign(string urlWithMark)
    {
        var method = typeof(PCL.ModBase).Assembly.GetType("PCL.ModSecret").GetMethod(
            "SecretCdnSign", BindingFlags.NonPublic | BindingFlags.Static);
        return (string)method.Invoke(null, new object[] { urlWithMark });
    }

    // ---------------- ModMinecraft / ModPlugin / CrashAnalyzer 的剩余纯逻辑 ----------------

    /// <summary>VB <c>ModMinecraft.McJsonRuleCheck</c>：解析 rules JSON 并判断是否符合当前规则。</summary>
    public static bool McJsonRuleCheck(string ruleJson)
        => PCL.ModMinecraft.McJsonRuleCheck(ruleJson == null ? null : Newtonsoft.Json.Linq.JToken.Parse(ruleJson));

    /// <summary>VB <c>ModPlugin.GetKindName</c>：按内置标记与插件类型给出显示名称。</summary>
    public static string GetKindName(bool isBuiltIn, int kind)
    {
        var plugin = new PCL.ModPlugin.PluginDefinition
        {
            IsBuiltIn = isBuiltIn,
            Kind = (PCL.ModPlugin.PluginKind)kind,
        };
        return PCL.ModPlugin.GetKindName(plugin);
    }

    /// <summary>VB <c>CrashAnalyzer.AnalyzeStackKeyword</c>：从异常堆栈中提取 Mod ID 关键词。</summary>
    public static string[] AnalyzeStackKeyword(string errorStack)
    {
        var method = typeof(PCL.CrashAnalyzer).GetMethod(
            "AnalyzeStackKeyword", BindingFlags.NonPublic | BindingFlags.Instance);
        var analyzer = FormatterServices.GetUninitializedObject(typeof(PCL.CrashAnalyzer));
        var list = (System.Collections.Generic.List<string>)InvokeUnwrapped(
            method, analyzer, new object[] { errorStack });
        return list.ToArray();
    }
}

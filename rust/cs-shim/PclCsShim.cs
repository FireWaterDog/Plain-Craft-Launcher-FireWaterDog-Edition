using System;
using System.Collections.Generic;
using Newtonsoft.Json.Linq;

namespace PclCsBridge;

/// <summary>
/// PCLCS 纯逻辑的 C# 薄封装。
/// 每个方法只做参数适配并直接调用 PCLCS 的原始实现，
/// 不复制任何逻辑；由 rust-anything 通过 record / diff / gate 校验 Rust 移植。
/// </summary>
public static class PclCsShim
{
    /// <summary>PCLCS.Resource.FromCurseForgeModLoaderType：把 CurseForge 的 ModLoaderType 映射为 ModLoaders 枚举值。</summary>
    public static int FromCurseForgeModLoaderType(int modLoaderType)
        => (int)PCLCS.Resource.FromCurseForgeModLoaderType(modLoaderType);

    /// <summary>PCLCS.Resource.ToCurseForgeModLoaderType：把单个 ModLoaders 映射为 CurseForge 的 ModLoaderType。</summary>
    public static int ToCurseForgeModLoaderType(int loaders)
        => PCLCS.Resource.ToCurseForgeModLoaderType((PCLCS.ModLoaders)loaders);

    /// <summary>PCLCS.WikiEntry.ToString：按字段拼出百科条目描述。</summary>
    public static string WikiEntryText(string curseForgeSlug, string modrinthSlug, int id, string chineseName, int popularity)
    {
        var entry = new PCLCS.WikiEntry { Id = id, ChineseName = chineseName, Popularity = popularity };
        if (curseForgeSlug != null) entry.Slugs[PCLCS.ResourcePlatforms.CurseForge] = curseForgeSlug;
        if (modrinthSlug != null) entry.Slugs[PCLCS.ResourcePlatforms.Modrinth] = modrinthSlug;
        return entry.ToString();
    }

    /// <summary>PCLCS.McComponents.OptiFineVersion：从 OptiFine 条目的 InstanceName 取版本后缀。</summary>
    public static string OptiFineVersion(string instanceName)
    {
        var entry = instanceName == null ? null : new JObject { ["InstanceName"] = instanceName };
        return new PCLCS.McComponents("", new Dictionary<PCLCS.ModLoaders, string>(), entry).OptiFineVersion;
    }

    private static PCLCS.McComponents MakeComponents(
        string minecraftVersion, string optiFineInstanceName, string fabricApiVersion, string optiFabricVersion,
        int[] modLoaderKeys, string[] modLoaderValues)
    {
        var entry = optiFineInstanceName == null ? null : new JObject { ["InstanceName"] = optiFineInstanceName };
        var loaders = new Dictionary<PCLCS.ModLoaders, string>();
        int count = Math.Min(modLoaderKeys.Length, modLoaderValues.Length);
        for (int i = 0; i < count; i++) loaders[(PCLCS.ModLoaders)modLoaderKeys[i]] = modLoaderValues[i];
        return new PCLCS.McComponents(minecraftVersion, loaders, entry, fabricApiVersion, optiFabricVersion);
    }

    /// <summary>PCLCS.McComponents.IsEquivalentTo：比较两组安装组件是否等价。</summary>
    public static bool McComponentsEquivalent(
        string minecraftVersion1, string optiFineInstanceName1, string fabricApiVersion1, string optiFabricVersion1,
        int[] modLoaderKeys1, string[] modLoaderValues1,
        string minecraftVersion2, string optiFineInstanceName2, string fabricApiVersion2, string optiFabricVersion2,
        int[] modLoaderKeys2, string[] modLoaderValues2)
        => MakeComponents(minecraftVersion1, optiFineInstanceName1, fabricApiVersion1, optiFabricVersion1, modLoaderKeys1, modLoaderValues1)
            .IsEquivalentTo(MakeComponents(minecraftVersion2, optiFineInstanceName2, fabricApiVersion2, optiFabricVersion2, modLoaderKeys2, modLoaderValues2));

    /// <summary>PCLCS.McVersion.NameToVersion：把版本名转换为三段式可比较版本号（Major.Minor.Build）。</summary>
    public static string NameToVersionText(string name)
        => PCLCS.McVersion.NameToVersion(name).ToString();
}

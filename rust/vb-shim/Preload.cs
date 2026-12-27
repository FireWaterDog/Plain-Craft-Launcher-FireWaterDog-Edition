using System.Reflection;
using System.Runtime.CompilerServices;

/// <summary>
/// 在 Driver 启动时预加载 Newtonsoft.Json 程序集，
/// 使 Rust 侧返回的 <c>Newtonsoft.Json.*Exception</c> 能被包装层按类型还原。
/// </summary>
internal static class NewtonsoftLoader
{
    [ModuleInitializer]
    internal static void Init()
    {
        Assembly.Load("Newtonsoft.Json");
    }
}

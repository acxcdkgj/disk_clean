namespace DiskClean.Core;

/// <summary>Segoe Fluent Icons / Segoe MDL2 Assets code points used by the UI.</summary>
public static class Glyphs
{
    public const string Delete = "\uE74D";
    public const string Clock = "\uE823";
    public const string Globe = "\uE774";
    public const string Apps = "\uE71D";
    public const string Color = "\uE790";
    public const string Bug = "\uEBE8";
    public const string Update = "\uE895";
    public const string Package = "\uE7B8";
    public const string Download = "\uE896";
    public const string FolderOpen = "\uE838";
    public const string Folder = "\uE8B7";
    public const string Document = "\uE7C3";
    public const string Shield = "\uE83D";
    public const string Check = "\uE73E";
    public const string Settings = "\uE713";
    public const string ChevronRight = "\uE76C";
    public const string ChevronLeft = "\uE76B";
    public const string ChevronDown = "\uE70D";
    public const string ChevronUp = "\uE70E";
    public const string Refresh = "\uE72C";
    public const string Info = "\uE946";
    public const string Close = "\uE711";
    public const string Up = "\uE74A";
    public const string Search = "\uE721";
}

/// <summary>The fixed copy for every category, shared by the real scanner and demo mode.</summary>
public static class Catalog
{
    public static readonly string[] Ids =
        ["recycle", "temp", "crash", "browser", "apps", "shaders", "windows", "installers", "downloads", "windowsold"];

    public static CleanupCategory Create(string id) => id switch
    {
        "recycle" => new CleanupCategory
        {
            Id = id, Title = "回收站", Glyph = Glyphs.Delete, Action = CleanAction.EmptyRecycleBin, SelectedByDefault = true,
            Description = "清空回收站里已经删掉、还占着磁盘的文件。清空后无法还原。",
        },
        "temp" => new CleanupCategory
        {
            Id = id, Title = "临时文件", Glyph = Glyphs.Clock, SelectedByDefault = true,
            Description = "用户临时目录和 Windows 临时目录里超过一天的残留文件。正在被程序使用的文件会自动跳过。",
        },
        "crash" => new CleanupCategory
        {
            Id = id, Title = "崩溃转储与错误报告", Glyph = Glyphs.Bug, SelectedByDefault = true,
            Description = "程序崩溃后留下的转储文件和 Windows 错误报告。删掉不影响任何已安装的程序。",
        },
        "browser" => new CleanupCategory
        {
            Id = id, Title = "浏览器缓存", Glyph = Glyphs.Globe, SelectedByDefault = true,
            Description = "Chrome、Edge、Brave、Vivaldi、Opera 和 Firefox 的网页与代码缓存。不会动书签、密码、历史记录和登录状态。",
        },
        "apps" => new CleanupCategory
        {
            Id = id, Title = "应用与游戏启动器缓存", Glyph = Glyphs.Apps, SelectedByDefault = true,
            Description = "Discord、Spotify、VS Code、Slack、Teams、npm、pip、Yarn、NuGet，以及 Steam、Epic、战网、EA、Ubisoft、Riot、GOG 启动器的缓存。",
        },
        "shaders" => new CleanupCategory
        {
            Id = id, Title = "显卡着色器缓存", Glyph = Glyphs.Color, SelectedByDefault = false,
            Description = "NVIDIA、AMD、Intel、DirectX 和 Steam 的着色器缓存。删掉是安全的，但游戏和视频第一次加载时会稍微慢一点，因为要重新生成。",
        },
        "windows" => new CleanupCategory
        {
            Id = id, Title = "Windows 更新残留", Glyph = Glyphs.Update, SelectedByDefault = true, NeedsAdmin = true,
            Description = "已经安装完的更新下载包和传递优化缓存。需要管理员权限；没有权限时会跳过无法访问的部分。",
        },
        "installers" => new CleanupCategory
        {
            Id = id, Title = "旧安装包", Glyph = Glyphs.Package, Safety = Safety.Review, SelectedByDefault = false,
            Description = "下载文件夹里超过 14 天的安装程序（exe、msi、msix、appx 和系统镜像）。默认放进回收站，后悔了还能还原。",
        },
        "downloads" => new CleanupCategory
        {
            Id = id, Title = "久未改动的大文件（下载）", Glyph = Glyphs.Download, Safety = Safety.Review, SelectedByDefault = false,
            Description = "下载文件夹里 100 MB 以上、超过 60 天没有改动过的文件。默认放进回收站，由你决定。",
        },
        "windowsold" => new CleanupCategory
        {
            Id = id, Title = "Windows.old", Glyph = Glyphs.FolderOpen, Safety = Safety.Review, SelectedByDefault = false,
            Action = CleanAction.OpenSettings,
            Description = "系统升级后留下的旧版 Windows。只有 Windows 自带的清理工具能安全删除它：勾选后点击清理，会打开 Windows 存储设置。",
        },
        _ => throw new ArgumentOutOfRangeException(nameof(id), id, "未知的清理分类"),
    };

    public static CleanupCategory? Find(string id) => Ids.Contains(id) ? Create(id) : null;
}

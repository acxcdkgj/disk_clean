namespace DiskClean.Core;

/// <summary>Made-up scan results for --demo and --shots. Nothing on the real PC is read or touched.</summary>
public static class DemoData
{
    const long KB = 1024, MB = 1024 * KB, GB = 1024 * MB;

    static CleanupItem Item(string name, string detail, long size, int files, params string[] paths) => new()
    {
        Name = name, Detail = detail, Size = size, FileCount = files,
        Paths = paths.Length > 0 ? paths : [@"C:\Users\demo\AppData\Local\Demo\" + name],
        MinAge = null,
    };

    // ---------------------------------------------------------------- demo space map

    /// <summary>Sample free space for the demo home screen, so demo numbers match the demo space map.</summary>
    public static long DemoFreeBytes => (long)(29.8 * GB);
    public static long DemoCapacityBytes => 199L * GB;

    static SpaceListing Listing(string path, (string Name, long Size)[] folders, (string Name, long Size)[] files, long? free, long? capacity)
    {
        string full = path;
        long folderTotal = folders.Sum(f => f.Size), fileTotal = files.Sum(f => f.Size);
        return new SpaceListing(full, folderTotal + fileTotal, fileTotal, free, capacity,
            folders.Select(f => new SpaceNode(Path.Combine(full, f.Name), f.Name, f.Size, true, (int)Math.Max(1, f.Size / 65536))).ToList(),
            files.Select(f => new SpaceNode(Path.Combine(full, f.Name), f.Name, f.Size, false, 1)).ToList());
    }

    /// <summary>Sample space-map data for --demo, so demo mode never reads the real disk.</summary>
    public static SpaceListing Space(string path)
    {
        long? Free = (long)(29.8 * GB), Capacity = DemoCapacityBytes;
        var p = path.TrimEnd('\\').Equals("C:", StringComparison.OrdinalIgnoreCase) ? @"C:\" : path.TrimEnd('\\');
        if (p.Equals(@"C:\", StringComparison.OrdinalIgnoreCase))
            return Listing(@"C:\",
                [("Users", 70 * GB), ("Program Files", 30 * GB), ("Windows", 26 * GB), ("Games", 12 * GB), ("ProgramData", (long)(2.3 * GB))],
                [("pagefile.sys", 16 * GB), ("hiberfil.sys", (long)(12.6 * GB)), ("swapfile.sys", 256 * MB)], Free, Capacity);

        return p.ToLowerInvariant() switch
        {
            @"c:\users" => Listing(p,
                [("demo", 68 * GB), ("Public", 2 * GB)],
                [], Free, Capacity),
            @"c:\users\demo" => Listing(p,
                [("AppData", 40 * GB), ("Downloads", (long)(11.4 * GB)), ("Pictures", (long)(6.8 * GB)), ("Documents", (long)(3.2 * GB)), ("OneDrive", (long)(2.4 * GB)), ("Videos", (long)(2.1 * GB)), ("Desktop", (long)(1.2 * GB))],
                [("NTUSER.DAT", 48 * MB)], Free, Capacity),
            @"c:\users\demo\appdata" => Listing(p,
                [("Local", 28 * GB), ("Roaming", 10 * GB), ("LocalLow", 2 * GB)],
                [], Free, Capacity),
            @"c:\users\demo\appdata\local" => Listing(p,
                [("Steam", (long)(10.4 * GB)), ("Programs", (long)(5.2 * GB)), ("Microsoft", (long)(3.1 * GB)), ("Packages", (long)(2.6 * GB)), ("Google", (long)(1.4 * GB)), ("NVIDIA", (long)(1.1 * GB)), ("Temp", (long)(1.1 * GB)), ("Spotify", 1 * GB), ("npm-cache", 850 * MB), ("pip", 410 * MB)],
                [], Free, Capacity),
            @"c:\users\demo\appdata\roaming" => Listing(p,
                [("discord", (long)(1.3 * GB)), ("Slack", 610 * MB), ("Code", 420 * MB), ("Spotify", 380 * MB), ("Microsoft", 240 * MB)],
                [], Free, Capacity),
            @"c:\program files" => Listing(p,
                [("Steam", 24 * GB), ("Common Files", 3 * GB), ("WindowsApps", (long)(1.8 * GB)), ("dotnet", (long)(1.2 * GB))],
                [], Free, Capacity),
            @"c:\windows" => Listing(p,
                [("WinSxS", 12 * GB), ("System32", (long)(6.2 * GB)), ("SoftwareDistribution", (long)(3.2 * GB)), ("Installer", (long)(3.1 * GB)), ("Fonts", 900 * MB)],
                [("explorer.exe", (long)(5.2 * MB)), ("notepad.exe", 360 * KB)], Free, Capacity),
            @"c:\games" => Listing(p,
                [("SteamLibrary", 10 * GB), ("Epic", 2 * GB)],
                [], Free, Capacity),
            _ => Listing(p, [], [], Free, Capacity),
        };
    }

    public static ScanResult Create()
    {
        var categories = new List<CleanupCategory>();
        foreach (var id in Catalog.Ids)
        {
            var c = Catalog.Create(id);
            switch (id)
            {
                case "recycle":
                    c.Items.Add(new CleanupItem { Name = "回收站", Paths = [], Size = (long)(2.4 * GB), FileCount = 312, Detail = "312 个项目" });
                    break;
                case "temp":
                    c.Items.Add(Item("用户临时文件", "Windows", (long)(1.1 * GB), 412, @"C:\Users\demo\AppData\Local\Temp"));
                    c.Items.Add(Item("Windows 临时文件", "Windows", 380 * MB, 86, @"C:\Windows\Temp"));
                    c.Items.Add(Item("Windows 系统临时文件", "Windows", 120 * MB, 12, @"C:\Windows\SystemTemp"));
                    break;
                case "crash":
                    c.Items.Add(Item("应用崩溃转储", "Windows", 620 * MB, 7, @"C:\Users\demo\AppData\Local\CrashDumps"));
                    c.Items.Add(Item("错误报告（当前用户）", "Windows", 240 * MB, 58, @"C:\Users\demo\AppData\Local\Microsoft\Windows\WER"));
                    c.Items.Add(Item("内核内存转储", "Windows", 96 * MB, 1, @"C:\Windows\Minidump"));
                    break;
                case "browser":
                    c.Items.Add(Item("网页缓存", "Chrome", (long)(1.2 * GB), 1840, @"C:\Users\demo\AppData\Local\Google\Chrome\User Data\Default\Cache"));
                    c.Items.Add(Item("代码缓存", "Chrome", 380 * MB, 210, @"C:\Users\demo\AppData\Local\Google\Chrome\User Data\Default\Code Cache"));
                    c.Items.Add(Item("GPU 缓存", "Chrome", 120 * MB, 24, @"C:\Users\demo\AppData\Local\Google\Chrome\User Data\Default\GPUCache"));
                    c.Items.Add(Item("网页缓存", "Edge", 520 * MB, 964, @"C:\Users\demo\AppData\Local\Microsoft\Edge\User Data\Default\Cache"));
                    c.Items.Add(Item("代码缓存", "Edge", 120 * MB, 88, @"C:\Users\demo\AppData\Local\Microsoft\Edge\User Data\Default\Code Cache"));
                    c.Items.Add(Item("网页缓存", "Firefox", 210 * MB, 402, @"C:\Users\demo\AppData\Local\Mozilla\Firefox\Profiles\demo.default\cache2"));
                    break;
                case "apps":
                    c.Items.Add(Item("离线歌曲缓存", "Spotify", (long)(1.4 * GB), 36, @"C:\Users\demo\AppData\Local\Spotify\Storage"));
                    c.Items.Add(Item("缓存", "npm", 850 * MB, 12480, @"C:\Users\demo\AppData\Local\npm-cache\_cacache"));
                    c.Items.Add(Item("网页缓存", "Discord", 560 * MB, 820, @"C:\Users\demo\AppData\Roaming\discord\Cache"));
                    c.Items.Add(Item("代码缓存", "Discord", 220 * MB, 140, @"C:\Users\demo\AppData\Roaming\discord\Code Cache"));
                    c.Items.Add(Item("缓存", "pip", 410 * MB, 2104, @"C:\Users\demo\AppData\Local\pip\cache"));
                    c.Items.Add(Item("已编译数据", "VS Code", 220 * MB, 96, @"C:\Users\demo\AppData\Roaming\Code\CachedData"));
                    c.Items.Add(Item("扩展安装包缓存", "VS Code", 100 * MB, 9, @"C:\Users\demo\AppData\Roaming\Code\CachedExtensionVSIXs"));
                    c.Items.Add(Item("内置浏览器缓存", "Steam", 260 * MB, 730, @"C:\Users\demo\AppData\Local\Steam\htmlcache"));
                    c.Items.Add(Item("启动器网页缓存", "Epic Games", 140 * MB, 380, @"C:\Users\demo\AppData\Local\EpicGamesLauncher\Saved\webcache"));
                    break;
                case "shaders":
                    c.Items.Add(Item("DX 着色器缓存", "NVIDIA", (long)(1.9 * GB), 1640, @"C:\Users\demo\AppData\Local\NVIDIA\DXCache"));
                    c.Items.Add(Item("OpenGL 着色器缓存", "NVIDIA", 220 * MB, 180, @"C:\Users\demo\AppData\Local\NVIDIA\GLCache"));
                    c.Items.Add(Item("着色器缓存", "DirectX", 96 * MB, 60, @"C:\Users\demo\AppData\Local\D3DSCache"));
                    c.Items.Add(Item("Steam 着色器缓存", "Steam", (long)(1.2 * GB), 3200, @"D:\SteamLibrary\steamapps\shadercache"));
                    break;
                case "windows":
                    c.Items.Add(Item("Windows 更新下载缓存", "Windows", (long)(3.2 * GB), 148, @"C:\Windows\SoftwareDistribution\Download"));
                    c.Items.Add(Item("传递优化缓存", "Windows", (long)(1.1 * GB), 62, @"C:\ProgramData\Microsoft\Windows\DeliveryOptimization\Cache"));
                    break;
                case "installers":
                    c.Items.Add(Item("Setup_PhotoEditor_v5.2.exe", "安装包 · 修改于 2026-09-14", 240 * MB, 1, @"C:\Users\demo\Downloads\Setup_PhotoEditor_v5.2.exe"));
                    c.Items.Add(Item("printer_driver_3.8.msi", "安装包 · 修改于 2026-10-02", 86 * MB, 1, @"C:\Users\demo\Downloads\printer_driver_3.8.msi"));
                    c.Items.Add(Item("Win11_24H2.iso", "安装包 · 修改于 2026-08-21", (long)(5.4 * GB), 1, @"C:\Users\demo\Downloads\Win11_24H2.iso"));
                    break;
                case "downloads":
                    c.Items.Add(Item("holiday_video_backup.zip", "大文件 · 修改于 2026-07-30", (long)(4.2 * GB), 1, @"C:\Users\demo\Downloads\holiday_video_backup.zip"));
                    c.Items.Add(Item("old_project_archive.7z", "大文件 · 修改于 2026-06-11", (long)(1.6 * GB), 1, @"C:\Users\demo\Downloads\old_project_archive.7z"));
                    break;
                case "windowsold":
                    c.Items.Add(new CleanupItem { Name = "Windows.old", Paths = [@"C:\Windows.old"], Size = (long)(18.6 * GB), FileCount = 48210, Detail = "交给 Windows 存储设置清理" });
                    break;
            }
            categories.Add(c);
        }
        return new ScanResult(categories, DateTime.UtcNow, IsElevated: true, IsDemo: true);
    }
}
